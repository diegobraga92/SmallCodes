//! Demo: a stream that arrives in the sizes TCP actually produces, decoded frame by frame.

use length_prefixed_tcp_framing::{FrameDecoder, encode};

fn main() {
    let mut stream = Vec::new();
    for message in ["login", "a longer message that spans several reads", "bye"] {
        stream.extend_from_slice(&encode(message.as_bytes()));
    }
    println!("stream of {} bytes carries 3 frames", stream.len());

    let mut decoder = FrameDecoder::new();
    // Deliberately awkward chunk sizes: 3, 7, 16, then the rest. None of them line up with a frame.
    let mut offset = 0;
    let mut chunks = Vec::new();
    for size in [3, 7, 16] {
        let end = (offset + size).min(stream.len());
        chunks.push(stream[offset..end].to_vec());
        offset = end;
    }
    if offset < stream.len() {
        chunks.push(stream[offset..].to_vec());
    }

    let mut delivered = 0;
    for (index, chunk) in chunks.iter().enumerate() {
        decoder.push(chunk);
        println!(
            "push #{index}: {} bytes, {} buffered",
            chunk.len(),
            decoder.buffered()
        );
        while let Some(frame) = decoder.next_frame().expect("a valid stream") {
            delivered += 1;
            println!("  frame {delivered}: {:?}", String::from_utf8_lossy(&frame));
        }
    }
    decoder
        .finish()
        .expect("the stream ended on a frame boundary");
    println!("delivered {delivered} frames, nothing buffered");

    // A hostile length is refused after four bytes, not after four gigabytes.
    let mut hostile = FrameDecoder::with_limit(1024);
    hostile.push(&0xFFFF_FFFFu32.to_be_bytes());
    println!("hostile prefix -> {:?}", hostile.next_frame());
}
