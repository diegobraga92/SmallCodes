//! A tiny mailbox server: two commands, one shared queue, many connections.
//!
//! The protocol is deliberately separated from the sockets. `handle_command` takes a
//! line and a `VecDeque` and returns a [`Reply`], so every rule is unit-testable
//! without binding a port; `handle_client` is the thin loop that reads lines, takes
//! the lock, asks `handle_command` and writes the answer back.
//!
//! Three concurrency shapes are possible here and the file uses the third:
//!
//! * one thread for everything (a slow client blocks the world);
//! * `thread::spawn` per connection with an `Arc<Mutex<VecDeque<_>>>` (needs the
//!   `Arc` because the threads outlive the accept loop);
//! * `thread::scope` per connection with a plain `&Mutex<...>` -- no `Arc`, and the
//!   scope enforces that no connection outlives the server. That is what `serve`
//!   does, and it is the reason `handle_client` takes `&Mutex` rather than an `Arc`.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Result, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Mutex;

/// What one command line asks the server to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Reply {
    /// `PUBLISH` succeeded.
    Ok,
    /// `RETRIEVE` found a message.
    Value(String),
    /// `RETRIEVE` found nothing.
    Empty,
    /// The line was not a valid command; the payload is the reason.
    Error(&'static str),
}

/// Applies one command line to the queue.
///
/// * `PUBLISH <payload>` appends `payload` and answers `OK`;
/// * `RETRIEVE` pops the oldest message, or answers `EMPTY`;
/// * anything else answers `ERR <reason>`.
///
/// CRLF is accepted as well as LF, because a TCP client is free to send either.
pub fn handle_command(line: &str, queue: &mut VecDeque<String>) -> Reply {
    let line = line.trim_end_matches(['\r', '\n']);

    if let Some(payload) = line.strip_prefix("PUBLISH ") {
        // why: `strip_prefix` yields the empty string for "PUBLISH " with no
        // payload. Storing it would put an entry in the mailbox that no client can
        // distinguish from a message that was legitimately empty, so the command is
        // refused instead -- the protocol says a message has content.
        if payload.is_empty() {
            return Reply::Error("empty payload");
        }
        queue.push_back(payload.to_owned());
        Reply::Ok
    } else if line == "RETRIEVE" {
        match queue.pop_front() {
            Some(value) => Reply::Value(value),
            None => Reply::Empty,
        }
    } else {
        Reply::Error("unknown command")
    }
}

/// Writes one reply, newline-terminated.
fn write_reply(stream: &mut TcpStream, reply: Reply) -> Result<()> {
    match reply {
        Reply::Ok => stream.write_all(b"OK\n"),
        Reply::Value(value) => writeln!(stream, "{value}"),
        Reply::Empty => stream.write_all(b"EMPTY\n"),
        Reply::Error(reason) => writeln!(stream, "ERR {reason}"),
    }
}

/// Serves one client until it disconnects.
pub fn handle_client(mut stream: TcpStream, queue: &Mutex<VecDeque<String>>) -> Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();

    loop {
        line.clear();
        // why: `read_line` returns 0 at EOF, and a final unterminated line is still
        // reported as data -- so a client that exits without a trailing newline gets
        // its last command executed instead of silently dropped.
        if reader.read_line(&mut line)? == 0 {
            return Ok(());
        }

        // why: the lock is scoped to the mutation. Holding it across the socket
        // write would serialise every connection behind the slowest client's
        // `write_all`.
        let reply = {
            let mut queue = queue.lock().unwrap_or_else(|error| error.into_inner());
            handle_command(&line, &mut queue)
        };

        write_reply(&mut stream, reply)?;
    }
}

/// Accepts connections forever, one scoped thread each.
pub fn serve(listener: TcpListener) -> Result<()> {
    let queue = Mutex::new(VecDeque::<String>::new());

    std::thread::scope(|scope| {
        for stream in listener.incoming() {
            // why: an error accepting one connection (a reset, a temporary shortage
            // of file descriptors) must not kill the server -- the original
            // propagated it through `Result` and took the whole listener down.
            let Ok(stream) = stream else { continue };
            let queue = &queue;
            scope.spawn(move || {
                let _ = handle_client(stream, queue);
            });
        }
    });

    Ok(())
}

fn main() -> Result<()> {
    let listener = TcpListener::bind("127.0.0.1:7878")?;
    println!("listening on {}", listener.local_addr()?);

    // Try it:
    //     printf 'PUBLISH hello\nRETRIEVE\n' | nc 127.0.0.1 7878
    //     OK
    //     hello
    serve(listener)
}

#[cfg(test)]
mod tests {
    use super::{Reply, handle_client, handle_command};
    use std::collections::VecDeque;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::Mutex;
    use std::time::Duration;

    #[test]
    fn publish_then_retrieve_is_fifo() {
        let mut queue = VecDeque::new();

        assert_eq!(handle_command("PUBLISH first\n", &mut queue), Reply::Ok);
        assert_eq!(handle_command("PUBLISH second\n", &mut queue), Reply::Ok);
        assert_eq!(
            handle_command("RETRIEVE\n", &mut queue),
            Reply::Value("first".into())
        );
        assert_eq!(
            handle_command("RETRIEVE\n", &mut queue),
            Reply::Value("second".into())
        );
        assert_eq!(handle_command("RETRIEVE\n", &mut queue), Reply::Empty);
    }

    #[test]
    fn crlf_is_accepted_because_tcp_clients_send_it() {
        let mut queue = VecDeque::new();
        assert_eq!(handle_command("PUBLISH hi\r\n", &mut queue), Reply::Ok);
        assert_eq!(
            handle_command("RETRIEVE\r\n", &mut queue),
            Reply::Value("hi".into())
        );
    }

    #[test]
    fn an_empty_payload_is_refused_and_stores_nothing() {
        let mut queue = VecDeque::new();
        assert_eq!(
            handle_command("PUBLISH \n", &mut queue),
            Reply::Error("empty payload")
        );
        assert!(queue.is_empty());
    }

    #[test]
    fn the_payload_may_contain_spaces() {
        let mut queue = VecDeque::new();
        assert_eq!(handle_command("PUBLISH two words\n", &mut queue), Reply::Ok);
        assert_eq!(
            handle_command("RETRIEVE\n", &mut queue),
            Reply::Value("two words".into())
        );
    }

    #[test]
    fn unknown_commands_and_bare_publish_are_rejected() {
        let mut queue = VecDeque::new();
        assert_eq!(
            handle_command("DELETE\n", &mut queue),
            Reply::Error("unknown command")
        );
        assert_eq!(
            handle_command("publish lower\n", &mut queue),
            Reply::Error("unknown command")
        );
        // No trailing space, so it is not a PUBLISH with an empty payload -- it is
        // not a command at all.
        assert_eq!(
            handle_command("PUBLISH\n", &mut queue),
            Reply::Error("unknown command")
        );
        assert!(queue.is_empty());
    }

    #[test]
    fn end_to_end_over_a_socket() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind an ephemeral port");
        let addr = listener.local_addr().expect("local address");

        let client = TcpStream::connect(addr).expect("connect");
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .expect("read timeout");
        let mut writer = client.try_clone().expect("clone the socket");
        let mut reader = BufReader::new(client);
        let (server_stream, _) = listener.accept().expect("accept one connection");

        let queue = Mutex::new(VecDeque::<String>::new());
        std::thread::scope(|scope| {
            let queue = &queue;
            let server = scope.spawn(move || handle_client(server_stream, queue));

            let mut line = String::new();
            let mut exchange = |writer: &mut TcpStream, reader: &mut BufReader<TcpStream>, request: &str| {
                writer.write_all(request.as_bytes()).expect("write");
                line.clear();
                reader.read_line(&mut line).expect("read reply");
                line.clone()
            };

            assert_eq!(exchange(&mut writer, &mut reader, "PUBLISH hello\n"), "OK\n");
            assert_eq!(exchange(&mut writer, &mut reader, "RETRIEVE\n"), "hello\n");
            assert_eq!(exchange(&mut writer, &mut reader, "RETRIEVE\n"), "EMPTY\n");
            assert_eq!(
                exchange(&mut writer, &mut reader, "BOGUS\n"),
                "ERR unknown command\n"
            );

            // Closing both handles gives the handler EOF, so it returns instead of
            // blocking in `read_line` forever.
            drop(writer);
            drop(reader);
            server.join().expect("server thread").expect("handler result");
        });
    }
}
