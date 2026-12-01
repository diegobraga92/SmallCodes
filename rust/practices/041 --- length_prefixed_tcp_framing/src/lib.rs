//! Length-prefixed TCP framing: a `u32` big-endian length, then exactly that many bytes.
//!
//! TCP is a stream, not a sequence of messages. One `read` can return half a header, a whole
//! frame plus the beginning of the next, or four bytes. A framing layer turns that into
//! messages, and the two ways to get it wrong are:
//!
//! * **Assuming a read is a message.** A decoder that parses each `read` independently works on
//!   loopback and corrupts data under load -- the bug is a function of scheduling, which is why
//!   the tests below feed the same frame one byte at a time.
//! * **Trusting the length before the buffer can hold it.** `0xFFFFFFFF` as a prefix is a
//!   request for a 4 GiB allocation if the decoder reserves eagerly. `FrameDecoder` checks the
//!   limit *before* waiting for the bytes, so a hostile prefix is rejected with a header-sized
//!   buffer, not an OOM.
//!
//! The other decisions:
//!
//! * **Big-endian, because network order is the convention**, and because the length prefix is
//!   the one field every peer must agree on before any other field can be interpreted.
//! * **A zero-length frame is legal.** It is an empty message; refusing it would push the special
//!   case into every protocol above this layer.
//! * **Incomplete is not an error.** `next_frame` returns `Ok(None)` when it needs more bytes and
//!   `Err(..)` only for a frame that can never be valid. Distinguishing "wait" from "the stream
//!   is broken" is the difference between a keep-alive and a disconnect.
//! * **`finish()` reports a torn frame.** At end of stream, leftover bytes are a truncated
//!   message: the peer said it would send N bytes and sent fewer.
//! * **Draining is amortised, not per frame.** A `Vec::drain(..n)` per frame is O(remaining) each
//!   time and turns a batch of small frames into O(n²) copying; the decoder keeps a read offset
//!   and compacts only when it is worth it.

use std::fmt;

/// The most this decoder will believe: 4 MiB by default.
pub const DEFAULT_MAX_FRAME_BYTES: usize = 4 * 1024 * 1024;
/// The prefix itself.
pub const LENGTH_PREFIX_BYTES: usize = 4;

/// Why a frame could not be produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameError {
    /// The peer announced a frame bigger than the limit.
    FrameTooLarge { declared: usize, limit: usize },
    /// The stream ended in the middle of a frame.
    Truncated { expected: usize, available: usize },
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FrameTooLarge { declared, limit } => {
                write!(f, "frame of {declared} bytes exceeds the limit of {limit}")
            }
            Self::Truncated {
                expected,
                available,
            } => write!(
                f,
                "truncated frame: expected {expected} bytes, had {available}"
            ),
        }
    }
}

impl std::error::Error for FrameError {}

/// Wraps a payload in its length prefix.
pub fn encode(payload: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(LENGTH_PREFIX_BYTES + payload.len());
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(payload);
    frame
}

/// A stream-to-frames decoder. Feed it whatever `read` returned; ask for frames.
#[derive(Debug)]
pub struct FrameDecoder {
    buffer: Vec<u8>,
    /// Where the next unread byte is: a frame can be handed out without shifting the buffer down.
    head: usize,
    max_frame_bytes: usize,
}

impl Default for FrameDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameDecoder {
    pub fn new() -> Self {
        Self::with_limit(DEFAULT_MAX_FRAME_BYTES)
    }

    pub fn with_limit(max_frame_bytes: usize) -> Self {
        Self {
            buffer: Vec::new(),
            head: 0,
            max_frame_bytes,
        }
    }

    /// Appends what the socket returned. Cheap: the bytes are copied once and nothing is parsed.
    pub fn push(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
    }

    /// Bytes accepted but not yet delivered as a frame.
    pub fn buffered(&self) -> usize {
        self.buffer.len() - self.head
    }

    /// The next complete frame, `Ok(None)` if more bytes are needed, or an error that means the
    /// stream cannot be recovered. An error leaves the buffer untouched so a caller can log the
    /// declared size and then drop the connection.
    pub fn next_frame(&mut self) -> Result<Option<Vec<u8>>, FrameError> {
        let available = self.buffered();
        if available < LENGTH_PREFIX_BYTES {
            return Ok(None);
        }
        let prefix = &self.buffer[self.head..self.head + LENGTH_PREFIX_BYTES];
        let declared = u32::from_be_bytes([prefix[0], prefix[1], prefix[2], prefix[3]]) as usize;
        if declared > self.max_frame_bytes {
            return Err(FrameError::FrameTooLarge {
                declared,
                limit: self.max_frame_bytes,
            });
        }
        let total = LENGTH_PREFIX_BYTES + declared;
        if available < total {
            return Ok(None);
        }
        let start = self.head + LENGTH_PREFIX_BYTES;
        let frame = self.buffer[start..start + declared].to_vec();
        self.head += total;
        if self.head == self.buffer.len() {
            self.buffer.clear();
            self.head = 0;
        } else if self.head >= 4096 {
            // Amortised: shift the remainder down only after a meaningful amount was consumed.
            self.buffer.drain(..self.head);
            self.head = 0;
        }
        Ok(Some(frame))
    }

    /// End of stream: any bytes left belong to a frame that will never be completed.
    pub fn finish(&self) -> Result<(), FrameError> {
        let available = self.buffered();
        if available == 0 {
            return Ok(());
        }
        if available < LENGTH_PREFIX_BYTES {
            return Err(FrameError::Truncated {
                expected: LENGTH_PREFIX_BYTES,
                available,
            });
        }
        let prefix = &self.buffer[self.head..self.head + LENGTH_PREFIX_BYTES];
        let declared = u32::from_be_bytes([prefix[0], prefix[1], prefix[2], prefix[3]]) as usize;
        Err(FrameError::Truncated {
            expected: LENGTH_PREFIX_BYTES + declared,
            available,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_round_trips() {
        let frame = encode(b"hello, wire");
        assert_eq!(frame.len(), LENGTH_PREFIX_BYTES + 11);
        assert_eq!(&frame[..4], &[0, 0, 0, 11], "big-endian length first");

        let mut decoder = FrameDecoder::new();
        decoder.push(&frame);
        assert_eq!(decoder.next_frame().unwrap().unwrap(), b"hello, wire");
        assert_eq!(decoder.buffered(), 0, "the frame was consumed");
        assert!(
            decoder.next_frame().unwrap().is_none(),
            "and there is nothing left"
        );
    }

    #[test]
    fn a_frame_delivered_one_byte_at_a_time_is_still_one_frame() {
        let frame = encode(b"split me");
        let mut decoder = FrameDecoder::new();
        for (index, byte) in frame.iter().enumerate() {
            decoder.push(&[*byte]);
            let result = decoder.next_frame().unwrap();
            if index + 1 < frame.len() {
                assert!(result.is_none(), "a partial frame is not a frame");
            } else {
                assert_eq!(result.unwrap(), b"split me");
            }
        }
        decoder.finish().unwrap();
    }

    #[test]
    fn several_frames_in_one_push_are_all_delivered() {
        let mut decoder = FrameDecoder::new();
        let mut stream = Vec::new();
        stream.extend_from_slice(&encode(b"one"));
        stream.extend_from_slice(&encode(b"two"));
        stream.extend_from_slice(&encode(b"three"));
        decoder.push(&stream);

        let mut frames = Vec::new();
        while let Some(frame) = decoder.next_frame().unwrap() {
            frames.push(String::from_utf8(frame).unwrap());
        }
        assert_eq!(frames, ["one", "two", "three"]);
    }

    #[test]
    fn a_frame_split_across_pushes_with_a_partial_header_is_handled() {
        let mut decoder = FrameDecoder::new();
        let frame = encode(b"payload");
        decoder.push(&frame[..2]); // half the length prefix
        assert!(decoder.next_frame().unwrap().is_none());
        decoder.push(&frame[2..6]); // rest of the prefix plus two payload bytes
        assert!(decoder.next_frame().unwrap().is_none());
        decoder.push(&frame[6..]);
        assert_eq!(decoder.next_frame().unwrap().unwrap(), b"payload");
    }

    #[test]
    fn an_empty_frame_is_legal() {
        let mut decoder = FrameDecoder::new();
        decoder.push(&encode(b""));
        assert_eq!(decoder.next_frame().unwrap().unwrap(), Vec::<u8>::new());
        decoder.finish().unwrap();
    }

    #[test]
    fn a_hostile_length_is_refused_before_it_is_buffered() {
        let mut decoder = FrameDecoder::with_limit(1024);
        decoder.push(&0xFFFF_FFFFu32.to_be_bytes()); // "a 4 GiB frame is coming"
        let error = decoder.next_frame().unwrap_err();
        assert_eq!(
            error,
            FrameError::FrameTooLarge {
                declared: 0xFFFF_FFFF,
                limit: 1024
            }
        );
        assert_eq!(decoder.buffered(), 4, "only the header was ever held");
    }

    #[test]
    fn a_limit_that_a_real_frame_exceeds_is_an_error_not_a_wait() {
        let mut decoder = FrameDecoder::with_limit(8);
        decoder.push(&encode(b"this is longer than eight bytes"));
        assert!(matches!(
            decoder.next_frame(),
            Err(FrameError::FrameTooLarge { .. })
        ));
    }

    #[test]
    fn a_torn_frame_at_end_of_stream_is_reported() {
        let mut decoder = FrameDecoder::new();
        decoder.push(&encode(b"unfinished")[..7]); // prefix says 10, only 3 arrived
        assert!(decoder.next_frame().unwrap().is_none());
        assert_eq!(
            decoder.finish(),
            Err(FrameError::Truncated {
                expected: 14,
                available: 7
            })
        );

        let mut headerless = FrameDecoder::new();
        headerless.push(&[0, 1]);
        assert_eq!(
            headerless.finish(),
            Err(FrameError::Truncated {
                expected: LENGTH_PREFIX_BYTES,
                available: 2
            })
        );
    }

    #[test]
    fn many_small_frames_do_not_copy_the_buffer_quadratically() {
        // Not a benchmark: the point is that the decoder stays correct when the compaction path is
        // exercised, which happens once the read offset passes 4096.
        let mut decoder = FrameDecoder::new();
        let mut stream = Vec::new();
        for index in 0..2_000u32 {
            stream.extend_from_slice(&encode(&index.to_be_bytes()));
        }
        decoder.push(&stream);

        let mut count = 0u32;
        while let Some(frame) = decoder.next_frame().unwrap() {
            assert_eq!(frame, count.to_be_bytes());
            count += 1;
        }
        assert_eq!(count, 2_000);
        decoder.finish().unwrap();
    }
}
