/// @file
/// Length-prefixed framing: turning a byte stream into messages, and refusing the frames that lie.
///
/// `refreshers/22_network_ipc.cpp` does `recv(fd, buffer, sizeof(buffer) - 1)` and treats the result as
/// one message. It is not one message: TCP is a byte stream, so that call can return half a message,
/// three messages, or a single byte, and the seed's `send()` can likewise accept only part of what you
/// gave it. This item is the layer that fixes that, without a socket in sight — the framing rules are
/// the interesting part, and they are testable only if the transport is a seam.
///
/// Wire format (network byte order, because this is a wire):
/// ```
/// frame := len:u32be  payload:len        len may be 0; payload may contain any byte
/// ```
///
/// * **A length prefix, not a delimiter.** Payload bytes are opaque: no escaping, no scanning, no
///   "what if the data contains the terminator". The price is that a bad length cannot be
///   resynchronised — there is no next delimiter to skip to — so a framing error is fatal for the
///   connection and the decoder says so (`connection_poisoned`) instead of pretending it can recover.
/// * **Big-endian on the wire.** This is the complement of item 030: that frame is an in-memory record
///   where little-endian was a local convention, this one is on a network where `htonl`, `ntohl` and
///   every protocol document in existence use big-endian. The test asserts `5` is `00 00 00 05`.
/// * **The prefix is validated before any payload is allocated.** Four bytes claiming 4 GiB must be
///   refused by four bytes of arithmetic, not by `resize(0xFFFFFFFF)` and an OOM. The test feeds
///   exactly the four prefix bytes and asserts that nothing else was ever requested from the stream.
/// * **Loops, not single calls.** `send_all`/`recv_all` make progress one partial transfer at a time,
///   retry `interrupted` (SIGINT inside `read`, alarm timers, debugger attach) without losing bytes or
///   counting it as failure, and treat `would_block` as "wait for readiness", never as an error.
/// * **Two readers, because there are two shapes of code.** `recv_frame` reads *exactly* the bytes it
///   needs — no buffer, no over-read, one frame at a time — which is right for a thread per connection.
///   `FrameDecoder` accepts arbitrary chunks and hands out every frame a chunk completed, which is what
///   a `poll()` loop needs when one 64 KiB read spans several frames. Neither is more correct; the
///   surrounding event loop decides.
/// * **EOF at a frame boundary is not EOF inside a frame.** A peer that closes after the last byte of a
///   message has said "no more messages" (`recv_frame` returns `nullopt`); a peer that closes after two
///   bytes of a length prefix has truncated a message, which is an error and must be reported as one.
/// * **The timeout is per stall, not per message.** `would_block` waits up to `stall_timeout` and then
///   retries; a peer that drips one byte every four seconds keeps the connection alive forever. That is
///   the slowloris hole, it is listed under "what breaks", and the fix is a whole-message deadline
///   layered above this code rather than a bigger number in it.
/// * **The writer refuses what the reader rejects.** Both sides take the same `FrameLimits`, so a frame
///   this build would not accept cannot leave this build either. An invalid frame becomes
///   unrepresentable from this side of the link.
/// * **A zero-length frame is a frame.** With an explicit length, "heartbeat with no body" and "no
///   message" stay distinguishable; the encoder, the decoder and both readers all keep the difference.

#include <algorithm>
#include <array>
#include <chrono>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <deque>
#include <memory>
#include <optional>
#include <span>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace ladder {

using Byte = std::byte;
using Bytes = std::vector<Byte>;
using ByteSpan = std::span<const Byte>;
using MutByteSpan = std::span<Byte>;

inline Byte* as_bytes(char* text) noexcept { return reinterpret_cast<Byte*>(text); }
inline const Byte* as_bytes(const char* text) noexcept {
    return reinterpret_cast<const Byte*>(text);
}

/// The budget both ends agree on. `max_payload` is the DoS bound (what a hostile four-byte prefix is
/// allowed to cost you); `max_buffered` bounds what the incremental decoder may hold while a frame is
/// still arriving, which is the bound that matters when the peer never finishes what it started.
struct FrameLimits {
    std::uint32_t max_payload{1u << 20};  // 1 MiB per message
    std::size_t max_buffered{1u << 21};   // 2 MiB held for frames in flight
};

enum class FrameReason {
    oversized_frame,      // the prefix declares more than limits.max_payload
    buffer_overflow,      // a frame still in flight outgrew limits.max_buffered
    stream_truncated,     // the peer closed in the middle of a prefix or a payload
    timeout,              // the peer went quiet while we waited for it
    connection_poisoned,  // reused after a fatal framing error: there is nothing to resynchronise to
    failed_write,         // the peer closed while we were sending, or a stream that moved nothing
};

inline const char* reason_name(FrameReason reason) noexcept {
    switch (reason) {
        case FrameReason::oversized_frame: return "oversized_frame";
        case FrameReason::buffer_overflow: return "buffer_overflow";
        case FrameReason::stream_truncated: return "stream_truncated";
        case FrameReason::timeout: return "timeout";
        case FrameReason::connection_poisoned: return "connection_poisoned";
        case FrameReason::failed_write: return "failed_write";
    }
    return "unknown";
}

/// One exception type with a machine-readable reason, plus the length the peer claimed when that is the
/// interesting number: "peer declared 4096 bytes, limit is 1024" is a log line, a metric and a test
/// assertion at once, and it is what `what()` alone cannot give you.
class FrameError : public std::runtime_error {
public:
    FrameError(FrameReason reason, std::string message, std::uint32_t declared = 0)
        : std::runtime_error(std::move(message)), reason_(reason), declared_(declared) {}

    FrameReason reason() const noexcept { return reason_; }
    std::uint32_t declared() const noexcept { return declared_; }

private:
    FrameReason reason_;
    std::uint32_t declared_;
};

namespace frame_detail {

/// The only two operations a wire format needs, spelled so nobody can "tidy" them into a pointer cast:
/// assemble from bytes on the way in, split into bytes on the way out. Alignment never enters into it.
inline std::uint32_t load_be32(ByteSpan src) noexcept {
    return (std::to_integer<std::uint32_t>(src[0]) << 24) |
           (std::to_integer<std::uint32_t>(src[1]) << 16) |
           (std::to_integer<std::uint32_t>(src[2]) << 8) |
            std::to_integer<std::uint32_t>(src[3]);
}

inline void store_be32(std::uint32_t value, MutByteSpan dst) noexcept {
    dst[0] = static_cast<Byte>(value >> 24);
    dst[1] = static_cast<Byte>(value >> 16);
    dst[2] = static_cast<Byte>(value >> 8);
    dst[3] = static_cast<Byte>(value);
}

}  // namespace frame_detail

inline std::array<Byte, 4> length_prefix(std::uint32_t length) noexcept {
    std::array<Byte, 4> prefix{};
    frame_detail::store_be32(length, prefix);
    return prefix;
}

/// Reads the declared length out of a four-byte prefix, the way a receiver does before it decides
/// whether the number is believable.
inline std::uint32_t declared_length(ByteSpan prefix) noexcept {
    return frame_detail::load_be32(prefix.first(4));
}

/// Encodes one frame in memory, for tests and for the writev-style "build then send" path. The length is
/// taken from the payload that exists, so a frame can never claim a size it does not have.
Bytes encode_frame(ByteSpan payload, FrameLimits limits = {});

/// Incremental framing for a caller that reads whatever the kernel gives it. Feed it chunks of any size,
/// in any split, including splits inside a length prefix; it appends every frame the chunk completed to
/// `out` and keeps the remainder for next time. The bytes of a frame are copied exactly once (chunk into
/// the frame buffer) and the finished frame is *moved* to the caller, so the buffer never needs
/// compaction and no view into it can dangle.
///
/// A refused frame poisons the decoder: after `oversized_frame` or `buffer_overflow` the stream has no
/// recoverable position, because a length-prefixed stream has no delimiter to resynchronise on. Every
/// further call throws `connection_poisoned` — the caller's only correct move is to close the connection.
class FrameDecoder {
public:
    explicit FrameDecoder(FrameLimits limits = {}) : limits_(limits) {}

    void feed(ByteSpan chunk, std::vector<Bytes>& out) {
        check_alive();
        std::size_t off = 0;
        while (off < chunk.size()) {
            if (!have_declared_) {
                const std::size_t take = std::min<std::size_t>(4 - prefix_have_, chunk.size() - off);
                std::copy_n(chunk.begin() + static_cast<std::ptrdiff_t>(off),
                            static_cast<std::ptrdiff_t>(take),
                            prefix_.begin() + static_cast<std::ptrdiff_t>(prefix_have_));
                prefix_have_ += take;
                off += take;
                if (prefix_have_ < 4) break;  // the chunk ended in the middle of a prefix
                declared_ = declared_length(prefix_);
                have_declared_ = true;
                // Four bytes of arithmetic decide whether the rest is worth accepting. Nothing has been
                // allocated from the claimed length at this point, and nothing will be beyond it.
                if (declared_ > limits_.max_payload) {
                    poison(FrameReason::oversized_frame, declared_);
                }
                if (declared_ == 0) {  // a zero-length frame is complete the moment its prefix is
                    complete(Bytes{}, out);
                }
                continue;
            }

            const std::size_t remaining = declared_ - payload_.size();
            if (remaining == 0) {  // a zero-length frame is complete as soon as its prefix is
                complete(Bytes{}, out);
                continue;
            }

            const std::size_t take = std::min(remaining, chunk.size() - off);
            if (payload_.size() + take > limits_.max_buffered) {
                poison(FrameReason::buffer_overflow, declared_);
            }
            const ByteSpan bytes = chunk.subspan(off, take);
            payload_.insert(payload_.end(), bytes.begin(), bytes.end());
            off += take;
            if (payload_.size() == declared_) complete(std::move(payload_), out);
        }
    }

    /// Called when the peer closes. A half-read frame is a truncated message, not a short one.
    void finish() const {
        check_alive();
        if (prefix_have_ != 0 || have_declared_) {
            throw FrameError(FrameReason::stream_truncated,
                             "stream closed with " + std::to_string(buffered()) +
                                 " byte(s) of a frame still pending");
        }
    }

    /// Bytes held for the frame in progress (a partial prefix counts).
    std::size_t buffered() const noexcept { return prefix_have_ + payload_.size(); }
    /// Payload length of the frame in progress, or 0 while the prefix is incomplete.
    std::uint32_t declared() const noexcept { return declared_; }
    std::uint64_t frames_received() const noexcept { return frames_received_; }
    bool poisoned() const noexcept { return poisoned_; }

private:
    void complete(Bytes frame, std::vector<Bytes>& out) {
        out.push_back(std::move(frame));
        ++frames_received_;
        payload_ = Bytes{};
        declared_ = 0;
        prefix_have_ = 0;
        have_declared_ = false;
    }

    [[noreturn]] void poison(FrameReason reason, std::uint32_t declared) {
        poisoned_ = true;
        std::string message = std::string("frame rejected: ") + reason_name(reason);
        if (reason == FrameReason::oversized_frame) {
            message += " (peer declared " + std::to_string(declared) + " bytes, limit " +
                       std::to_string(limits_.max_payload) + ")";
        }
        throw FrameError(reason, std::move(message), declared);
    }

    void check_alive() const {
        if (poisoned_) {
            throw FrameError(FrameReason::connection_poisoned,
                             "decoder poisoned by an earlier framing error; close the connection");
        }
    }

    FrameLimits limits_;
    std::array<Byte, 4> prefix_{};
    std::size_t prefix_have_ = 0;
    Bytes payload_;                 // bytes of the frame in progress
    std::uint32_t declared_ = 0;
    bool have_declared_ = false;
    std::uint64_t frames_received_ = 0;
    bool poisoned_ = false;
};

// ---------------------------------------------------------------------------------------------
// The transport seam: the only three things this layer needs from a socket.
// ---------------------------------------------------------------------------------------------

/// What one `read`/`write` attempt did. `ok` means bytes moved; the other three move nothing.
///   - `would_block` is `EAGAIN`/`EWOULDBLOCK`: the socket is healthy, the peer is just not ready.
///   - `interrupted` is `EINTR`: a signal arrived mid-call. It is not a failure and must not be counted
///     as progress, which is exactly why it is a separate status and not `-1`.
///   - `closed` is `read() == 0` (orderly shutdown) or `EPIPE`/`ECONNRESET` on write.
enum class IoStatus { ok, would_block, interrupted, closed };

struct IoResult {
    std::ptrdiff_t bytes = 0;
    IoStatus status = IoStatus::closed;

    static IoResult moved(std::ptrdiff_t count) noexcept { return {count, IoStatus::ok}; }
    static IoResult would_block() noexcept { return {0, IoStatus::would_block}; }
    static IoResult interrupted() noexcept { return {0, IoStatus::interrupted}; }
    static IoResult closed() noexcept { return {0, IoStatus::closed}; }
};

struct IoSettings {
    /// How long one readiness wait may take before the transfer is declared dead. This is the
    /// `SO_RCVTIMEO`-equivalent of the layer, and it is deliberately *per stall* rather than per
    /// message — see the slowloris row in the README.
    std::chrono::milliseconds stall_timeout{5000};
};

/// A duplex byte stream. A POSIX socket maps onto this in about fifteen lines:
/// `read()` → `::read` (0 = closed, `EAGAIN` = would_block, `EINTR` = interrupted),
/// `wait_readable()` → `poll()` with `POLLIN`, `wait_writable()` → `poll()` with `POLLOUT`.
/// The in-memory implementations below are the same contract without a kernel, which is what makes
/// "the peer sent this one byte at a time" a unit test instead of a bug report.
class ByteStream {
public:
    virtual ~ByteStream() = default;

    virtual IoResult read(MutByteSpan dst) = 0;
    virtual IoResult write(ByteSpan src) = 0;
    virtual bool wait_readable(std::chrono::milliseconds timeout) = 0;
    virtual bool wait_writable(std::chrono::milliseconds timeout) = 0;
};

namespace io_detail {

/// A stream that reports success while moving no bytes would make every loop below spin forever, so it is
/// treated as a broken peer rather than retried.
inline void reject_zero_progress(const IoResult& r, std::string_view trying) {
    if (r.status == IoStatus::ok && r.bytes <= 0) {
        throw FrameError(FrameReason::failed_write,
                         std::string(trying) + ": stream reported success while moving 0 bytes");
    }
}

/// Fills `dst` completely. Returns false only for the one benign case: the stream ended before the very
/// first byte and the caller said that is a clean end (`eof_at_start_is_clean`). Every other close is a
/// truncated message and throws with the byte count that did arrive, because "short read" is the bug this
/// whole item exists to remove.
inline bool fill(ByteStream& in, MutByteSpan dst, IoSettings settings, bool eof_at_start_is_clean) {
    std::size_t got = 0;
    while (got < dst.size()) {
        const IoResult r = in.read(dst.subspan(got));
        reject_zero_progress(r, "recv_all");
        switch (r.status) {
            case IoStatus::ok:
                got += static_cast<std::size_t>(r.bytes);
                break;
            case IoStatus::interrupted:
                break;
            case IoStatus::would_block:
                if (!in.wait_readable(settings.stall_timeout)) {
                    throw FrameError(FrameReason::timeout, "recv_all: peer went quiet after " +
                                                               std::to_string(got) + " of " +
                                                               std::to_string(dst.size()) + " bytes");
                }
                break;
            case IoStatus::closed:
                if (got == 0 && eof_at_start_is_clean) return false;
                throw FrameError(FrameReason::stream_truncated,
                                 "recv_all: stream closed after " + std::to_string(got) + " of " +
                                     std::to_string(dst.size()) + " bytes");
        }
    }
    return true;
}

}  // namespace io_detail

/// Writes all of `src`, one partial transfer at a time. Returns only when the last byte is out.
inline void send_all(ByteStream& out, ByteSpan src, IoSettings settings = {}) {
    std::size_t sent = 0;
    while (sent < src.size()) {
        const IoResult r = out.write(src.subspan(sent));
        io_detail::reject_zero_progress(r, "send_all");
        switch (r.status) {
            case IoStatus::ok:
                sent += static_cast<std::size_t>(r.bytes);
                break;
            case IoStatus::interrupted:
                break;  // EINTR: nothing was sent, so retry immediately with no bookkeeping
            case IoStatus::would_block:
                if (!out.wait_writable(settings.stall_timeout)) {
                    throw FrameError(FrameReason::timeout, "send_all: peer stopped reading after " +
                                                               std::to_string(sent) + " of " +
                                                               std::to_string(src.size()) + " bytes");
                }
                break;
            case IoStatus::closed:
                throw FrameError(FrameReason::failed_write,
                                 "send_all: peer closed after " + std::to_string(sent) + " of " +
                                     std::to_string(src.size()) + " bytes");
        }
    }
}

/// Sends one frame: the four-byte length, then the payload. Two writes rather than one copy, which is
/// deliberate — `writev`/`MSG_MORE` collapses them when the extra segment matters, and `encode_frame`
/// is the copy-and-send-once alternative for small messages.
inline void send_frame(ByteStream& out, ByteSpan payload, FrameLimits limits = {},
                       IoSettings settings = {}) {
    if (payload.size() > limits.max_payload) {
        throw FrameError(FrameReason::oversized_frame,
                         "send_frame: refusing to send " + std::to_string(payload.size()) +
                             " bytes, limit is " + std::to_string(limits.max_payload),
                         static_cast<std::uint32_t>(payload.size()));
    }
    const std::array<Byte, 4> prefix = length_prefix(static_cast<std::uint32_t>(payload.size()));
    send_all(out, prefix, settings);
    send_all(out, payload, settings);
}

/// Reads exactly one frame, and not one byte more: 4 bytes of prefix, then exactly the length it declared.
/// `nullopt` means the peer closed cleanly *between* frames. Anything else that ends early raises
/// `stream_truncated`, so a caller cannot mistake half a message for a whole one.
inline std::optional<Bytes> recv_frame(ByteStream& in, FrameLimits limits = {},
                                       IoSettings settings = {}) {
    std::array<Byte, 4> prefix{};
    if (!io_detail::fill(in, prefix, settings, /*eof_at_start_is_clean=*/true)) return std::nullopt;

    const std::uint32_t length = declared_length(prefix);
    if (length > limits.max_payload) {
        // Four bytes of arithmetic, before a single payload byte is asked for or allocated.
        throw FrameError(FrameReason::oversized_frame,
                         "recv_frame: peer declared " + std::to_string(length) + " bytes, limit is " +
                             std::to_string(limits.max_payload),
                         length);
    }

    Bytes payload(length);
    io_detail::fill(in, payload, settings, /*eof_at_start_is_clean=*/false);
    return payload;
}

/// One non-blocking read attempt for a `poll()`-driven loop: whatever bytes are available now go into the
/// decoder and every frame they completed goes into `out`. Returns the byte count fed, `0` when the peer
/// has nothing ready yet, and `nullopt` when it closed (call `decoder.finish()` to catch a half-frame).
/// The readiness wait itself stays with the caller — a multiplexed loop has its own `poll()` to run.
inline std::optional<std::size_t> pump_once(ByteStream& in, FrameDecoder& decoder, MutByteSpan scratch,
                                            std::vector<Bytes>& out) {
    while (true) {
        const IoResult r = in.read(scratch);
        io_detail::reject_zero_progress(r, "pump_once");
        if (r.status == IoStatus::interrupted) continue;
        if (r.status == IoStatus::would_block) return std::size_t{0};
        if (r.status == IoStatus::closed) return std::nullopt;
        const std::size_t fed = static_cast<std::size_t>(r.bytes);
        if (fed > 0) decoder.feed(scratch.first(fed), out);
        return fed;
    }
}

inline Bytes encode_frame(ByteSpan payload, FrameLimits limits) {
    if (payload.size() > limits.max_payload) {
        throw FrameError(FrameReason::oversized_frame,
                         "encode_frame: refusing to encode " + std::to_string(payload.size()) +
                             " bytes, limit is " + std::to_string(limits.max_payload),
                         static_cast<std::uint32_t>(payload.size()));
    }
    Bytes frame(4 + payload.size());
    frame_detail::store_be32(static_cast<std::uint32_t>(payload.size()), frame);
    std::copy(payload.begin(), payload.end(), frame.begin() + 4);
    return frame;
}

// ---------------------------------------------------------------------------------------------
// Two in-memory transports: the reason the rules above are testable rather than merely stated.
// ---------------------------------------------------------------------------------------------

/// The knobs of the in-memory pipe below. A separate type because a nested class with default member
/// initialisers cannot be used as a default argument inside its own enclosing class definition.
struct PipeOptions {
    std::size_t per_write{4096};  // largest transfer one write() call will move
    std::size_t per_read{4096};   // largest transfer one read() call will return
    std::size_t capacity{0};      // 0 = unbounded; otherwise the buffered byte ceiling
    int write_interruptions{0};   // inject this many EINTRs before writes make progress
    int read_interruptions{0};    // ... and before reads make progress
};

/// A one-way pipe with a "socket buffer" you can shrink. Every write and read moves at most
/// `per_write`/`per_read` bytes, so partial I/O happens whether you asked for it or not, and a `capacity`
/// makes it return `would_block` exactly the way a full kernel buffer does. Single-threaded by design:
/// nothing can arrive while you wait, so `wait_readable()` reports the truth (data or nothing) and a
/// `wait_writable()` on a full pipe reports the timeout — which is how "the peer never drained" becomes a
/// test instead of a hang.
class MemoryPipe {
public:
    explicit MemoryPipe(PipeOptions options = {})
        : options_(options),
          write_interruptions_(options.write_interruptions),
          read_interruptions_(options.read_interruptions) {}

    ByteStream& writer() noexcept { return writer_; }
    ByteStream& reader() noexcept { return reader_; }

    /// Orderly shutdown: the reader sees `closed` once the buffer is drained, never before.
    void close_writer() noexcept { writer_closed_ = true; }
    std::size_t buffered() const noexcept { return buffer_.size(); }
    std::size_t write_calls() const noexcept { return write_calls_; }
    std::size_t read_calls() const noexcept { return read_calls_; }
    std::size_t bytes_accepted() const noexcept { return bytes_accepted_; }
    int interruptions_served() const noexcept { return interruptions_served_; }

private:
    IoResult read_from_pipe(MutByteSpan dst) {
        ++read_calls_;
        if (read_interruptions_ > 0) {
            --read_interruptions_;
            ++interruptions_served_;
            return IoResult::interrupted();
        }
        if (buffer_.empty()) return writer_closed_ ? IoResult::closed() : IoResult::would_block();
        const std::size_t take = std::min({dst.size(), buffer_.size(), options_.per_read});
        for (std::size_t i = 0; i < take; ++i) {
            dst[i] = buffer_.front();
            buffer_.pop_front();
        }
        return IoResult::moved(static_cast<std::ptrdiff_t>(take));
    }

    IoResult write_to_pipe(ByteSpan src) {
        ++write_calls_;
        if (write_interruptions_ > 0) {
            --write_interruptions_;
            ++interruptions_served_;
            return IoResult::interrupted();
        }
        if (writer_closed_) return IoResult::closed();
        if (is_full()) return IoResult::would_block();
        std::size_t take = std::min(src.size(), options_.per_write);
        if (options_.capacity != 0) take = std::min(take, options_.capacity - buffer_.size());
        buffer_.insert(buffer_.end(), src.begin(), src.begin() + static_cast<std::ptrdiff_t>(take));
        bytes_accepted_ += take;
        return IoResult::moved(static_cast<std::ptrdiff_t>(take));
    }

    bool is_full() const noexcept {
        return options_.capacity != 0 && buffer_.size() >= options_.capacity;
    }

    class ReaderEnd final : public ByteStream {
    public:
        explicit ReaderEnd(MemoryPipe& owner) : owner_(&owner) {}
        IoResult read(MutByteSpan dst) override { return owner_->read_from_pipe(dst); }
        IoResult write(ByteSpan) override { return IoResult::would_block(); }  // one-way pipe
        bool wait_readable(std::chrono::milliseconds) override { return owner_->buffered() > 0; }
        bool wait_writable(std::chrono::milliseconds) override { return false; }

    private:
        MemoryPipe* owner_;
    };

    class WriterEnd final : public ByteStream {
    public:
        explicit WriterEnd(MemoryPipe& owner) : owner_(&owner) {}
        IoResult read(MutByteSpan) override { return IoResult::would_block(); }  // one-way pipe
        IoResult write(ByteSpan src) override { return owner_->write_to_pipe(src); }
        bool wait_readable(std::chrono::milliseconds) override { return false; }
        bool wait_writable(std::chrono::milliseconds) override { return !owner_->is_full(); }

    private:
        MemoryPipe* owner_;
    };

    PipeOptions options_;
    std::deque<Byte> buffer_;
    bool writer_closed_ = false;
    std::size_t write_calls_ = 0;
    std::size_t read_calls_ = 0;
    std::size_t bytes_accepted_ = 0;
    int write_interruptions_;
    int read_interruptions_;
    int interruptions_served_ = 0;
    ReaderEnd reader_{*this};
    WriterEnd writer_{*this};
};

/// A stream with a script, for the parts of the socket contract that cannot be provoked on demand: an
/// `EINTR` from a debugger attach, an `EAGAIN` that nobody drains, a peer that vanishes *inside* a frame.
/// Reads pop from the script and fall back to `closed` when it runs out (so "the peer sent exactly these
/// bytes and then hung up" is the default), writes accept everything unless a step says otherwise.
/// It also records what it was asked for, which is how a test proves the receiver refused an oversized
/// prefix *without* asking for its payload: `max_requested_read() == 4`.
class ScriptedStream final : public ByteStream {
public:
    using Ms = std::chrono::milliseconds;

    ScriptedStream& deliver(Bytes chunk) {  // these bytes, in full, on the next read
        reads_.push_back({Kind::bytes, std::move(chunk)});
        return *this;
    }
    ScriptedStream& deliver_text(std::string_view text) {
        Bytes chunk(as_bytes(text.data()), as_bytes(text.data() + text.size()));
        return deliver(std::move(chunk));
    }
    ScriptedStream& read_would_block() { reads_.push_back({Kind::would_block, {}}); return *this; }
    ScriptedStream& read_interrupted() { reads_.push_back({Kind::interrupted, {}}); return *this; }
    ScriptedStream& read_closed() { reads_.push_back({Kind::closed, {}}); return *this; }
    /// `read()` reporting success while moving nothing: the lie that turns a loop into a spin.
    ScriptedStream& read_zero_progress() { reads_.push_back({Kind::zero, {}}); return *this; }

    ScriptedStream& accept_at_most(std::size_t bytes) {
        writes_.push_back({Kind::bytes, {}, bytes});
        return *this;
    }
    ScriptedStream& write_would_block() { writes_.push_back({Kind::would_block, {}}); return *this; }
    ScriptedStream& write_interrupted() { writes_.push_back({Kind::interrupted, {}}); return *this; }
    ScriptedStream& write_closed() { writes_.push_back({Kind::closed, {}}); return *this; }
    ScriptedStream& write_zero_progress() { writes_.push_back({Kind::zero, {}}); return *this; }

    ScriptedStream& read_wait(bool ready) noexcept { read_wait_ = ready; return *this; }
    ScriptedStream& write_wait(bool ready) noexcept { write_wait_ = ready; return *this; }

    IoResult read(MutByteSpan dst) override {
        ++read_calls_;
        max_requested_read_ = std::max(max_requested_read_, dst.size());
        if (reads_.empty()) return IoResult::closed();
        Step step = std::move(reads_.front());
        reads_.pop_front();
        switch (step.kind) {
            case Kind::bytes: {
                const std::size_t take = std::min(dst.size(), step.data.size());
                std::copy(step.data.begin(), step.data.begin() + static_cast<std::ptrdiff_t>(take),
                          dst.begin());
                return IoResult::moved(static_cast<std::ptrdiff_t>(take));
            }
            case Kind::would_block: return IoResult::would_block();
            case Kind::interrupted: return IoResult::interrupted();
            case Kind::zero: return IoResult::moved(0);
            case Kind::closed: break;
        }
        return IoResult::closed();
    }

    IoResult write(ByteSpan src) override {
        ++write_calls_;
        if (writes_.empty()) {  // default: the peer reads as fast as we write
            sent_.insert(sent_.end(), src.begin(), src.end());
            return IoResult::moved(static_cast<std::ptrdiff_t>(src.size()));
        }
        Step step = std::move(writes_.front());
        writes_.pop_front();
        switch (step.kind) {
            case Kind::bytes: {
                const std::size_t take = step.cap == 0 ? src.size() : std::min(src.size(), step.cap);
                sent_.insert(sent_.end(), src.begin(), src.begin() + static_cast<std::ptrdiff_t>(take));
                return IoResult::moved(static_cast<std::ptrdiff_t>(take));
            }
            case Kind::would_block: return IoResult::would_block();
            case Kind::interrupted: return IoResult::interrupted();
            case Kind::zero: return IoResult::moved(0);
            case Kind::closed: break;
        }
        return IoResult::closed();
    }

    bool wait_readable(Ms) override { ++read_waits_; return read_wait_; }
    bool wait_writable(Ms) override { ++write_waits_; return write_wait_; }

    std::size_t read_calls() const noexcept { return read_calls_; }
    std::size_t write_calls() const noexcept { return write_calls_; }
    std::size_t max_requested_read() const noexcept { return max_requested_read_; }
    std::size_t read_waits() const noexcept { return read_waits_; }
    std::size_t write_waits() const noexcept { return write_waits_; }
    const Bytes& sent() const noexcept { return sent_; }

private:
    enum class Kind { bytes, would_block, interrupted, closed, zero };
    struct Step {
        Kind kind;
        Bytes data;
        std::size_t cap = 0;  // writes: accept at most this many bytes (0 = no cap)
    };

    std::deque<Step> reads_;
    std::deque<Step> writes_;
    Bytes sent_;
    std::size_t read_calls_ = 0;
    std::size_t write_calls_ = 0;
    std::size_t max_requested_read_ = 0;
    std::size_t read_waits_ = 0;
    std::size_t write_waits_ = 0;
    bool read_wait_ = false;   // a stalled read in this harness never becomes ready on its own
    bool write_wait_ = false;  // ... and neither does a stalled write
};

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::as_bytes;
using ladder::Byte;
using ladder::ByteSpan;
using ladder::Bytes;
using ladder::ByteStream;
using ladder::FrameDecoder;
using ladder::FrameError;
using ladder::FrameLimits;
using ladder::FrameReason;
using ladder::MemoryPipe;
using ladder::reason_name;
using ladder::ScriptedStream;

int failures = 0;

void check(bool ok, std::string_view what) {
    if (!ok) {
        std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data());
        ++failures;
    }
}

template <class A, class B>
void check_eq(const A& actual, const B& expected, std::string_view what) {
    if (!(actual == expected)) {
        std::fprintf(stderr, "FAIL: %.*s\n", static_cast<int>(what.size()), what.data());
        ++failures;
    }
}

/// Runs `fn` and reports the reason it refused, or `nullopt` if it did not throw at all.
template <class Fn>
std::optional<FrameReason> reason_of(Fn&& fn) {
    try {
        fn();
    } catch (const FrameError& e) {
        return e.reason();
    } catch (const std::exception&) {
        return static_cast<FrameReason>(-1);  // threw, but not as a FrameError: its contract broke
    }
    return std::nullopt;
}

std::string_view name_of(const std::optional<FrameReason>& reason) {
    return reason ? std::string_view(reason_name(*reason)) : std::string_view("no error");
}

/// Asserts the refusal happened *and* that it happened for the stated reason. "It threw" alone would
/// pass a build that rejects everything, including the frames it is supposed to accept.
template <class Fn>
void check_reason(Fn&& fn, FrameReason expected, std::string_view what) {
    const std::optional<FrameReason> got = reason_of(std::forward<Fn>(fn));
    if (!got || *got != expected) {
        std::fprintf(stderr, "FAIL: %.*s — expected %s, got %.*s\n", static_cast<int>(what.size()),
                     what.data(), reason_name(expected), static_cast<int>(name_of(got).size()),
                     name_of(got).data());
        ++failures;
    }
}

Bytes text_bytes(std::string_view text) {
    Bytes out;
    out.reserve(text.size());
    for (const char c : text) out.push_back(static_cast<Byte>(static_cast<unsigned char>(c)));
    return out;
}

std::string to_text(ByteSpan bytes) {
    std::string out;
    out.reserve(bytes.size());
    for (const Byte b : bytes) out.push_back(static_cast<char>(std::to_integer<unsigned char>(b)));
    return out;
}

/// Compares a frame payload against the text a human wrote, which is what makes the assertions here
/// readable: `check_text(frame, "hello")` beats `check(frame == Bytes{...})`.
void check_text(ByteSpan actual, std::string_view expected, std::string_view what) {
    const std::string got = to_text(actual);
    if (got != expected) {
        std::fprintf(stderr, "FAIL: %.*s — expected \"%.*s\", got \"%s\"\n",
                     static_cast<int>(what.size()), what.data(), static_cast<int>(expected.size()),
                     expected.data(), got.c_str());
        ++failures;
    }
}

/// A four-byte prefix as a byte vector, so tests can put it in a stream or a payload without caring that
/// `length_prefix` returns a `std::array`.
Bytes prefix_bytes(std::uint32_t length) {
    const auto prefix = ladder::length_prefix(length);
    return Bytes(prefix.begin(), prefix.end());
}

std::string hexdump(ByteSpan bytes) {
    std::string out;
    char buf[8];
    for (std::size_t i = 0; i < bytes.size(); ++i) {
        std::snprintf(buf, sizeof buf, "%02x ", std::to_integer<unsigned>(bytes[i]));
        out += buf;
    }
    if (!out.empty()) out.pop_back();
    return out;
}

// --- the wire format ------------------------------------------------------------------------

void test_prefix_is_big_endian() {
    // The one assertion that catches a protocol written on a little-endian machine by accident.
    check_eq(hexdump(ladder::length_prefix(5)), std::string("00 00 00 05"),
             "length 5 is 00 00 00 05 on the wire");
    check_eq(hexdump(ladder::length_prefix(0)), std::string("00 00 00 00"), "a zero length is four zero bytes");
    check_eq(hexdump(ladder::length_prefix(0x01020304u)), std::string("01 02 03 04"),
             "the most significant byte leaves first");
    check_eq(hexdump(ladder::length_prefix(0xffffffffu)), std::string("ff ff ff ff"),
             "every byte is data: no sign, no sentinel");
    check(hexdump(ladder::length_prefix(5)) != std::string("05 00 00 00"),
          "not the little-endian spelling");

    for (const std::uint32_t n : {0u, 1u, 255u, 256u, 65535u, 65536u, 0x7fffffffu, 0xffffffffu}) {
        check_eq(ladder::declared_length(ladder::length_prefix(n)), n,
                 "prefix and length agree for every value");
    }

    const Bytes frame = ladder::encode_frame(text_bytes("hi"));
    check_eq(frame.size(), std::size_t{6}, "2 bytes of payload and 4 of prefix");
    check_eq(hexdump(ByteSpan(frame).first(4)), std::string("00 00 00 02"), "the prefix counts the payload");
    check_text(ByteSpan(frame).subspan(4), "hi", "the payload is copied verbatim, no escaping");
}

void test_send_then_receive_one_frame() {
    MemoryPipe pipe;
    ladder::send_frame(pipe.writer(), text_bytes("hello"));
    pipe.close_writer();

    const std::optional<Bytes> frame = ladder::recv_frame(pipe.reader());
    check(frame.has_value(), "a whole frame is a frame, not an EOF");
    if (frame) check_text(*frame, "hello", "the payload survives the round trip");

    check(!ladder::recv_frame(pipe.reader()).has_value(),
          "closing *between* frames is a clean end of stream, not an error");
}

void test_one_byte_at_a_time() {
    // The pathological TCP peer: every read returns a single byte, every write accepts one.
    MemoryPipe pipe({/*per_write=*/1, /*per_read=*/1});
    const std::vector<std::string_view> messages{"", "a", "the quick brown fox"};
    for (const std::string_view m : messages) ladder::send_frame(pipe.writer(), text_bytes(m));
    pipe.close_writer();

    for (const std::string_view m : messages) {
        const std::optional<Bytes> frame = ladder::recv_frame(pipe.reader());
        check(frame.has_value(), "a frame split into single bytes is still a frame");
        if (frame) check_text(*frame, m, "and its payload is unchanged");
    }
    check(!ladder::recv_frame(pipe.reader()).has_value(), "then the clean EOF");
    check(pipe.read_calls() > 2 * messages.size(),
          "the reads really were tiny: one byte per call, retried by a loop");
}

void test_chunk_split_invariance() {
    Bytes stream = ladder::encode_frame(text_bytes("alpha"));
    const Bytes second = ladder::encode_frame(text_bytes("beta!"));
    stream.insert(stream.end(), second.begin(), second.end());

    // Every possible place a `read()` could have stopped, including inside the length prefix.
    for (std::size_t split = 0; split <= stream.size(); ++split) {
        FrameDecoder decoder;
        std::vector<Bytes> frames;
        decoder.feed(ByteSpan(stream).first(split), frames);
        decoder.feed(ByteSpan(stream).subspan(split), frames);
        decoder.finish();
        check_eq(frames.size(), std::size_t{2}, "both frames arrive whatever the split");
        if (frames.size() == 2) {
            check_text(frames[0], "alpha", "the first payload is intact");
            check_text(frames[1], "beta!", "the second payload is intact");
        }
    }

    // And the degenerate split: one byte per feed, 4 + 5 + 4 + 5 times.
    FrameDecoder decoder;
    std::vector<Bytes> frames;
    for (const Byte b : stream) decoder.feed(std::span<const Byte>(&b, 1), frames);
    decoder.finish();
    check_eq(frames.size(), std::size_t{2}, "a byte per feed decodes the same stream");
    check_eq(decoder.frames_received(), std::uint64_t{2}, "and counts them");
}

// --- the failures the format exists to make impossible --------------------------------------

void test_every_truncation_is_rejected() {
    // The peer closed in the middle of a length prefix: 1, 2 or 3 bytes of a 4-byte header.
    for (std::size_t k = 1; k < 4; ++k) {
        const auto prefix = ladder::length_prefix(9);
        ScriptedStream stream;
        stream.deliver(Bytes(prefix.begin(), prefix.begin() + static_cast<std::ptrdiff_t>(k)));
        check_reason([&] { ladder::recv_frame(stream); }, FrameReason::stream_truncated,
                     "a prefix cut short is a truncated message");
    }

    // The peer closed in the middle of a payload it had already declared.
    {
        ScriptedStream stream;
        stream.deliver(prefix_bytes(5)).deliver(text_bytes("ab"));
        check_reason([&] { ladder::recv_frame(stream); }, FrameReason::stream_truncated,
                     "half a payload is not a shorter payload");
    }

    // Zero bytes before the close is the one benign case, and the only one.
    {
        ScriptedStream stream;
        check(!ladder::recv_frame(stream).has_value(), "nothing at all is a clean EOF");
    }

    // The incremental reader reaches the same verdict through `finish()`.
    {
        FrameDecoder decoder;
        std::vector<Bytes> frames;
        decoder.feed(ladder::length_prefix(4), frames);
        decoder.feed(text_bytes("ab"), frames);
        check_eq(decoder.buffered(), std::size_t{6}, "the decoder is holding a half-read frame");
        check(frames.empty(), "and has handed out nothing");
        check_reason([&] { decoder.finish(); }, FrameReason::stream_truncated,
                     "finish() reports the half-frame the caller never got");
        check(!decoder.poisoned(), "a truncation is the peer's choice, not a framing violation");
    }
}

void test_oversized_prefix_is_refused_before_any_allocation() {
    FrameLimits limits;
    limits.max_payload = 1024;

    ScriptedStream stream;
    stream.deliver(prefix_bytes(0xffffffffu));  // 4 GiB, claimed in four bytes

    std::optional<std::uint32_t> declared;
    check_reason(
        [&] {
            try {
                ladder::recv_frame(stream, limits);
            } catch (const FrameError& e) {
                declared = e.declared();
                throw;
            }
        },
        FrameReason::oversized_frame, "a 4 GiB claim against a 1 KiB limit is refused");
    check_eq(declared.value_or(0), 0xffffffffu, "the error carries the number the peer claimed");
    check_eq(stream.max_requested_read(), std::size_t{4},
             "the receiver never asked for a single payload byte");
    check_eq(stream.read_calls(), std::size_t{1}, "one read, then arithmetic, then the exception");

    // The same four bytes through the decoder, with the limit as the only difference.
    FrameDecoder decoder(limits);
    std::vector<Bytes> frames;
    check_reason([&] { decoder.feed(prefix_bytes(0x80000000u), frames); },
                 FrameReason::oversized_frame, "2 GiB is refused just as fast");
    check_eq(decoder.buffered(), std::size_t{4}, "nothing was allocated from the claimed length");
    check(decoder.poisoned(), "an unbelievable length poisons the connection");
}

void test_buffer_overflow_bounds_a_frame_in_flight() {
    // A frame small enough to pass the payload limit can still arrive forever, so the bytes *held* for a
    // frame in progress need their own ceiling.
    FrameLimits limits;
    limits.max_payload = 4096;
    limits.max_buffered = 8;

    FrameDecoder decoder(limits);
    std::vector<Bytes> frames;
    decoder.feed(prefix_bytes(100), frames);
    check_reason([&] { decoder.feed(text_bytes("0123456789ab"), frames); },
                 FrameReason::buffer_overflow, "12 bytes held against a budget of 8 is refused");
    check(decoder.poisoned(), "and poisons the connection like every framing error");
}

void test_zero_length_frame_is_a_frame() {
    const Bytes frame = ladder::encode_frame(ByteSpan{});
    check_eq(frame.size(), std::size_t{4}, "a zero-length frame is exactly its prefix");
    check_eq(hexdump(frame), std::string("00 00 00 00"), "four zero bytes, nothing more");

    MemoryPipe pipe;
    ladder::send_frame(pipe.writer(), ByteSpan{});
    ladder::send_frame(pipe.writer(), text_bytes("x"));
    pipe.close_writer();

    const std::optional<Bytes> empty = ladder::recv_frame(pipe.reader());
    check(empty.has_value(), "an empty frame is not the same thing as an EOF");
    if (empty) check_eq(empty->size(), std::size_t{0}, "and it carries no bytes");
    const std::optional<Bytes> next = ladder::recv_frame(pipe.reader());
    check(next.has_value(), "the next frame is still there");
    if (next) check_text(*next, "x", "a zero-length frame does not swallow its follower");

    // Two empty frames and a real one, in one blob: three frames, not one. (Eight zero bytes: a
    // `std::string_view` literal would stop at the first NUL, which is the bug this line avoids.)
    FrameDecoder decoder;
    std::vector<Bytes> frames;
    decoder.feed(Bytes(8, Byte{0}), frames);
    decoder.feed(ladder::encode_frame(text_bytes("ok")), frames);
    check_eq(frames.size(), std::size_t{3}, "empty frames count");
    check_eq(decoder.frames_received(), std::uint64_t{3}, "and are counted");
}

void test_a_poisoned_decoder_stays_poisoned() {
    FrameLimits limits;
    limits.max_payload = 16;
    FrameDecoder decoder(limits);
    std::vector<Bytes> frames;

    check_reason([&] { decoder.feed(prefix_bytes(17), frames); }, FrameReason::oversized_frame,
                 "17 bytes against a limit of 16");
    check(decoder.poisoned(), "the decoder remembers");
    check_reason([&] { decoder.feed(prefix_bytes(1), frames); },
                 FrameReason::connection_poisoned, "reuse after a framing error is refused");
    check_reason([&] { decoder.finish(); }, FrameReason::connection_poisoned,
                 "finishing is refused too: there is nothing to resynchronise to");
    check(frames.empty(), "nothing was ever handed to the caller");
}

// --- the transport seam: partial I/O, EINTR, EAGAIN, and the peers that just stop -------------

void test_partial_writes_and_eintr_are_not_failures() {
    ScriptedStream stream;
    stream.write_interrupted().accept_at_most(1).write_interrupted().accept_at_most(3);
    ladder::send_all(stream, text_bytes("0123456789"));

    check_eq(to_text(stream.sent()), std::string("0123456789"),
             "every byte arrives, in order, despite EINTR and 1- and 3-byte accepts");
    check_eq(stream.write_calls(), std::size_t{5}, "two EINTRs, two short writes, then the remainder");
}

void test_a_stream_that_moves_nothing_is_a_failure() {
    // A stream that reports success while moving zero bytes would make every loop spin at 100% CPU, so
    // the loops refuse it instead of retrying it forever.
    ScriptedStream lying_reader;
    lying_reader.read_zero_progress();
    check_reason([&] { ladder::recv_frame(lying_reader); }, FrameReason::failed_write,
                 "read() == ok with 0 bytes is refused, not retried");

    ScriptedStream lying_writer;
    lying_writer.write_zero_progress();
    check_reason([&] { ladder::send_all(lying_writer, text_bytes("x")); }, FrameReason::failed_write,
                 "the same lie on the write side");
}

void test_send_side_refusals() {
    const Bytes too_big(1024 * 1024 + 1, Byte{'x'});
    ScriptedStream peer;
    check_reason([&] { ladder::send_frame(peer, too_big); }, FrameReason::oversized_frame,
                 "the writer refuses what the reader would reject");
    check(peer.sent().empty(), "and not a byte of it reached the wire");

    ScriptedStream gone;
    gone.write_closed();
    check_reason([&] { ladder::send_frame(gone, text_bytes("hi")); }, FrameReason::failed_write,
                 "a peer that closed its read end is a failed write, not a crash");

    ScriptedStream stalled;
    stalled.write_would_block();  // and `wait_writable()` defaults to "never ready"
    check_reason([&] { ladder::send_frame(stalled, text_bytes("hi")); }, FrameReason::timeout,
                 "a peer that stops reading times out");
}

void test_read_stalls_and_interrupts() {
    // EINTR is not truncation: retry, and the frame is intact.
    ScriptedStream interrupted;
    interrupted.read_interrupted().deliver(prefix_bytes(2)).deliver(text_bytes("hi"));
    const std::optional<Bytes> ok = ladder::recv_frame(interrupted);
    check(ok.has_value(), "an interrupted read is retried, not reported");
    if (ok) check_text(*ok, "hi", "and the payload is whole");

    // EAGAIN is not an error either: wait for readiness, then retry.
    ScriptedStream patient;
    patient.read_would_block().read_wait(true).deliver(prefix_bytes(3)).deliver(text_bytes("abc"));
    const std::optional<Bytes> waited = ladder::recv_frame(patient);
    check(waited.has_value(), "would_block plus a readiness wait is still a good frame");
    check_eq(patient.read_waits(), std::size_t{1}, "exactly one wait was needed");

    // The peer that never becomes ready: a timeout with a reason, not a hang.
    ScriptedStream silent;
    silent.read_would_block();  // and `wait_readable()` defaults to "never ready"
    check_reason([&] { ladder::recv_frame(silent); }, FrameReason::timeout,
                 "a peer that goes quiet times out");
}

void test_pump_once_drives_a_poll_loop() {
    // Three bytes per read, into a four-byte scratch buffer: every frame arrives in pieces, which is
    // exactly what a `poll()` loop feeding a decoder has to cope with.
    MemoryPipe pipe({/*per_write=*/64, /*per_read=*/3});
    ladder::send_frame(pipe.writer(), text_bytes("one"));
    ladder::send_frame(pipe.writer(), text_bytes("two"));
    pipe.close_writer();

    FrameDecoder decoder;
    std::vector<Bytes> frames;
    std::array<Byte, 4> scratch{};
    std::size_t pumped = 0;
    for (;;) {
        const std::optional<std::size_t> n =
            ladder::pump_once(pipe.reader(), decoder, scratch, frames);
        if (!n || *n == 0) break;  // closed, or nothing ready right now
        pumped += *n;
    }
    decoder.finish();  // ends at a frame boundary, so this must not throw
    check_eq(pumped, std::size_t{14}, "14 bytes trickled through the scratch buffer");
    check_eq(frames.size(), std::size_t{2}, "and the decoder emitted both frames");
    if (frames.size() == 2) {
        check_text(frames[0], "one", "first frame");
        check_text(frames[1], "two", "second frame");
    }
}

void test_recv_frame_never_reads_ahead() {
    MemoryPipe pipe;
    ladder::send_frame(pipe.writer(), text_bytes("first"));
    ladder::send_frame(pipe.writer(), text_bytes("second"));
    const std::size_t queued = pipe.buffered();

    const std::optional<Bytes> first = ladder::recv_frame(pipe.reader());
    check(first.has_value(), "the first frame arrives");
    if (first) check_text(*first, "first", "with its payload");
    check_eq(pipe.buffered(), queued - 9, "exactly one frame (4+5 bytes) left the pipe");

    const std::optional<Bytes> second = ladder::recv_frame(pipe.reader());
    check(second.has_value(), "the second frame was never consumed early");
    if (second) check_text(*second, "second", "and is delivered intact");
}

void test_many_frames_through_a_narrow_pipe() {
    MemoryPipe pipe({/*per_write=*/7, /*per_read=*/5});
    std::vector<std::string> sent;
    for (int i = 0; i < 100; ++i) {
        sent.push_back("message #" + std::to_string(i));
        ladder::send_frame(pipe.writer(), text_bytes(sent.back()));
    }
    pipe.close_writer();

    FrameDecoder decoder;
    std::vector<Bytes> frames;
    std::array<Byte, 16> scratch{};
    for (;;) {
        const std::optional<std::size_t> n =
            ladder::pump_once(pipe.reader(), decoder, scratch, frames);
        if (!n || *n == 0) break;
    }
    decoder.finish();
    check_eq(frames.size(), sent.size(), "100 frames in, 100 frames out");

    bool same = frames.size() == sent.size();
    for (std::size_t i = 0; same && i < frames.size(); ++i) same = to_text(frames[i]) == sent[i];
    check(same, "each payload is the one that was sent, in order");
}

int run_tests() {
    test_prefix_is_big_endian();
    test_send_then_receive_one_frame();
    test_one_byte_at_a_time();
    test_chunk_split_invariance();
    test_every_truncation_is_rejected();
    test_oversized_prefix_is_refused_before_any_allocation();
    test_buffer_overflow_bounds_a_frame_in_flight();
    test_zero_length_frame_is_a_frame();
    test_a_poisoned_decoder_stays_poisoned();
    test_partial_writes_and_eintr_are_not_failures();
    test_a_stream_that_moves_nothing_is_a_failure();
    test_send_side_refusals();
    test_read_stalls_and_interrupts();
    test_pump_once_drives_a_poll_loop();
    test_recv_frame_never_reads_ahead();
    test_many_frames_through_a_narrow_pipe();
    return failures == 0 ? 0 : 1;
}

void demo() {
    std::printf("length_prefixed_tcp_framing: a byte stream is not a message stream\n\n");

    const Bytes hello = ladder::encode_frame(text_bytes("hello"));
    const Bytes nothing = ladder::encode_frame(ByteSpan{});
    std::printf("two frames on the wire:\n");
    std::printf("  %-9s -> %s\n", "\"hello\"", hexdump(hello).c_str());
    std::printf("  %-9s -> %s   (a frame, not the absence of one)\n", "\"\"",
                hexdump(nothing).c_str());

    // The whole point of the layer: one byte per syscall still arrives as one message.
    MemoryPipe pipe({/*per_write=*/1, /*per_read=*/1});
    ladder::send_frame(pipe.writer(), text_bytes("sent one byte at a time"));
    pipe.close_writer();
    const std::optional<Bytes> back = ladder::recv_frame(pipe.reader());
    const std::string payload = back ? to_text(*back) : std::string("<nothing>");
    std::printf("\n1 byte per write, 1 byte per read: %zu write calls, %zu read calls, payload \"%s\"\n",
                pipe.write_calls(), pipe.read_calls(), payload.c_str());

    const auto show = [](std::string_view what, const std::optional<FrameReason>& reason) {
        std::printf("  %-38.*s -> %s\n", static_cast<int>(what.size()), what.data(),
                    reason ? reason_name(*reason) : "accepted (!)");
    };

    std::printf("\nwhat a hostile or dying peer looks like:\n");
    const FrameLimits limits;  // 1 MiB
    ScriptedStream liar;
    liar.deliver(prefix_bytes(0x7fffffffu));
    show("4 GiB declared in a 4-byte prefix", reason_of([&] { ladder::recv_frame(liar, limits); }));
    std::printf("    the receiver asked for at most %zu bytes, and allocated none\n",
                liar.max_requested_read());

    ScriptedStream cut;
    cut.deliver(prefix_bytes(9)).deliver(text_bytes("abc"));
    show("closed 3 bytes into a 9-byte frame", reason_of([&] { ladder::recv_frame(cut); }));

    ScriptedStream quiet;
    quiet.read_would_block();
    show("went quiet in the middle of a frame", reason_of([&] { ladder::recv_frame(quiet); }));

    FrameDecoder decoder(limits);
    std::vector<Bytes> frames;
    const auto feed = [&](const Bytes& bytes) {
        try {
            decoder.feed(bytes, frames);
        } catch (const FrameError& e) {
            return std::optional<FrameReason>(e.reason());
        }
        return std::optional<FrameReason>();
    };
    const std::optional<FrameReason> first = feed(prefix_bytes(0xffffffffu));
    const std::optional<FrameReason> second = feed(prefix_bytes(1));
    show("first unbelievable frame", first);
    show("every feed after that", second);

    // Throughput through the incremental reader, fed in 4 KiB reads the way an event loop would. The
    // interesting property is not the number but that each payload byte is copied exactly once.
    constexpr int kFrames = 200'000;
    const Bytes sample = ladder::encode_frame(text_bytes("{\"id\":12345,\"temp\":21.5}"));
    Bytes stream;
    stream.reserve(sample.size() * static_cast<std::size_t>(kFrames));
    for (int i = 0; i < kFrames; ++i) stream.insert(stream.end(), sample.begin(), sample.end());

    constexpr std::size_t kChunk = 4096;
    FrameDecoder counter;
    std::vector<Bytes> out;
    out.reserve(static_cast<std::size_t>(kFrames));
    const auto start = std::chrono::steady_clock::now();
    for (std::size_t off = 0; off < stream.size(); off += kChunk) {
        // `subspan`'s count is a precondition, not a clamp: the last chunk has to be sized by hand.
        const std::size_t n = std::min(kChunk, stream.size() - off);
        counter.feed(ByteSpan(stream).subspan(off, n), out);
    }
    counter.finish();
    const auto ns = std::chrono::duration_cast<std::chrono::nanoseconds>(
                        std::chrono::steady_clock::now() - start)
                        .count();
    const double per_frame = static_cast<double>(ns) / kFrames;
    const double mb_per_s = static_cast<double>(stream.size()) / (static_cast<double>(ns) / 1e9) / 1e6;
    std::printf("\n%u frames (%zu bytes) in %lld ms: %.0f ns/frame, %.1f MB/s, %llu frames counted\n",
                kFrames, stream.size(), static_cast<long long>(ns / 1'000'000), per_frame, mb_per_s,
                static_cast<unsigned long long>(counter.frames_received()));
    std::printf("each payload byte was copied once, into the frame that was moved out\n");
}

}  // namespace

int main(int argc, char** argv) {
    if (argc > 1 && std::string_view(argv[1]) == "--selftest") {
        const int rc = run_tests();
        if (rc == 0) std::printf("all length_prefixed_tcp_framing tests passed\n");
        return rc;
    }
    if (argc > 1 && std::string_view(argv[1]) == "--help") {
        std::printf("usage: %s [--selftest|--help]\n", argv[0]);
        return 0;
    }
    demo();
    return 0;
}






