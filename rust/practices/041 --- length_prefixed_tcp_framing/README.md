# 041 · Length-prefixed TCP framing

Four big-endian length bytes, then that many payload bytes. The decoder survives a frame arriving one byte at
a time, three frames arriving in one `read`, a hostile `0xFFFFFFFF` prefix, and a torn frame at end of stream.

## Problem

- `encode(payload)` prefixes the payload with its `u32` big-endian length.
- `FrameDecoder::push(&[u8])` appends what `read` returned; `next_frame()` yields `Ok(Some(payload))`,
  `Ok(None)` when more bytes are needed, or `Err(FrameError)` when the stream can never be valid.
- `buffered()` reports bytes accepted but not yet delivered; `finish()` reports a torn frame at end of stream
  (`Truncated { expected, available }`).
- `FrameDecoder::with_limit(n)` bounds the payload size, and the limit is checked **before** the decoder waits
  for the bytes: a `0xFFFFFFFF` prefix is refused with four bytes buffered, not four gigabytes allocated.
- A zero-length frame is legal — it is an empty message, not an error.

## Interface

```rust
pub const DEFAULT_MAX_FRAME_BYTES: usize = 4 * 1024 * 1024;
pub const LENGTH_PREFIX_BYTES: usize = 4;

pub enum FrameError {
    FrameTooLarge { declared: usize, limit: usize },
    Truncated { expected: usize, available: usize },
}

pub fn encode(payload: &[u8]) -> Vec<u8>;

pub struct FrameDecoder { /* buffer, read offset, limit */ }
impl FrameDecoder {
    pub fn new() -> Self;
    pub fn with_limit(max_frame_bytes: usize) -> Self;
    pub fn push(&mut self, bytes: &[u8]);
    pub fn buffered(&self) -> usize;
    pub fn next_frame(&mut self) -> Result<Option<Vec<u8>>, FrameError>;
    pub fn finish(&self) -> Result<(), FrameError>;
}
```

## Why this design

1. **`Ok(None)` is a wait, `Err` is a verdict.** The three-valued answer is the API's whole point: a caller can
   loop `while let Some(frame) = decoder.next_frame()?` and know that `None` means "read more" while `?` means
   "this connection is finished". Collapsing both into an error makes a keep-alive impossible; collapsing both
   into `None` makes a torn frame invisible.
2. **The limit is checked against the prefix, before the payload.** The only memory held when a hostile peer
   announces 4 GiB is the four-byte header, and the test asserts exactly that (`buffered() == 4`). A decoder
   that reserves `Vec::with_capacity(declared)` first is a remote OOM with a one-line trigger.
3. **A partial frame is kept, not an error.** Every partial state — two bytes of prefix, prefix and half the
   payload — leaves the decoder waiting. The one-byte-at-a-time test walks all of them, which is the only
   version of this that catches the "each read is a message" bug.
4. **`finish()` exists because end of stream is information.** A clean close with an empty buffer is fine; a
   close with seven bytes of an announced fourteen is `Truncated`, and reporting it is what lets a client
   distinguish "the peer said goodbye" from "the peer's process died mid-write".
5. **The prefix is big-endian.** Network byte order, and it is the one field that must be agreed before any
   other can be interpreted — a little-endian peer produces lengths that are plausible but wrong, which is worse
   than an error.
6. **Reads are amortised, not shifted per frame.** `Vec::drain(..n)` on every frame is O(remaining) each time,
   so 2 000 small frames become ~2 000 full-buffer copies. The decoder keeps a `head` offset and compacts only
   after 4 KiB, and the 2 000-frame test exercises that path (it is correctness, not a benchmark: the assertion
   is that every frame comes out in order).
7. **`encode` is a pure function, so the tests can build streams freely.** No writer object, no flush, no
   lifetime: a frame is bytes, and concatenating them is a stream. The demo does exactly that and then feeds it
   in awkward chunk sizes.
8. **An empty payload is a frame.** Refusing it would push `if payload.is_empty()` into every layer above.

## Complexity

| operation | cost |
|---|---|
| `push` | O(len) copy into the buffer |
| `next_frame` (complete) | O(payload) to hand out the frame; O(1) amortised bookkeeping |
| `next_frame` (incomplete) | O(1): one prefix read and a length comparison |
| `finish` | O(1) |
| memory | the unread bytes plus one frame's worth of copy; `head` compaction bounds the wasted prefix at 4 KiB |
| the hostile case | 4 bytes held, one error returned — no allocation proportional to the declared length |

The one unavoidable copy is `frame = buffer[start..].to_vec()`: handing out a borrow would require the frame to
leave the decoder's buffer, i.e. a self-referential API. `bytes::Bytes` (as `tokio_util::codec` uses) is the
production answer, and *Follow-ups* names it.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Treating each `read` as a message | works on loopback, corrupts data under load — and never in a unit test that writes whole frames | `a_frame_delivered_one_byte_at_a_time_is_still_one_frame` |
| Assuming one frame per `read` | three frames in one buffer yield one message and lose two | `several_frames_in_one_push_are_all_delivered` |
| Reserving `declared` bytes before the limit check | a one-line remote OOM | `a_hostile_length_is_refused_before_it_is_buffered` (4 bytes buffered) |
| Returning an error for "need more bytes" | the caller cannot tell a slow peer from a broken stream | `a_frame_split_across_pushes_with_a_partial_header_is_handled` |
| Ignoring leftover bytes at end of stream | a truncated write is reported as a clean close | `a_torn_frame_at_end_of_stream_is_reported` |
| `drain(..n)` per frame | O(n²) copying on a stream of small frames | `many_small_frames_do_not_copy_the_buffer_quadratically` |
| Rejecting zero-length payloads | every layer above needs a special case for the empty message | `an_empty_frame_is_legal` |
| A limit that only applies after buffering | the limit protects nothing, because the allocation already happened | `a_limit_that_a_real_frame_exceeds_is_an_error_not_a_wait` |

## Follow-ups

- **`bytes::Bytes` instead of `Vec<u8>`** for the handed-out frame, so the copy disappears and a frame can be
  shared down a pipeline without cloning.
- **A `tokio_util::codec::Decoder` impl** around the same state machine, which is what makes `Framed<T,
  LengthDelimited>` work over any `AsyncRead`.
- **Lengths beyond `u32`** (a `u64` prefix for large blobs), with the same limit check — the size of the field
  is a protocol decision, the check is not.

## Drills

**X01 · Protocols and framing.** The drill's exercise is exactly this item's failure mode: write the naive
version (parse each `read`) and then feed it a stream split at every possible boundary. Exercise: for a two-frame
stream, loop over every split point, push the two halves separately, and confirm both frames still come out.
There are `len + 1` splits and the naive decoder fails at most of them — which is why "it worked on my machine"
is not an argument in this domain.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The encoder side is item 031
of the C++ ladder's (same big-endian `u32` prefix), rewritten with `Result<Option<…>>` so "wait" and "broken" are
different values. Written for this item: the amortised read offset, the limit check placed before the wait, the
`finish()` end-of-stream report, and the nine tests — including the one-byte-at-a-time delivery and the 2 000
small frames that exercise compaction.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
