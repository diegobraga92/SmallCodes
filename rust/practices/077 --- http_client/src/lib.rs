//! A minimal HTTP/1.1 client over TcpStream with deterministic local tests.

use std::fmt;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

#[derive(Debug, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub body: String,
}

#[derive(Debug)]
pub enum HttpError {
    Connect(String),
    Io(String),
    Parse(String),
}

impl fmt::Display for HttpError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Connect(message) => write!(out, "connect: {message}"),
            Self::Io(message) => write!(out, "io: {message}"),
            Self::Parse(message) => write!(out, "parse: {message}"),
        }
    }
}

impl std::error::Error for HttpError {}

pub fn parse_response(raw: &str) -> Result<Response, HttpError> {
    let (head, body) = raw.split_once("\r\n\r\n")
        .or_else(|| raw.split_once("\n\n"))
        .ok_or_else(|| HttpError::Parse("missing header terminator".into()))?;
    let status_line = head.lines().next().ok_or_else(|| HttpError::Parse("empty".into()))?;
    let status = status_line
        .split_whitespace()
        .nth(1)
        .ok_or_else(|| HttpError::Parse("missing status".into()))?
        .parse()
        .map_err(|_| HttpError::Parse("bad status".into()))?;
    Ok(Response { status, body: body.to_owned() })
}

pub fn get(addr: &str, path: &str) -> Result<Response, HttpError> {
    let address: SocketAddr = addr
        .to_socket_addrs()
        .map_err(|error| HttpError::Connect(error.to_string()))?
        .next()
        .ok_or_else(|| HttpError::Connect("no address".into()))?;
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))
        .map_err(|error| HttpError::Connect(error.to_string()))?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))
        .map_err(|error| HttpError::Io(error.to_string()))?;
    let request = format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes())
        .map_err(|error| HttpError::Io(error.to_string()))?;
    let mut raw = String::new();
    stream.read_to_string(&mut raw)
        .map_err(|error| HttpError::Io(error.to_string()))?;
    parse_response(&raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn parses_status_and_body() {
        let response = parse_response("HTTP/1.1 201 Created\r\nX: y\r\n\r\nhello").unwrap();
        assert_eq!(response, Response { status: 201, body: "hello".into() });
    }

    #[test]
    fn talks_to_a_local_server() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0_u8; 256];
            let _ = stream.read(&mut buffer);
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok").unwrap();
        });
        let response = get(&address.to_string(), "/health").unwrap();
        server.join().unwrap();
        assert_eq!(response, Response { status: 200, body: "ok".into() });
    }
}
