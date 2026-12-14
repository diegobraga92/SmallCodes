//! Framing a TCP byte stream into discrete messages, plus a mailbox that queues
//! decoded messages. A frame is a big-endian `u32` length followed by the
//! payload; the reader reports how many bytes it consumed so a partial read can
//! wait for more input.

use std::collections::VecDeque;

/// Wrap `payload` in a length-prefixed frame.
pub fn frame(payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + payload.len());
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
    out
}

/// Try to read one frame from the front of `buffer`. Returns the payload and the
/// number of bytes consumed, or `None` if the buffer does not yet hold a full
/// frame.
pub fn unframe(buffer: &[u8]) -> Option<(Vec<u8>, usize)> {
    if buffer.len() < 4 {
        return None;
    }
    let len = u32::from_be_bytes([buffer[0], buffer[1], buffer[2], buffer[3]]) as usize;
    if buffer.len() < 4 + len {
        return None;
    }
    Some((buffer[4..4 + len].to_vec(), 4 + len))
}

/// Decode every complete frame in `buffer`, ignoring a trailing partial frame.
pub fn unframe_all(buffer: &[u8]) -> Vec<Vec<u8>> {
    let mut messages = Vec::new();
    let mut cursor = 0;
    while let Some((payload, consumed)) = unframe(&buffer[cursor..]) {
        messages.push(payload);
        cursor += consumed;
    }
    messages
}

/// A simple FIFO mailbox of decoded messages.
#[derive(Default)]
pub struct Mailbox {
    queue: VecDeque<Vec<u8>>,
}

impl Mailbox {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn deliver(&mut self, message: Vec<u8>) {
        self.queue.push_back(message);
    }

    pub fn next(&mut self) -> Option<Vec<u8>> {
        self.queue.pop_front()
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_round_trips() {
        let bytes = frame(b"hello");
        assert_eq!(&bytes[..4], &[0, 0, 0, 5]);
        let (payload, consumed) = unframe(&bytes).unwrap();
        assert_eq!(payload, b"hello");
        assert_eq!(consumed, bytes.len());
    }

    #[test]
    fn partial_frame_waits_for_more() {
        let bytes = frame(b"abcdef");
        assert_eq!(unframe(&bytes[..4]), None);
        assert_eq!(unframe(&bytes[..7]), None);
        assert!(unframe(&bytes).is_some());
    }

    #[test]
    fn decodes_multiple_frames_and_ignores_trailing_partial() {
        let mut buffer = frame(b"one");
        buffer.extend(frame(b"two"));
        buffer.extend_from_slice(&frame(b"three")[..5]);
        assert_eq!(
            unframe_all(&buffer),
            vec![b"one".to_vec(), b"two".to_vec()]
        );
    }

    #[test]
    fn mailbox_is_fifo() {
        let mut mailbox = Mailbox::new();
        mailbox.deliver(b"a".to_vec());
        mailbox.deliver(b"b".to_vec());
        assert_eq!(mailbox.len(), 2);
        assert_eq!(mailbox.next(), Some(b"a".to_vec()));
        assert_eq!(mailbox.next(), Some(b"b".to_vec()));
        assert!(mailbox.is_empty());
        assert_eq!(mailbox.next(), None);
    }
}
