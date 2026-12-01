/// @file
/// A TLV codec: a length-prefixed field stream that is validated once, at the boundary.
///
/// `examples/bin_parser.cpp` hand-rolls a fixed layout and `examples/packet_receiver.cpp` merges
/// checksummed parts by index. Both do the arithmetic inline, at every call site, against attacker-
/// controlled bytes. This item turns that into two types with a stated wire format, and every design
/// choice below is a rule the seeds get to skip because they trust their input.
///
/// Wire format (little-endian everywhere, stated not inherited):
/// ```
/// frame := magic:4="TLV1"  version:u8=1  body_len:u32  body
/// body  := field*
/// field := tag:u8  len:u16  payload:len bytes
/// ```
///
/// * **`memcpy`, never `reinterpret_cast<const u32*>`.** Reading a `u32` out of a byte buffer by
///   pointer is undefined on two counts: alignment, and type punning. `std::memcpy` of 4 bytes into a
///   local compiles to the same single load on every optimiser that matters, so the UB buys nothing.
///   That is W06's "`reinterpret_cast` is not a type-punning tool" in code.
/// * **The Reader validates the whole frame in its constructor.** Every offset, length and bound is
///   checked once, against `Limits`, before anyone can call an accessor; afterwards `find()` cannot
///   fail and `expect_*` can only report a *missing* or *wrong-width* tag. Parsing turns "bytes of
///   unknown provenance" into a value with invariants — the caller never re-checks.
/// * **The length prefix is checked before it is used.** `len` is attacker-controlled, so the first
///   thing that happens is `len <= remaining`, and only then is anything copied. The reverse order is
///   the classic remote-OOM: a 0xFFFFFFFF length field that allocates 4 GB before the first payload
///   byte has even arrived.
/// * **Unknown tags are kept, not rejected.** That is the whole point of TLV: a new field is a
///   non-breaking change, so the reader skips what it does not know and still iterates it. Rejecting
///   unknown tags is how protocol upgrades become coordinated releases.
/// * **Duplicate tags: last wins**, and the rule is stated. Sequential re-reads overwrite; a reader
///   that took the first match would silently ignore a retransmitted value.
/// * **Zero-copy views, with the owner named.** `find()` returns a `std::span<const std::byte>` into the
///   frame you passed in — no allocation, no copy, and the view dangles the moment that buffer dies.
///   `expect_string()` copies, for when the frame is a temporary. That is S05's ownership rule applied
///   to bytes instead of characters, which is why both accessors exist.
/// * **The writer buffers the body and emits the header last.** Patching a placeholder `body_len` after
///   the fact is the bug where one early return leaves a frame that claims more than it contains. Here
///   the length is computed from the buffer that exists, so it cannot disagree with it.
/// * **Field values are not self-describing; tags are the schema.** A `u32` and a 4-byte string have the
///   same wire shape, so `expect_u32` is what asserts the meaning. Inference from length ("4 bytes, must
///   be an int") is how protocols break the first time a value gets wider.

#include <array>
#include <chrono>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <optional>
#include <span>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace ladder {

using Byte = std::byte;

inline Byte* as_bytes(char* data) noexcept { return reinterpret_cast<Byte*>(data); }
inline const Byte* as_bytes(const char* data) noexcept {
    return reinterpret_cast<const Byte*>(data);
}

enum class TlvReason {
    bad_magic,           // not "TLV1"
    unsupported_version, // known magic, version we do not speak
    truncated,           // the buffer ends in the middle of the header or a field
    body_too_large,      // body_len exceeds Limits::max_body
    length_overruns,     // a field's len claims more bytes than the body has left
    field_too_large,     // len exceeds Limits::max_field (writer and reader both check)
    too_many_fields,     // more than Limits::max_fields
    missing_tag,         // the caller required a tag the frame does not contain
    wrong_width,         // the tag is there, but its payload is the wrong size for the accessor
};

/// One exception type for the whole codec, with a machine-readable reason and the byte offset where
/// the frame stopped making sense. `what()` is for logs; `reason()` is for tests and retry policy.
class TlvError : public std::runtime_error {
public:
    TlvError(TlvReason reason, std::size_t offset, std::string what)
        : std::runtime_error(std::move(what)), reason_(reason), offset_(offset) {}

    [[nodiscard]] TlvReason reason() const noexcept { return reason_; }
    [[nodiscard]] std::size_t offset() const noexcept { return offset_; }

private:
    TlvReason reason_;
    std::size_t offset_;
};

/// What a parser is willing to spend. Defaults are deliberately small; a caller who trusts the peer
/// can raise them, and a caller who does not never has to wonder what the limit is.
struct TlvLimits {
    std::size_t max_body = 1u << 20;   // 1 MiB
    std::size_t max_fields = 4096;
    std::size_t max_field = 65535;     // the u16 length caps it anyway
};

namespace tlv_detail {

inline constexpr std::size_t kHeaderSize = 4 + 1 + 4;  // magic, version, body_len
inline constexpr std::size_t kFieldHeaderSize = 1 + 2;  // tag, len
inline constexpr std::string_view kMagic = "TLV1";
inline constexpr std::uint8_t kVersion = 1;

/// Little-endian, width-agnostic, and independent of the host's byte order.
/// On a little-endian host `std::memcpy(&out, bytes.data(), sizeof(T))` is exactly equivalent and
/// equally legal — what is *not* legal is casting the byte pointer to `T*` (alignment) and
/// dereferencing it (type punning). W06's rule, applied to the wire.
inline std::uint64_t load_le(std::span<const Byte> bytes) noexcept {
    std::uint64_t value = 0;
    for (std::size_t i = 0; i < bytes.size(); ++i) {
        value |= static_cast<std::uint64_t>(std::to_integer<unsigned>(bytes[i])) << (8 * i);
    }
    return value;
}

inline void append_le(std::vector<Byte>& out, std::uint64_t value, std::size_t width) {
    for (std::size_t i = 0; i < width; ++i) {
        out.push_back(static_cast<Byte>((value >> (8 * i)) & 0xffu));
    }
}

}  // namespace tlv_detail

using Bytes = std::vector<Byte>;
using ByteSpan = std::span<const Byte>;

class TlvWriter {
public:
    explicit TlvWriter(TlvLimits limits = {}) : limits_(limits) {}

    TlvWriter& put_u8(std::uint8_t tag, std::uint8_t value) { return put_le(tag, value, 1); }
    TlvWriter& put_u16(std::uint8_t tag, std::uint16_t value) { return put_le(tag, value, 2); }
    TlvWriter& put_u32(std::uint8_t tag, std::uint32_t value) { return put_le(tag, value, 4); }
    TlvWriter& put_u64(std::uint8_t tag, std::uint64_t value) { return put_le(tag, value, 8); }

    TlvWriter& put_bytes(std::uint8_t tag, ByteSpan payload) {
        begin_field(tag, payload.size());
        body_.insert(body_.end(), payload.begin(), payload.end());
        return *this;
    }

    /// Convenience for text fields: the length is the byte count, not the character count, which for
    /// UTF-8 are the same thing and for a `wchar_t` buffer are not.
    TlvWriter& put_string(std::uint8_t tag, std::string_view text) {
        return put_bytes(tag, ByteSpan{as_bytes(text.data()), text.size()});
    }

    [[nodiscard]] std::size_t field_count() const noexcept { return fields_; }
    [[nodiscard]] std::size_t body_size() const noexcept { return body_.size(); }

    /// Emits header + body. The header is written *after* the body exists, so the declared length is
    /// computed from what is there rather than patched into a placeholder.
    [[nodiscard]] Bytes finish() const {
        Bytes frame;
        frame.reserve(tlv_detail::kHeaderSize + body_.size());
        const ByteSpan magic = ByteSpan{as_bytes(tlv_detail::kMagic.data()), tlv_detail::kMagic.size()};
        frame.insert(frame.end(), magic.begin(), magic.end());
        frame.push_back(static_cast<Byte>(tlv_detail::kVersion));
        tlv_detail::append_le(frame, body_.size(), 4);
        frame.insert(frame.end(), body_.begin(), body_.end());
        return frame;
    }

private:
    TlvWriter& put_le(std::uint8_t tag, std::uint64_t value, std::size_t width) {
        begin_field(tag, width);
        tlv_detail::append_le(body_, value, width);
        return *this;
    }

    /// Every refusal happens here, before a byte is written: a writer that can only produce valid
    /// frames removes half the reader's job.
    void begin_field(std::uint8_t tag, std::size_t length) {
        if (length > limits_.max_field) {
            throw TlvError(TlvReason::field_too_large, body_.size(),
                           "field of " + std::to_string(length) + " bytes exceeds the limit of " +
                               std::to_string(limits_.max_field));
        }
        if (body_.size() + tlv_detail::kFieldHeaderSize + length > limits_.max_body) {
            throw TlvError(TlvReason::body_too_large, body_.size(),
                           "body would exceed the limit of " + std::to_string(limits_.max_body) +
                               " bytes");
        }
        if (fields_ + 1 > limits_.max_fields) {
            throw TlvError(TlvReason::too_many_fields, body_.size(),
                           "more than " + std::to_string(limits_.max_fields) + " fields");
        }
        body_.push_back(static_cast<Byte>(tag));
        tlv_detail::append_le(body_, length, 2);
        ++fields_;
    }

    TlvLimits limits_;
    Bytes body_;
    std::size_t fields_ = 0;
};

class TlvReader {
public:
    /// One validated field, as a view into the frame the caller owns. Nothing is copied.
    struct Field {
        std::uint8_t tag;
        ByteSpan value;
        std::size_t offset;  // where the field started in the frame, for diagnostics
    };

    /// Parses and validates the whole frame here, and only here. After this constructor returns, no
    /// accessor can discover a structural problem: what is left is `missing_tag` and `wrong_width`,
    /// which are a contract question between caller and schema, not a property of the peer's bytes.
    explicit TlvReader(ByteSpan frame, TlvLimits limits = {}) : frame_(frame), limits_(limits) {
        if (frame_.size() < tlv_detail::kHeaderSize) {
            throw TlvError(TlvReason::truncated, frame_.size(),
                           "frame of " + std::to_string(frame_.size()) +
                               " bytes cannot hold a 9-byte header");
        }
        if (std::memcmp(frame_.data(), tlv_detail::kMagic.data(), tlv_detail::kMagic.size()) != 0) {
            throw TlvError(TlvReason::bad_magic, 0, "bad magic (expected TLV1)");
        }
        version_ = std::to_integer<std::uint8_t>(frame_[4]);
        if (version_ != tlv_detail::kVersion) {
            throw TlvError(TlvReason::unsupported_version, 4,
                           "unsupported version " + std::to_string(version_));
        }
        body_len_ = static_cast<std::size_t>(tlv_detail::load_le(frame_.subspan(5, 4)));
        if (body_len_ > limits_.max_body) {
            throw TlvError(TlvReason::body_too_large, 5,
                           "declared body of " + std::to_string(body_len_) +
                               " bytes exceeds the limit of " + std::to_string(limits_.max_body));
        }
        body_ = frame_.subspan(tlv_detail::kHeaderSize);
        if (body_.size() < body_len_) {
            throw TlvError(TlvReason::truncated, frame_.size(),
                           "declared body of " + std::to_string(body_len_) + " bytes, " +
                               std::to_string(body_.size()) + " present");
        }
        // Trailing bytes past the declared body are ignored on purpose: a stream can carry the next
        // frame, and refusing them would break every caller that does not slice first.
        body_ = body_.first(body_len_);
        parse_fields();
    }

    [[nodiscard]] std::uint8_t version() const noexcept { return version_; }
    [[nodiscard]] std::size_t body_size() const noexcept { return body_len_; }
    [[nodiscard]] const std::vector<Field>& fields() const noexcept { return fields_; }
    [[nodiscard]] std::size_t field_count() const noexcept { return fields_.size(); }

    /// Zero-copy. The returned span points into the frame passed to the constructor; the last duplicate
    /// wins. Returns `nullopt` when the tag is absent — an absent optional field is not an error.
    [[nodiscard]] std::optional<ByteSpan> find(std::uint8_t tag) const noexcept {
        // Reverse: last wins, and a zero-length payload is still "present", which `empty()` could not
        // tell apart from "absent". Scanning backwards costs nothing and removes that whole ambiguity.
        for (auto it = fields_.rbegin(); it != fields_.rend(); ++it) {
            if (it->tag == tag) return it->value;
        }
        return std::nullopt;
    }

    /// Copies. Use this when the frame is a temporary that will not outlive the value.
    [[nodiscard]] std::string expect_string(std::uint8_t tag) const {
        const ByteSpan value = require(tag, std::nullopt);
        return std::string(reinterpret_cast<const char*>(value.data()), value.size());
    }

    [[nodiscard]] std::uint64_t expect_u8(std::uint8_t tag) const {
        return require_le(tag, 1);
    }
    [[nodiscard]] std::uint64_t expect_u16(std::uint8_t tag) const {
        return require_le(tag, 2);
    }
    [[nodiscard]] std::uint64_t expect_u32(std::uint8_t tag) const {
        return require_le(tag, 4);
    }
    [[nodiscard]] std::uint64_t expect_u64(std::uint8_t tag) const {
        return require_le(tag, 8);
    }

    /// Human-readable dump: the demo's output, and the first thing to print when a peer disagrees.
    [[nodiscard]] std::string describe() const {
        std::string out = "TLV1 v" + std::to_string(version_) + " body=" + std::to_string(body_len_) +
                          "B fields=" + std::to_string(fields_.size());
        for (const Field& f : fields_) {
            out += "\n  tag " + std::to_string(f.tag) + " len " + std::to_string(f.value.size()) +
                   " @" + std::to_string(f.offset);
        }
        return out;
    }

private:
    [[nodiscard]] std::uint64_t require_le(std::uint8_t tag, std::size_t width) const {
        return tlv_detail::load_le(require(tag, width));
    }

    void parse_fields() {
        std::size_t pos = 0;
        while (pos < body_.size()) {
            const std::size_t offset = tlv_detail::kHeaderSize + pos;
            if (body_.size() - pos < tlv_detail::kFieldHeaderSize) {
                throw TlvError(TlvReason::truncated, offset, "body ends inside a field header");
            }
            const std::uint8_t tag = std::to_integer<std::uint8_t>(body_[pos]);
            const std::size_t len =
                static_cast<std::size_t>(tlv_detail::load_le(body_.subspan(pos + 1, 2)));
            pos += tlv_detail::kFieldHeaderSize;

            // Length first, use second. The `len` here is attacker-controlled: the check is what keeps
            // a 0xFFFF length from walking off the end of the buffer (or, with an allocating parser,
            // from turning a 12-byte frame into a 64 KiB reservation).
            if (len > limits_.max_field) {
                throw TlvError(TlvReason::field_too_large, offset,
                               "field of " + std::to_string(len) + " bytes exceeds the limit of " +
                                   std::to_string(limits_.max_field));
            }
            if (body_.size() - pos < len) {
                throw TlvError(TlvReason::length_overruns, offset,
                               "field claims " + std::to_string(len) + " bytes, " +
                                   std::to_string(body_.size() - pos) + " remain");
            }
            fields_.push_back(Field{tag, body_.subspan(pos, len), offset});
            pos += len;

            if (fields_.size() > limits_.max_fields) {
                throw TlvError(TlvReason::too_many_fields, offset,
                               "more than " + std::to_string(limits_.max_fields) + " fields");
            }
        }
    }

    [[nodiscard]] ByteSpan require(std::uint8_t tag, std::optional<std::size_t> width) const {
        const std::optional<ByteSpan> value = find(tag);
        if (!value) {
            throw TlvError(TlvReason::missing_tag, 0, "no field with tag " + std::to_string(tag));
        }
        if (width && value->size() != *width) {
            throw TlvError(TlvReason::wrong_width, 0,
                           "tag " + std::to_string(tag) + " holds " +
                               std::to_string(value->size()) + " bytes, expected " +
                               std::to_string(*width));
        }
        return *value;
    }

    ByteSpan frame_;
    ByteSpan body_;
    TlvLimits limits_;
    std::uint8_t version_ = 0;
    std::size_t body_len_ = 0;
    std::vector<Field> fields_;
};

/// The schema this item exercises: one telemetry sample, and the tags it uses. The tags live next to
/// the code that reads them, not in a header shared with the peer, because the wire is the contract —
/// the numbers are what must not change, and a `constexpr` makes them greppable.
namespace tag {
inline constexpr std::uint8_t kDeviceId = 1;
inline constexpr std::uint8_t kSequence = 2;
inline constexpr std::uint8_t kTimestamp = 3;
inline constexpr std::uint8_t kTemperature = 4;  // centi-degrees, so no floats on the wire
inline constexpr std::uint8_t kLabel = 5;
inline constexpr std::uint8_t kOk = 6;
}  // namespace tag

struct Sample {
    std::uint32_t device_id = 0;
    std::uint16_t sequence = 0;
    std::uint64_t timestamp = 0;
    std::int32_t temperature_c_x100 = 0;
    std::string label;
    bool ok = false;
};

[[nodiscard]] inline Bytes encode(const Sample& s) {
    TlvWriter w;
    w.put_u32(tag::kDeviceId, s.device_id)
        .put_u16(tag::kSequence, s.sequence)
        .put_u64(tag::kTimestamp, s.timestamp)
        .put_u32(tag::kTemperature, static_cast<std::uint32_t>(s.temperature_c_x100))
        .put_string(tag::kLabel, s.label)
        .put_u8(tag::kOk, s.ok ? 1 : 0);
    return w.finish();
}

/// Decoding is where every field's absence has to be decided: `sequence` and `label` are optional, the
/// rest are not, and `expect_*` is how that asymmetry is written down instead of guessed.
[[nodiscard]] inline Sample decode(ByteSpan frame) {
    const TlvReader r(frame);
    Sample s;
    s.device_id = static_cast<std::uint32_t>(r.expect_u32(tag::kDeviceId));
    s.timestamp = r.expect_u64(tag::kTimestamp);
    s.temperature_c_x100 = static_cast<std::int32_t>(
        static_cast<std::uint32_t>(r.expect_u32(tag::kTemperature)));
    s.ok = r.expect_u8(tag::kOk) != 0;
    if (const auto seq = r.find(tag::kSequence)) {
        s.sequence = static_cast<std::uint16_t>(tlv_detail::load_le(*seq));
    }
    if (r.find(tag::kLabel)) {
        s.label = r.expect_string(tag::kLabel);
    }
    return s;
}

}  // namespace ladder

// ---------------------------------------------------------------------------
// The self-test and the demo.
// ---------------------------------------------------------------------------
namespace {

using ladder::as_bytes;
using ladder::Byte;
using ladder::ByteSpan;
using ladder::Bytes;
using ladder::Sample;
using ladder::TlvError;
using ladder::TlvLimits;
using ladder::TlvReader;
using ladder::TlvReason;
using ladder::TlvWriter;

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

/// Runs `fn` and reports the reason it refused, or `nullopt` if it did not throw at all. The point of a
/// machine-readable reason enum is that a test can name the reason instead of matching on `what()`.
template <class Fn>
std::optional<TlvReason> reason_of(Fn&& fn) {
    try {
        fn();
    } catch (const TlvError& e) {
        return e.reason();
    } catch (const std::exception&) {
        return TlvReason::bad_magic;  // threw, but not as a TlvError: the codec broke its contract
    }
    return std::nullopt;
}

[[nodiscard]] const char* reason_name(TlvReason r) noexcept {
    switch (r) {
        case TlvReason::bad_magic: return "bad_magic";
        case TlvReason::unsupported_version: return "unsupported_version";
        case TlvReason::truncated: return "truncated";
        case TlvReason::body_too_large: return "body_too_large";
        case TlvReason::length_overruns: return "length_overruns";
        case TlvReason::field_too_large: return "field_too_large";
        case TlvReason::too_many_fields: return "too_many_fields";
        case TlvReason::missing_tag: return "missing_tag";
        case TlvReason::wrong_width: return "wrong_width";
    }
    return "unknown";
}

/// Asserts the refusal happened *and* that it happened for the stated reason. Checking only "it threw"
/// would pass a build that rejects everything, including the input it is supposed to accept.
template <class Fn>
void check_reason(Fn&& fn, TlvReason expected, std::string_view what) {
    const std::optional<TlvReason> got = reason_of(std::forward<Fn>(fn));
    if (!got || *got != expected) {
        std::fprintf(stderr, "FAIL: %.*s — expected %s, got %s\n", static_cast<int>(what.size()),
                     what.data(), reason_name(expected), got ? reason_name(*got) : "no error");
        ++failures;
    }
}

/// Builds `magic | version | body_len | body` by hand, so a test can construct frames the writer
/// refuses to produce. A codec tested only against its own writer is tested against half its input.
Bytes hand_made_frame(ByteSpan body, std::uint8_t version = 1) {
    Bytes frame{as_bytes("TLV1"), as_bytes("TLV1") + 4};
    frame.push_back(static_cast<Byte>(version));
    const std::size_t n = body.size();
    for (int i = 0; i < 4; ++i) {
        frame.push_back(static_cast<Byte>((n >> (8 * i)) & 0xffu));
    }
    frame.insert(frame.end(), body.begin(), body.end());
    return frame;
}

void append_field(Bytes& body, std::uint8_t tag, ByteSpan payload) {
    body.push_back(static_cast<Byte>(tag));
    body.push_back(static_cast<Byte>(payload.size() & 0xffu));
    body.push_back(static_cast<Byte>((payload.size() >> 8) & 0xffu));
    body.insert(body.end(), payload.begin(), payload.end());
}

/// A view over a string literal's characters. Only used on literals, whose storage lives forever — the
/// one rule of S05 that a `ByteSpan` inherits unchanged.
ByteSpan span_of(std::string_view text) {
    return ByteSpan{as_bytes(text.data()), text.size()};
}

void test_round_trip_scalars() {
    TlvWriter w;
    w.put_u8(1, 0x7f)
        .put_u16(2, 0xbeef)
        .put_u32(3, 0xdeadbeefu)
        .put_u64(4, 0x0123456789abcdefull)
        .put_string(5, "hello, wire")
        .put_bytes(6, ByteSpan{as_bytes("raw"), 3});
    const Bytes frame = w.finish();

    const TlvReader r(frame);
    check_eq(r.version(), std::uint8_t{1}, "version round-trips");
    check_eq(r.field_count(), std::size_t{6}, "six fields came back");
    check_eq(r.expect_u8(1), 0x7full, "u8 keeps every bit");
    check_eq(r.expect_u16(2), 0xbeefull, "u16 keeps every bit");
    check_eq(r.expect_u32(3), 0xdeadbeefull, "u32 keeps every bit");
    check_eq(r.expect_u64(4), 0x0123456789abcdefull, "u64 keeps every bit");
    check_eq(r.expect_string(5), std::string("hello, wire"), "the string is byte-identical");
    check_eq(w.field_count(), std::size_t{6}, "the writer counted what it wrote");
    check_eq(w.body_size(), std::size_t{3 + 1 + 3 + 2 + 3 + 4 + 3 + 8 + 3 + 11 + 3 + 3},
             "the body is the sum of 3-byte field headers plus payloads");
}

void test_wire_bytes_are_little_endian() {
    TlvWriter w;
    w.put_u32(7, 0x01020304u);
    const Bytes frame = w.finish();

    check_eq(frame.size(), std::size_t{9 + 3 + 4}, "header + field header + payload");
    check(std::memcmp(frame.data(), "TLV1", 4) == 0, "magic is the four ASCII bytes TLV1");
    check_eq(frame[4], Byte{1}, "the version byte follows the magic");
    check_eq(frame[5], Byte{7}, "body_len low byte is the body size");
    check_eq(frame[8], Byte{0}, "and its high byte is zero");
    check_eq(frame[12], Byte{0x04}, "0x01020304 stores its low byte first");
    check_eq(frame[13], Byte{0x03}, "then 0x03");
    check_eq(frame[14], Byte{0x02}, "then 0x02");
    check_eq(frame[15], Byte{0x01}, "and its high byte last");
}

void test_unknown_tags_are_skipped_not_fatal() {
    // A frame from a *newer* writer: same magic, same version, one tag this build has never seen.
    Bytes body;
    const Byte four[] = {Byte{0x2a}, Byte{0}, Byte{0}, Byte{0}};
    const Byte eight[] = {Byte{0x2a}, Byte{0}, Byte{0}, Byte{0},
                          Byte{0},    Byte{0}, Byte{0}, Byte{0}};
    append_field(body, 1, ByteSpan{four, 4});       // kDeviceId, four bytes wide
    append_field(body, 200, span_of("node-7"));     // unknown to this reader
    append_field(body, 3, ByteSpan{eight, 8});      // kTimestamp, eight bytes wide
    const Bytes frame = hand_made_frame(body);

    const TlvReader r(frame);
    check_eq(r.field_count(), std::size_t{3}, "the unknown field is kept, not dropped");
    check_eq(r.expect_u32(1), 42ull, "known fields before the unknown one still decode");
    check_eq(r.expect_u64(3), 42ull, "and so do the known fields after it");
    check(r.find(200).has_value(), "find() sees the unknown tag even though no name exists for it");
}

void test_duplicate_tags_last_wins() {
    Bytes body;
    const Byte first[] = {Byte{1}, Byte{0}, Byte{0}, Byte{0}};
    const Byte second[] = {Byte{2}, Byte{0}, Byte{0}, Byte{0}};
    append_field(body, 9, ByteSpan{first, 4});
    append_field(body, 9, ByteSpan{second, 4});
    const Bytes frame = hand_made_frame(body);

    const TlvReader r(frame);
    check_eq(r.field_count(), std::size_t{2}, "both copies are in the field list");
    check_eq(r.expect_u32(9), 2ull, "the last duplicate wins, by documented rule");
}

void test_every_truncation_is_rejected() {
    const Sample s{7, 42, 1'700'000'000'000ull, -1234, "sensor-a", true};
    const Bytes frame = ladder::encode(s);
    check(frame.size() > 20, "the sample frame is big enough to cut in interesting places");

    // No prefix of a valid frame may parse. Not "most of them": every single one, which is the
    // difference between a parser that happens to be safe and one that is safe by construction.
    int accepted = 0;
    for (std::size_t n = 0; n < frame.size(); ++n) {
        const ByteSpan prefix{frame.data(), n};
        const std::optional<TlvReason> reason = reason_of([prefix] { TlvReader probe(prefix); });
        if (!reason) ++accepted;
    }
    check_eq(accepted, 0, "every truncated prefix throws");

    const TlvReader whole(frame);
    check_eq(whole.expect_u32(ladder::tag::kDeviceId), 7ull, "the whole frame still parses");
}

void test_lying_lengths_are_rejected() {
    // A field header that promises 65535 bytes and delivers none. This is the shape of every
    // length-prefix bug: the reader believes the number, then reads (or reserves) past the buffer.
    Bytes body = {Byte{1}, Byte{0xff}, Byte{0xff}};
    const Bytes overruns = hand_made_frame(body);
    check_reason([&] { TlvReader probe(overruns); }, TlvReason::length_overruns,
                 "a field that overruns the body is refused");

    // And a body that promises more than the frame contains, the same trick one level up.
    Bytes frame = hand_made_frame(span_of("abc"));
    frame[5] = Byte{0xff};
    frame[6] = Byte{0xff};
    frame[7] = Byte{0x0f};
    frame[8] = Byte{0x00};
    check_reason([&] { TlvReader probe(frame); }, TlvReason::truncated,
                 "a body_len larger than the buffer is refused");

    // A body_len beyond the configured budget is refused *before* the size is used for anything.
    Bytes huge = hand_made_frame({});
    huge[5] = Byte{0xff};
    huge[6] = Byte{0xff};
    huge[7] = Byte{0xff};
    huge[8] = Byte{0x7f};  // 0x7fffffff
    check_reason([&] { TlvReader probe(huge); }, TlvReason::body_too_large,
                 "an absurd declared body trips the budget, not an allocation");

    // A tiny budget rejects an honestly-sized frame: the limit is the caller's, not the peer's.
    const Bytes small = hand_made_frame(span_of("abc"));
    check_reason([&] { TlvReader probe(small, TlvLimits{.max_body = 2}); }, TlvReason::body_too_large,
                 "the caller's budget wins over a truthful length");
}

void test_bad_magic_and_version() {
    Bytes frame = hand_made_frame({});
    frame[0] = Byte{'T'};
    frame[1] = Byte{'L'};
    frame[2] = Byte{'V'};
    frame[3] = Byte{'2'};
    check_reason([&] { TlvReader probe(frame); }, TlvReason::bad_magic, "a wrong magic is refused");

    const Bytes v2 = hand_made_frame({}, /*version=*/2);
    check_reason([&] { TlvReader probe(v2); }, TlvReason::unsupported_version,
                 "a version this build does not speak is refused, distinctly");
    check_reason([&] { TlvReader probe(ByteSpan{}); }, TlvReason::truncated,
                 "an empty buffer is truncated, not a crash");
}

void test_missing_and_miswidth_tags() {
    TlvWriter w;
    w.put_u16(ladder::tag::kSequence, 3);
    const Bytes frame = w.finish();
    const TlvReader r(frame);

    check_reason([&] { (void)r.expect_u32(ladder::tag::kDeviceId); }, TlvReason::missing_tag,
                 "a required tag that is absent is an error");
    check_reason([&] { (void)r.expect_u32(ladder::tag::kSequence); }, TlvReason::wrong_width,
                 "a 2-byte field read as a u32 is an error, not a reinterpretation");
    check_eq(r.expect_u16(ladder::tag::kSequence), 3ull, "the width that matches reads fine");
    check(!r.find(ladder::tag::kLabel).has_value(), "find() reports absence as nullopt, no exception");
}

void test_empty_body_and_empty_payload() {
    const Bytes empty_frame = TlvWriter{}.finish();
    check_eq(empty_frame.size(), std::size_t{9}, "a header with no fields is 9 bytes");
    const TlvReader empty(empty_frame);
    check_eq(empty.field_count(), std::size_t{0}, "and it parses to zero fields");
    check_eq(empty.body_size(), std::size_t{0}, "with an empty body");

    TlvWriter w;
    w.put_string(ladder::tag::kLabel, "");
    const Bytes frame = w.finish();
    const TlvReader r(frame);
    check_eq(r.field_count(), std::size_t{1}, "a zero-length field is still a field");
    check(r.find(ladder::tag::kLabel).has_value(), "and find() reports it as present");
    check_eq(r.find(ladder::tag::kLabel)->size(), std::size_t{0}, "with an empty view");
    check_eq(r.expect_string(ladder::tag::kLabel), std::string(""), "and it decodes to an empty string");
}

void test_limits_are_enforced_by_both_sides() {
    // Writer: it refuses to produce a frame the reader would have to reject.
    check_reason(
        [&] {
            TlvWriter w(TlvLimits{.max_fields = 2});
            w.put_u8(1, 1).put_u8(2, 2).put_u8(3, 3);
        },
        TlvReason::too_many_fields, "the writer refuses to exceed max_fields");
    check_reason(
        [&] {
            TlvWriter w(TlvLimits{.max_body = 4});
            w.put_u8(1, 1).put_u8(2, 2);
        },
        TlvReason::body_too_large, "the writer refuses to exceed max_body");
    check_reason(
        [&] {
            TlvWriter w(TlvLimits{.max_field = 2});
            w.put_u32(1, 0);
        },
        TlvReason::field_too_large, "the writer refuses a field wider than max_field");

    // Reader: the same budget applied to bytes that did not come from this writer.
    Bytes body;
    append_field(body, 1, span_of("a"));
    append_field(body, 2, span_of("bb"));
    append_field(body, 3, span_of("ccc"));
    const Bytes honest = hand_made_frame(body);
    check_reason([&] { TlvReader probe(honest, TlvLimits{.max_fields = 2}); },
                 TlvReason::too_many_fields, "the reader stops after max_fields");
    check_reason([&] { TlvReader probe(honest, TlvLimits{.max_field = 2}); },
                 TlvReason::field_too_large, "the reader stops at a field wider than max_field");
    check_eq(TlvReader(honest).field_count(), std::size_t{3}, "with default limits it reads fine");
}

void test_trailing_bytes_belong_to_the_next_frame() {
    Bytes stream = ladder::encode(Sample{1, 2, 3, 4, "x", false});
    const std::size_t first = stream.size();
    const Bytes second = ladder::encode(Sample{9, 8, 7, -6, "yy", true});
    stream.insert(stream.end(), second.begin(), second.end());

    const TlvReader a(ByteSpan{stream.data(), first});
    check_eq(a.expect_u32(ladder::tag::kDeviceId), 1ull, "frame one stops at its declared body");
    // Slicing first, then handing over exactly one frame: the contract is that the reader does not
    // have to guess where a frame ends, and that it never looks past `body_len`.
    const TlvReader b(ByteSpan{stream.data() + first, stream.size() - first});
    check_eq(b.expect_u32(ladder::tag::kDeviceId), 9ull, "frame two decodes from its own offset");
    check_eq(ladder::decode(ByteSpan{stream.data() + first, stream.size() - first}).label,
             std::string("yy"), "and the convenience decoder agrees");
}

void test_zero_copy_views_point_into_the_frame() {
    const Sample s{5, 6, 7, 8, "a-fairly-long-label", true};
    const Bytes frame = ladder::encode(s);
    const TlvReader r(frame);

    const std::optional<ByteSpan> label = r.find(ladder::tag::kLabel);
    check(label.has_value(), "the label field is found");
    const bool inside = label->data() >= frame.data() && label->data() < frame.data() + frame.size();
    check(inside, "the span points into the caller's buffer, not into a copy");
    check_eq(label->size(), std::size_t{19}, "and its size is the payload length");

    // The copy path: safe against a frame that is about to die, which the view is not.
    const std::string copied = [&] {
        const Bytes temporary = ladder::encode(s);
        return TlvReader(temporary).expect_string(ladder::tag::kLabel);
    }();
    check_eq(copied, std::string("a-fairly-long-label"), "expect_string survives the frame's death");
}

void test_sample_round_trip_and_forward_compatibility() {
    const Sample sent{7, 42, 1'700'000'000'000ull, -1234, "sensor-a", true};
    const Bytes frame = ladder::encode(sent);
    const Sample got = ladder::decode(frame);

    check_eq(got.device_id, sent.device_id, "device id round-trips");
    check_eq(got.sequence, sent.sequence, "sequence round-trips");
    check_eq(got.timestamp, sent.timestamp, "timestamp round-trips, all 64 bits of it");
    check_eq(got.temperature_c_x100, sent.temperature_c_x100, "a negative temperature survives the cast");
    check_eq(got.label, sent.label, "label round-trips");
    check_eq(got.ok, sent.ok, "the bool survives as a byte");

    // The same message with an extra field appended, as a future writer would send it: this build
    // must still decode it. That is the whole payoff of TLV over a fixed struct layout.
    Bytes body(frame.begin() + 9, frame.end());
    append_field(body, 250, span_of("future"));
    const Sample newer = ladder::decode(hand_made_frame(body));
    check_eq(newer.device_id, sent.device_id, "an unknown tag does not disturb the known ones");
    check_eq(newer.label, sent.label, "and the last known field is still found");
}

int run_tests() {
    test_round_trip_scalars();
    test_wire_bytes_are_little_endian();
    test_unknown_tags_are_skipped_not_fatal();
    test_duplicate_tags_last_wins();
    test_every_truncation_is_rejected();
    test_lying_lengths_are_rejected();
    test_bad_magic_and_version();
    test_missing_and_miswidth_tags();
    test_empty_body_and_empty_payload();
    test_limits_are_enforced_by_both_sides();
    test_trailing_bytes_belong_to_the_next_frame();
    test_zero_copy_views_point_into_the_frame();
    test_sample_round_trip_and_forward_compatibility();
    return failures == 0 ? 0 : 1;
}

std::string hexdump(ByteSpan bytes) {
    std::string out;
    char buf[8];
    for (std::size_t i = 0; i < bytes.size(); ++i) {
        std::snprintf(buf, sizeof buf, "%02x ", std::to_integer<unsigned>(bytes[i]));
        out += buf;
        if ((i + 1) % 16 == 0 && i + 1 < bytes.size()) out += "\n             ";
    }
    return out;
}

void demo() {
    std::printf("tlv_binary_protocol: a length-prefixed field stream, validated once\n\n");

    const Sample s{7, 42, 1'700'000'000'000ull, 2150, "sensor-a", true};
    const Bytes frame = ladder::encode(s);
    std::printf("encoded %zu-byte frame:\n             %s\n\n", frame.size(), hexdump(frame).c_str());

    const TlvReader r(frame);
    std::printf("%s\n", r.describe().c_str());

    const Sample back = ladder::decode(frame);
    std::printf("\ndecoded: device=%u seq=%u ts=%llu temp=%.2fC label=\"%s\" ok=%s\n",
                back.device_id, static_cast<unsigned>(back.sequence),
                static_cast<unsigned long long>(back.timestamp),
                static_cast<double>(back.temperature_c_x100) / 100.0, back.label.c_str(),
                back.ok ? "true" : "false");

    std::printf("\nwhat a hostile buffer looks like:\n");
    const auto show = [](std::string_view what, const std::optional<TlvReason>& reason) {
        std::printf("  %-28.*s -> %s\n", static_cast<int>(what.size()), what.data(),
                    reason ? reason_name(*reason) : "accepted (!)");
    };
    const Bytes short_frame{frame.begin(), frame.begin() + 11};
    show("truncated at 11 bytes", reason_of([&] { TlvReader probe(short_frame); }));

    // Overstate one field's length by patching its header, which is the whole bug class in one edit:
    // the length byte at `offset + 1` is believed by every parser that does not check it.
    std::size_t label_offset = 0;
    for (const auto& f : r.fields()) {
        if (f.tag == ladder::tag::kLabel) label_offset = f.offset;
    }
    Bytes lying = frame;
    if (label_offset != 0) {
        lying[label_offset + 1] = Byte{0xff};
        show("field length overstated", reason_of([&] { TlvReader probe(lying); }));
    }

    Bytes bad_magic = frame;
    bad_magic[0] = Byte{'X'};
    show("one flipped magic byte", reason_of([&] { TlvReader probe(bad_magic); }));

    Bytes future{frame.begin() + 9, frame.end()};
    append_field(future, 250, span_of("a field from 2031"));
    const Sample newer = ladder::decode(hand_made_frame(future));
    std::printf("  %-28s -> accepted, device=%u label=\"%s\"\n", "an unknown tag added",
                newer.device_id, newer.label.c_str());

    // Throughput, with the caveat stated: this is an order-of-magnitude figure on one machine, not a
    // benchmark. The interesting number is that encoding allocates once (the frame) and decoding none.
    constexpr int kRoundTrips = 100000;
    const auto start = std::chrono::steady_clock::now();
    std::uint64_t checksum = 0;
    for (int i = 0; i < kRoundTrips; ++i) {
        const Bytes encoded = ladder::encode(Sample{static_cast<std::uint32_t>(i),
                                                    static_cast<std::uint16_t>(i & 0xffff), 1, 2,
                                                    "sensor-a", true});
        const Sample decoded = ladder::decode(encoded);
        checksum += decoded.device_id;
    }
    const auto ns = std::chrono::duration_cast<std::chrono::nanoseconds>(
                        std::chrono::steady_clock::now() - start)
                        .count();
    std::printf("\n%u encode+decode round trips in %lld ms (%.0f ns each), checksum %llu\n",
                kRoundTrips, static_cast<long long>(ns / 1'000'000),
                static_cast<double>(ns) / kRoundTrips,
                static_cast<unsigned long long>(checksum));
    std::printf("sizeof(Sample)=%zu on the wire %zu bytes: no padding, no host byte order\n",
                sizeof(Sample), frame.size());
}

}  // namespace

int main(int argc, char** argv) {
    if (argc > 1 && std::string_view(argv[1]) == "--selftest") {
        const int rc = run_tests();
        if (rc == 0) std::printf("all tlv_binary_protocol tests passed\n");
        return rc;
    }
    if (argc > 1 && std::string_view(argv[1]) == "--help") {
        std::printf("usage: %s [--selftest|--help]\n", argv[0]);
        return 0;
    }
    demo();
    return 0;
}
