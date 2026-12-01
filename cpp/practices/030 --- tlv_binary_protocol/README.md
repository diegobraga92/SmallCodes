# 030 · TLV binary protocol

A length-prefixed field stream in two types: a writer that can only produce valid frames, and a reader
that validates the whole buffer in its constructor and then hands out zero-copy views. Every number on
the wire is little-endian by decree, every length is checked before it is used, and unknown tags are a
feature rather than an error.

## Problem

- Wire format: `magic:4="TLV1"`, `version:u8=1`, `body_len:u32`, then `body` — a sequence of
  `tag:u8`, `len:u16`, `payload:len` fields. Nothing is host-endian, nothing is padded, nothing depends
  on a struct's layout.
- `TlvWriter` writes fields by tag with a stated width (`put_u8/u16/u32/u64`, `put_bytes`, `put_string`)
  and emits a complete frame in `finish()`.
- `TlvReader` parses a frame once. Truncation, a lying length, a wrong magic, a wrong version, an
  oversized body or too many fields are all refused at construction with a machine-readable reason and
  the byte offset where the frame stopped making sense.
- Accessors after construction cannot discover a structural problem: `expect_uN` / `expect_string` fail
  only on a *missing* or *wrong-width* tag, and `find()` reports absence as `nullopt` with no exception.
- `find()` returns a `std::span<const std::byte>` into the caller's buffer — zero copies — while
  `expect_string()` copies for the case where the frame is a temporary.
- Unknown tags are kept and skipped over, so a newer writer's extra field is a non-breaking change.
  Duplicate tags resolve to the last occurrence, stated rather than accidental.
- `TlvLimits` carries the parser's budget (body bytes, field count, field width); the same struct is
  enforced by both the writer and the reader.

## Interface

```cpp
namespace ladder {

using Bytes    = std::vector<std::byte>;
using ByteSpan = std::span<const std::byte>;

struct TlvLimits { std::size_t max_body{1 << 20}, max_fields{4096}, max_field{65535}; };

enum class TlvReason { bad_magic, unsupported_version, truncated, body_too_large,
                       length_overruns, field_too_large, too_many_fields,
                       missing_tag, wrong_width };

class TlvError : public std::runtime_error {           // what() for logs, reason() for policy
    TlvReason reason() const noexcept;
    std::size_t offset() const noexcept;
};

class TlvWriter {
public:
    explicit TlvWriter(TlvLimits limits = {});

    TlvWriter& put_u8 (std::uint8_t tag, std::uint8_t  value);   // chainable
    TlvWriter& put_u16(std::uint8_t tag, std::uint16_t value);
    TlvWriter& put_u32(std::uint8_t tag, std::uint32_t value);
    TlvWriter& put_u64(std::uint8_t tag, std::uint64_t value);
    TlvWriter& put_bytes (std::uint8_t tag, ByteSpan payload);
    TlvWriter& put_string(std::uint8_t tag, std::string_view text);

    Bytes finish() const;                              // header written last, from the real body
    std::size_t field_count() const noexcept;
    std::size_t body_size()   const noexcept;
};

class TlvReader {
public:
    struct Field { std::uint8_t tag; ByteSpan value; std::size_t offset; };

    explicit TlvReader(ByteSpan frame, TlvLimits limits = {});   // validates everything, once

    std::uint8_t version() const noexcept;
    std::size_t  body_size() const noexcept;
    std::size_t  field_count() const noexcept;
    const std::vector<Field>& fields() const noexcept;

    std::optional<ByteSpan> find(std::uint8_t tag) const noexcept;   // zero-copy, last wins
    std::uint64_t expect_u8 (std::uint8_t tag) const;                // missing_tag / wrong_width
    std::uint64_t expect_u16(std::uint8_t tag) const;
    std::uint64_t expect_u32(std::uint8_t tag) const;
    std::uint64_t expect_u64(std::uint8_t tag) const;
    std::string   expect_string(std::uint8_t tag) const;             // copies

    std::string describe() const;                                    // tag/len/offset dump
};

}  // namespace ladder
```

## Why this design

1. **The wire format is bytes and arithmetic, never a struct.** `examples/bin_parser.cpp` has a tidy
   `FileHeader { char magic[4]; uint8_t version; uint8_t reserved[3]; uint32_t record_count; }` — and
   `memcpy`-ing that struct onto a socket is the bug this item exists to prevent: padding between the
   `uint8_t` fields, host endianness in `record_count`, and a layout that silently changes when someone
   reorders a member. Here the same information is `magic:4 | version:1 | body_len:4`, each number
   assembled byte by byte, and the test asserts the exact bytes (`0x01020304` stores as `04 03 02 01`).
2. **`memcpy` or shifts, never `reinterpret_cast<const uint32_t*>`.** A cast to a wider pointer is
   undefined on alignment and a type pun in the same step. The seed's `read_u32_le` already gets this
   right by assembling from `uint8_t`s; this item keeps that and states the rule (W06) so the next
   reader does not "simplify" it back into a cast.
3. **Parsing happens once, in the constructor.** After `TlvReader` returns, the bytes have been walked
   end to end: header, count, every length, every bound. Every later call is a lookup over a validated
   vector of views, which is why `find()` is `noexcept` and `describe()` cannot fail. Validating lazily,
   per accessor, means every caller has to remember to check — and one of them will not.
4. **The length prefix is checked before it is used, in both directions.** `len <= remaining` comes
   first, then the subspan; for an allocating parser the same check is what stops a 12-byte frame from
   requesting 64 KiB, and a 4-byte length from requesting 4 GiB. The test that patches a tag's length to
   `0xff` is the whole bug class in one byte.
5. **Unknown tags are skipped and kept, not rejected.** That is the difference between a protocol you
   can extend and one that needs a synchronised upgrade: a new field is a new tag number, old readers
   walk past it, new readers see it. The forward-compatibility test appends a tag this build has never
   heard of and asserts the known fields still decode.
6. **One exception type, with a reason and an offset.** `TlvError` derives from `std::runtime_error` so
   it logs like a normal error, but `reason()` is what a test or a retry policy reads — `check_reason`
   asserts on the enum, not on the message text. A `std::runtime_error("bad")` that must be
   string-matched is a bug waiting for someone to reword the message.
7. **The writer refuses what the reader would reject.** Both sides take `TlvLimits`; the writer throws
   before writing a field that would exceed the count, body or width budget. An invalid frame becomes
   unrepresentable from this side of the link, and the limits live in one struct instead of two sets of
   constants that drift apart.
8. **The header is written last.** `finish()` builds `magic | version | body_len` from a body that
   already exists, so the declared length cannot disagree with the payload. The alternative — reserve a
   placeholder, patch it at the end — is correct only while no early return or exception skips the patch.
9. **`find()` is zero-copy on purpose, and `expect_string()` exists for the same reason.** A `ByteSpan`
   into the caller's buffer is free and it dangles as soon as that buffer dies (S05's rule, one type
   over); a copy is safe against a temporary and allocates. Both are one call away, so the choice is
   made at the call site instead of hidden inside the parser.
10. **A zero-length payload is still a field.** `find()` scans backwards to the last match rather than
    testing `value.empty()`, so "tag present with no bytes" and "tag absent" stay distinguishable. The
    empty-string test pins it, because the alternative collapses two different messages into one.
11. **`expect_u32` on a 2-byte field is an error, not a zero-extend.** Tags carry meaning; widths are part
    of the schema. Silently widening is how version skew turns into plausible garbage two layers up —
    `wrong_width` makes it a loud failure at the boundary instead.

## Complexity

| operation | cost |
|---|---|
| `put_*` | O(1) amortised append; one bounds check, no allocation after the first grow |
| `finish` | O(body) — the header plus one copy of the body into the frame |
| `TlvReader` construction | O(fields) — a single linear validation pass, and `max_fields` bounds the work |
| `find` | O(fields) — a reverse scan over at most `max_fields` views; no allocation, no exception |
| `expect_uN` | O(fields) for the lookup; the string form also copies its bytes |
| memory | one `std::vector<Field>` of 24-byte views per reader; the payload is never copied |

The cost that is deliberately *not* here: no compression, no checksum, no encryption — those compose
*around* a framed format, and `examples/packet_receiver.cpp` shows the checksum half. There is also no
streaming reader: this type owns one whole frame at a time, which is what makes "validated once"
possible in the first place.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| `reinterpret_cast<const u32*>(body + off)` | UB on unaligned offsets; works on x86 until the optimiser or an ARM build intervenes | `test_wire_bytes_are_little_endian` (assembled from bytes, never cast) |
| Trusting `len` before checking the remainder | reads past the buffer — or, with `reserve(len)`, a remote OOM from a 4-byte header | `test_lying_lengths_are_rejected` |
| Trusting `body_len` before checking the frame size | a reader that parses garbage past the end of the buffer | the same test, one level up |
| Writing the header first and patching `body_len` later | a frame claiming more bytes than it holds after any early return | `finish()` computes it from the body; `test_round_trip_scalars` doubles as the length check |
| Rejecting unknown tags | every protocol extension becomes a coordinated release | `test_unknown_tags_are_skipped_not_fatal` |
| `find()` returning the *first* duplicate | a retransmitted value is silently ignored | `test_duplicate_tags_last_wins` |
| Treating an empty payload as "absent" | two distinct messages decode identically | `test_empty_body_and_empty_payload` |
| Clamping a short read instead of refusing it | partial structures that look valid: the worst outcome for a protocol | `test_every_truncation_is_rejected` (every prefix of a good frame) |
| No body / field / count limits | one hostile frame picks the allocation size for you | `test_limits_are_enforced_by_both_sides` |
| `expect_*` returning a default for a missing tag | "device 0" and "no device given" become indistinguishable | `test_missing_and_miswidth_tags` |
| `memcpy`-ing a struct out of the buffer | padding bytes and byte order leak into the protocol | the wire-byte test, plus the demo's hexdump |

## Drills

**W06 · The cast taxonomy.** This item turns the drill's cast table into operational code: `static_cast`
for the width-preserving narrowing the accessors do, `reinterpret_cast` only for `char*` ↔ `std::byte*`
(quarantined in one `as_bytes` helper), and *no* pointer cast on the payload at all. The break step is the
interesting one — replace `load_le` with a dereferenced `reinterpret_cast<const std::uint32_t*>` and watch
it keep working on x86 while becoming undefined. That is precisely the failure mode a "checked when?"
column is supposed to catch before a cross-compile does.

**S05 · `string_view` tokenizer.** Same ownership question, different element type: `find()` hands back a
`ByteSpan` that borrows the caller's buffer, the test verifies the view points *inside* the frame rather
than into a copy, and `expect_string()` is the copying escape hatch for temporaries. The drill's
dangling-temporary break maps onto `const TlvReader r(make_frame()); r.find(tag)` — the view outlives
nothing, and ASan says so at the first read.

## Provenance

Seeded from `examples/bin_parser.cpp` (magic/version/record framing, the safe little-endian read helpers,
and the `MAX_RECORDS` / `MAX_PAYLOAD` sanity limits that became `TlvLimits`) and
`examples/packet_receiver.cpp` (parts identified by id, checksum validated before a payload is trusted).
Written for this item: the tag/length/value body inside a declared-length frame, parse-once validation in
the `TlvReader` constructor, the `TlvReason` enum with `TlvError::offset()`, zero-copy `find()` next to
copying `expect_string()`, last-duplicate-wins, forward compatibility for unknown tags, limits enforced by
writer and reader alike, the exact-bytes little-endian assertions, and the every-prefix truncation test.
