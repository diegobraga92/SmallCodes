# 031 · Length-prefixed TCP framing

`recv()` on a TCP socket returns bytes, not messages: half a message, three messages, or a single byte.
This item is the layer that turns that byte stream back into messages — a four-byte big-endian length
prefix, an exact reader that never reads ahead, an incremental decoder that survives arbitrary chunk
splits, and `send_all`/`recv_all` loops that are correct under partial I/O, `EINTR`, `EAGAIN` and a peer
that vanishes mid-frame. No socket appears in the item: the transport is a four-method interface, so
"the client sent this one byte per syscall" is a unit test rather than a bug report.

## Problem

- Wire format: `len:u32` big-endian, then exactly `len` bytes of payload. The payload is opaque here —
  this layer frames, it does not parse (that is item 030's job, one layer up).
- `send_frame(stream, payload)` writes the prefix and the payload, using two `send_all` calls so no
  extra copy is needed; `encode_frame(payload)` is the build-then-send alternative.
- `recv_frame(stream)` reads *exactly* the four prefix bytes and then *exactly* the declared payload.
  `nullopt` means the peer closed cleanly **between** frames; a close inside a frame raises
  `stream_truncated`, so half a message can never be mistaken for a whole one.
- `FrameDecoder` accepts whatever a read returned — any size, any split, including a split inside the
  length prefix — and appends every frame the chunk completed to `out`, keeping the remainder for next
  time. `finish()` is called on close and throws if a frame is still pending.
- Both readers enforce `FrameLimits`: `max_payload` caps what a hostile prefix may cost (checked *before*
  any allocation), `max_buffered` caps what a frame still in flight may hold.
- Refusals are machine-readable `FrameReason`s, not message text: `oversized_frame`, `buffer_overflow`,
  `stream_truncated`, `timeout`, `connection_poisoned`, `failed_write`.
- A zero-length frame is a frame: four zero bytes carry a message of length zero and complete immediately.
- `pump_once(stream, decoder, scratch, out)` is one non-blocking read for a `poll()`-driven loop:
  bytes fed to the decoder, frames emitted, `0` for "nothing ready", `nullopt` for "peer closed".
- Any frame that cannot be framed poisons the decoder permanently. A length-prefixed stream has no
  delimiter to resynchronise on, so the only correct recovery is closing the connection.

## Interface

```cpp
namespace ladder {

using Byte       = std::byte;
using Bytes      = std::vector<Byte>;
using ByteSpan   = std::span<const Byte>;
using MutByteSpan = std::span<Byte>;

struct FrameLimits { std::uint32_t max_payload{1u << 20}; std::size_t max_buffered{1u << 21}; };

enum class FrameReason { oversized_frame, buffer_overflow, stream_truncated,
                         timeout, connection_poisoned, failed_write };
const char* reason_name(FrameReason reason) noexcept;

class FrameError : public std::runtime_error {         // what() for logs, reason() for policy
    FrameReason   reason()   const noexcept;
    std::uint32_t declared() const noexcept;           // the length the peer claimed
};

std::array<Byte, 4> length_prefix(std::uint32_t length) noexcept;
std::uint32_t       declared_length(ByteSpan prefix) noexcept;
Bytes               encode_frame(ByteSpan payload, FrameLimits limits = {});

class FrameDecoder {
public:
    explicit FrameDecoder(FrameLimits limits = {});

    void feed(ByteSpan chunk, std::vector<Bytes>& out);  // any split, any chunk size
    void finish() const;                                // stream closed: throws on half a frame

    std::size_t   buffered()        const noexcept;      // bytes held for the frame in flight
    std::uint32_t declared()        const noexcept;
    std::uint64_t frames_received() const noexcept;
    bool          poisoned()        const noexcept;
};

// The transport seam: the only four things this layer needs, so a socket is ~15 lines of adapter.
enum class IoStatus { ok, would_block, interrupted, closed };
struct IoResult { std::ptrdiff_t bytes; IoStatus status; /* moved/would_block/interrupted/closed */ };
struct IoSettings { std::chrono::milliseconds stall_timeout{5000}; };

class ByteStream {
public:
    virtual IoResult read(MutByteSpan dst) = 0;
    virtual IoResult write(ByteSpan src) = 0;
    virtual bool wait_readable(std::chrono::milliseconds timeout) = 0;
    virtual bool wait_writable(std::chrono::milliseconds timeout) = 0;
};

void                  send_all(ByteStream& out, ByteSpan src, IoSettings = {});
void                  send_frame(ByteStream& out, ByteSpan payload, FrameLimits = {}, IoSettings = {});
std::optional<Bytes>  recv_frame(ByteStream& in, FrameLimits = {}, IoSettings = {});

## Why this design

1. **A byte stream is not a message stream.** The seed, `refreshers/22_network_ipc.cpp`, does
   `recv(fd, buffer, sizeof(buffer) - 1)` and treats the result as one message. It is not one message:
   that call can return half a message, three messages, or one byte, and the matching `send()` may accept
   only part of what you gave it. Every rule below exists because of that single sentence, and the demo
   sends a 23-byte message one byte per write to make it visible.
2. **A length prefix, not a delimiter.** An in-band delimiter (newline, `\0`, `\r\n`) has to be escaped
   in the payload or the framing is ambiguous, and scanning for it costs O(payload) before you can even
   start copying. Four bytes of arithmetic say exactly how much to read, and the payload stays opaque —
   arbitrary binary, including delimiters and NULs. The price is that a wrong length is unrecoverable,
   which is why the decoder poisons itself instead of guessing (point 9).
3. **Big-endian on the wire.** This is the complement of item 030: that frame is an in-memory record where
   little-endian was a stated local convention, this one crosses a network where `htonl`/`ntohl` and the
   classic `04 03 02 01` sighting live. `length_prefix`/`declared_length` assemble from bytes with shifts,
   never a `reinterpret_cast<const std::uint32_t*>`, and `test_prefix_is_big_endian` pins both directions:
   `0x01020304` is `01 02 03 04` and `0xffffffff` is `ff ff ff ff`.
4. **Four bytes of arithmetic decide whether the rest is worth accepting.** The declared length is
   compared against `max_payload` *before* anything is allocated from it. A peer claiming 4 GiB costs four
   bytes of read and one comparison; `test_oversized_prefix_is_refused_before_any_allocation` proves it on
   both readers by asserting the stream was asked for at most four bytes (`max_requested_read() == 4`),
   and the demo prints the same number. `std::vector(count)` from an unvalidated prefix is a remote
   out-of-memory in one line.
5. **Loops, not single calls.** `send_all` and the internal `fill` make progress one partial transfer at a
   time and only return when the last byte is out or in. `interrupted` (`EINTR`: a signal arrived
   mid-call) retries with no bookkeeping at all, because nothing moved; `would_block` (`EAGAIN`) waits for
   readiness; `closed` in the middle of a transfer is an error with the byte count that *did* arrive.
   `test_partial_writes_and_eintr_are_not_failures` scripts two `EINTR`s and two short writes into one
   nine-byte frame and asserts the exact call count afterwards.
6. **Two readers, because there are two shapes of code.** `recv_frame` reads exactly what it needs — no
   buffer, no over-read, one frame at a time — which is right for a thread per connection. `FrameDecoder`
   accepts arbitrary chunks and hands out every frame a chunk completed, which is what an event loop has:
   `read()` returns whatever arrived, `pump_once` feeds it, the loop dispatches. The no-read-ahead test
   queues two frames, reads the first, and asserts exactly 9 bytes (4 + 5) left the pipe — the second
   message cannot have been consumed early.
7. **EOF at a frame boundary is not EOF inside a frame.** A peer that closes after the last byte of a
   message has said "no more messages" — `recv_frame` returns `nullopt` and `finish()` is silent. A peer
   that closes two bytes into a prefix or halfway through a payload has truncated a message, which is an
   error and is reported as one. `test_every_truncation_is_rejected` closes the pipe at every truncation
   point of a nine-byte frame (all 1–3-byte partial prefixes, 4–8-byte partial payloads) and requires the
   clean case only at the boundary.
8. **The timeout is per stall, not per message.** `would_block` waits up to `stall_timeout` and then
   retries; a peer that drips one byte every four seconds keeps the connection alive forever while
   holding a frame buffer. That is a slowloris, and this layer alone cannot stop it — the fix belongs one
   level up, with a wall-clock deadline per message (`max_buffered` bounds the *memory* it can pin, not
   the time). Stated as a limitation instead of pretending the timeout covers it: what this layer
   guarantees is that a peer which goes *completely* quiet for `stall_timeout` is a `timeout`, which is
   exactly what `test_read_stalls_and_interrupts` asserts.

std::optional<std::size_t> pump_once(ByteStream& in, FrameDecoder& decoder, MutByteSpan scratch,
                                     std::vector<Bytes>& out);
9. **A zero-length frame is a frame.** `00 00 00 00` carries a message of length zero, not the absence of
   one, and the decoder completes it the moment the prefix lands — no payload read, no `remaining == 0`
   edge case left to a second chunk that will never come. The test also feeds eight zero bytes at once and
   requires two frames, not one, because a `std::string_view` literal in the test data would silently stop
   at the first NUL.
10. **A framing error poisons the decoder.** After `oversized_frame` or `buffer_overflow` the stream has no
    recoverable position: there is no delimiter to skip to, so the next four bytes are payload, not a
    length, and every "resync" heuristic turns a corrupt connection into a plausible-looking one. Every
    later `feed`/`finish` throws `connection_poisoned`, which is a signal to the caller, not a puzzle:
    close the connection. `test_a_poisoned_decoder_stays_poisoned` re-feeds a perfectly valid frame into a
    poisoned decoder and requires the refusal anyway.
11. **Zero progress is a failure, not a retry.** A stream that reports `ok` while moving zero bytes would
    make `send_all`, `fill` and `pump_once` spin at 100% CPU forever. `reject_zero_progress` turns it into
    `failed_write` immediately; `test_a_stream_that_moves_nothing_is_a_failure` scripts exactly that lie,
    for both directions, and requires a throw rather than a hang.
12. **The writer refuses what the reader rejects.** Both ends take the same `FrameLimits`, so a payload
    over `max_payload` is refused before it reaches the wire and the two ends cannot disagree about what
    is legal. `test_send_side_refusals` checks `send_frame` and `encode_frame` both refuse, with
    `oversized_frame` and the offending length in `declared()`.
13. **`std::byte` and `std::span`, shifts instead of casts.** The payload is bytes, not `char`, so a test
    cannot accidentally treat it as a C string; wire numbers are assembled byte by byte, so alignment and
    host endianness never enter. The one `reinterpret_cast` in the item is quarantined in `as_bytes`
    (`char*` ↔ `std::byte*` at a char boundary, the cast W06 allows).
14. **The bytes of a frame are copied once.** `FrameDecoder::feed` copies each payload byte straight into
    the buffer of the frame it belongs to and *moves* the finished buffer to the caller, so there is no
    compaction step, no second copy, and no view that can be invalidated by the next `feed`. The
    throughput line in the demo (200k frames, ~300 ns/frame at `-O1` with sanitizers on) is the number
    this buys, and it is the reason `feed` takes `std::vector<Bytes>&` rather than returning a lazy view.
15. **The transports are in the item, not in a test framework.** `MemoryPipe` moves at most `per_write`
    bytes per `write` and `per_read` per `read` with an optional capacity, so partial I/O and `EAGAIN`
    happen whether the caller asked or not; `ScriptedStream` scripts the cases a kernel will not produce on
    demand (`EINTR` mid-frame, a peer that vanishes inside a payload, a zero-progress lie) and records
    what it was asked for. That is why sixteen tests can cover the whole contract without a socket, a
    fork, or a sleep.

## Complexity

| operation | cost |
|---|---|
| `length_prefix` / `declared_length` | O(1) — four byte stores or four shifts, `noexcept`, no allocation |
| `encode_frame` | O(payload) — one allocation, one copy into the frame |
| `send_frame` | O(payload) bytes moved, two `send_all` calls (prefix, payload); no second copy of the payload |
| `recv_frame` | O(payload) time and space and **exactly** `4 + payload` bytes read — never one byte more |
| `FrameDecoder::feed` | O(bytes fed): each payload byte copied once, each completed frame moved out |
| decoder memory | only the frame in flight, bounded by `max_buffered`; O(1) while idle |
| `pump_once` | one `read()` (plus retries on `EINTR`) and the `feed` cost |
| refused frame | O(1) — one comparison against `max_payload`, before any allocation |


## What breaks

| break | symptom | pinned by |
|---|---|---|
| `recv(fd, buf, sizeof buf)` treated as one message | half a message parses as a whole one, or three messages become one | `test_one_byte_at_a_time`, the demo's 1-byte pipe |
| Trusting the declared length before checking it | a 4-byte prefix makes you allocate 4 GiB | `test_oversized_prefix_is_refused_before_any_allocation` (`max_requested_read() == 4`) |
| Reading the payload with `read()` once | short payloads on any busy socket; correct only on loopback, at 3 a.m., once | `test_every_truncation_is_rejected` |
| `EINTR` treated as failure or as `closed` | a debugger attach or a `SIGALRM` kills a healthy connection | `test_partial_writes_and_eintr_are_not_failures` |
| `EAGAIN` treated as `closed` | non-blocking sockets lose frames under load | `test_read_stalls_and_interrupts` |
| No wait, or an infinite wait, on `would_block` | 100% CPU spin, or a hang that outlives `SIGTERM` | the timeout case in the same test |
| Retrying a stream that moves 0 bytes | infinite loop at 100% CPU — the classic spin bug | `test_a_stream_that_moves_nothing_is_a_failure` |
| `read() == 0` treated as "empty message" | a closed peer looks like a peer sending empty frames | `test_every_truncation_is_rejected`, `recv_frame` → `nullopt` |
| Half a frame on close treated as a frame | the worst outcome for a protocol: partial data that looks valid | `test_every_truncation_is_rejected` (every prefix 1–8 bytes) |
| Resynchronising after a bad length | plausible garbage: the next frames are parsed out of shifted payload | `test_a_poisoned_decoder_stays_poisoned` |
| No bound on the frame in flight | a peer sending a prefix and then dribbling pins memory per connection (slowloris) | `test_buffer_overflow_bounds_a_frame_in_flight` |
| `MSG_WAITALL` believed to fix framing | it does not: it can still return short, and it still cannot split messages | the exact-reader test reads one frame at a time by construction |
| A host-endian prefix | works on x86 ↔ x86, fails on the first big-endian peer or on the wire capture | `test_prefix_is_big_endian` |
| `reinterpret_cast<const u32*>(prefix)` | UB on unaligned offsets, and a type pun in the same step | `frame_detail::load_be32` assembles from bytes |
| Test data as `"\x00\x00\x00\x00"` in a `string_view` | the literal stops at the first NUL and the test tests nothing | `prefix_bytes(n)` / `Bytes(8, Byte{0})` in the tests |
| `span::subspan(off, count)` treated as a clamp | out-of-bounds read the moment the last chunk is short — found by ASan in the demo, not by eye | the demo's chunk loop sizes the last chunk with `std::min` |
| Retaining a `ByteSpan` into the chunk after `feed` returns | a dangling view: the caller reuses its buffer on the next read | `feed` copies once and moves the frame out |

## Drills

**X06 · Length-prefixed TCP with framing.** This item *is* the drill, minus the sockets: the four-byte
big-endian prefix, `send_all`/`recv_all` with partial I/O and `EINTR`, the readiness wait with a timeout,
clean shutdown, and a client that sends three messages are all here (`test_many_frames_through_a_narrow_pipe`
is the "three messages" case with a hundred). The break step maps one-to-one onto
`test_oversized_prefix_is_refused_before_any_allocation`: send a prefix claiming 4 GiB and watch the
receiver refuse it *without allocating*, which the recorded `max_requested_read() == 4` proves rather than
asserts. "Done when frames survive a client that deliberately sends 1 byte at a time" is
`test_one_byte_at_a_time`. What is left to do by hand is the adapter: `read` → `::recv` (`0` = closed,
`EAGAIN` = would_block, `EINTR` = interrupted), `wait_readable` → `poll(POLLIN)`, and the same two for
write — about fifteen lines, which is the point of the seam.

**X01 · `fd` ownership (composition).** The socket adapter is a file descriptor, so the "who closes it"
question arrives immediately: a `ByteStream` that owns an `fd` needs the RAII wrapper from item 002, and
`close_writer()` here is the half-close (`shutdown(fd, SHUT_WR)`) that gives the peer a clean EOF at a
frame boundary instead of an `ECONNRESET` in the middle of one.

## Provenance

Seeded from `refreshers/22_network_ipc.cpp` (the TCP client/server pair, the `recv`-into-a-buffer loop,
and the `poll()` with timeout shape, plus the `send`-may-be-partial lesson that the refresher states but
does not exercise). Written for this item: the big-endian `len:u32` frame with `length_prefix` /
`declared_length` / `encode_frame`, the `FrameDecoder` state machine with poison-on-error, the
`ByteStream` seam and its `IoStatus`/`IoResult` split (so `EINTR` is not `-1`), `send_all` / `fill` /
`send_frame` / `recv_frame` / `pump_once`, the `FrameLimits` pair enforced by both ends, the
`FrameReason`/`FrameError` pair with `declared()`, `MemoryPipe` and `ScriptedStream` as in-memory
transports, and the sixteen tests — in particular the all-splits, all-truncations and one-byte-at-a-time
sweeps, which are what turn "handle partial I/O" from a comment into a check.

The cost that is deliberately *not* here: no checksum (a length prefix detects truncation, not corruption —
that is a layer above), no compression, no encryption, no TLS, and no multiplexing. There is also no
per-message wall-clock deadline: `stall_timeout` covers a peer that goes quiet, not one that dribbles.


// In-memory transports, for tests and for the demo.
struct PipeOptions { std::size_t per_write{4096}, per_read{4096}, capacity{0};
                     int write_interruptions{0}, read_interruptions{0}; };
class MemoryPipe   { ByteStream& writer(); ByteStream& reader(); void close_writer(); /* counters */ };
class ScriptedStream final : public ByteStream { /* deliver / would_block / interrupted / closed */ };

}  // namespace ladder
```
