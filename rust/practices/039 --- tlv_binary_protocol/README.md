# 039 · TLV binary protocol

Tag, length, value — with every length checked against what is actually left in the buffer before it is
used, every truncation refused, unknown tags preserved, and limits that are part of the type rather than a
comment. Twelve tests, one of which feeds the parser *every* prefix of a valid frame.

## Problem

- `Writer::new()` builds a frame field by field: `put_u8`, `put_u16`, `put_u32`, `put_u64`, `put_str`,
  `put_bytes`, then `finish()` writes `"TLV1"`, the version byte and the little-endian `body_len` around it.
  Every `put_*` returns `Result<(), TlvError>` because a limit can be hit at any of them.
- `Reader::new(frame)` validates the whole frame once: magic, version, `body_len` **equal** to the body's
  length, the frame and field limits, and every field header against the remaining bytes. If you hold a
  `Reader`, those checks have already passed.
- `find(tag)` returns the **last** field with that tag; `expect_u8/u16/u32/u64/str` check the width and name
  the mismatch. Unknown tags are ordinary fields — `find(200)` works with no name for 200.
- `Reading` is the protocol applied to a record (`device_id`, `timestamp`, `label`, `calibrated`), so the item
  exercises `encode`/`decode` and not only round-trips of a codec.
- `Limits` bounds the frame, one field, and the field count; both writer and reader enforce them.

## Interface

```rust
pub const MAGIC: [u8; 4] = *b"TLV1";
pub const VERSION: u8 = 1;
pub const HEADER_BYTES: usize = 9;
pub const FIELD_HEADER_BYTES: usize = 3;

pub struct Limits { pub max_frame_bytes: usize, pub max_field_bytes: usize, pub max_fields: usize }

pub enum TlvError {
    Truncated { needed: usize, available: usize },
    BadMagic,
    UnsupportedVersion(u8),
    FrameTooLarge { len: usize, limit: usize },
    FieldTooLarge { tag: u8, len: usize, limit: usize },
    TooManyFields { limit: usize },
    TrailingBytes { declared: usize, actual: usize },
    MissingTag(u8),
    InvalidUtf8 { tag: u8 },
    WrongWidth { tag: u8, expected: usize, actual: usize },
}

pub struct Writer { /* body, fields, limits */ }
impl Writer {
    pub fn new() -> Self;
    pub fn with_limits(limits: Limits) -> Self;
    pub fn put_u8(&mut self, tag: u8, value: u8) -> Result<(), TlvError>;
    pub fn put_u16(&mut self, tag: u8, value: u16) -> Result<(), TlvError>;
    pub fn put_u32(&mut self, tag: u8, value: u32) -> Result<(), TlvError>;
    pub fn put_u64(&mut self, tag: u8, value: u64) -> Result<(), TlvError>;
    pub fn put_str(&mut self, tag: u8, text: &str) -> Result<(), TlvError>;
    pub fn put_bytes(&mut self, tag: u8, payload: &[u8]) -> Result<(), TlvError>;
    pub fn field_count(&self) -> usize;
    pub fn finish(self) -> Result<Vec<u8>, TlvError>;
}

pub struct Reader<'a> { /* version, fields, limits */ }
impl<'a> Reader<'a> {
    pub fn new(frame: &'a [u8]) -> Result<Self, TlvError>;
    pub fn with_limits(frame: &'a [u8], limits: Limits) -> Result<Self, TlvError>;
    pub fn version(&self) -> u8;
    pub fn field_count(&self) -> usize;
    pub fn find(&self, tag: u8) -> Option<&'a [u8]>;
    pub fn expect_u8(&self, tag: u8) -> Result<u8, TlvError>;
    pub fn expect_u16(&self, tag: u8) -> Result<u16, TlvError>;
    pub fn expect_u32(&self, tag: u8) -> Result<u32, TlvError>;
    pub fn expect_u64(&self, tag: u8) -> Result<u64, TlvError>;
    pub fn expect_str(&self, tag: u8) -> Result<&'a str, TlvError>;
    pub fn describe(&self) -> String;
}

pub struct Reading { pub device_id: u32, pub timestamp: u64, pub label: String, pub calibrated: bool }
```

## Why this design

1. **Validation happens in `Reader::new`, and the type proves it.** A `Reader` cannot exist for an invalid
   frame, so `expect_u32` never re-checks the magic or wonders whether the field list was parsed
   consistently. That is the same "parse, don't validate" move as item 040's `Manifest`: one constructor,
   one place where the invariants are established.
2. **`body_len` must equal the body, not be at least it.** Accepting trailing bytes means a parser cannot
   distinguish a complete frame from a prefix of a larger one — exactly the confusion that length-prefixed
   *framing* (item 041) exists to avoid. The error names both numbers: `TrailingBytes { declared, actual }`.
3. **Every length is compared with what is left before the slice.** `end > body.len()` is checked before
   `&body[start..end]`, so the only way to index is through a slice already known to fit. Rust would panic on
   a bad range — safe, but useless to a network peer; the parser turns it into an error instead.
4. **`u16` lengths on fields, `u32` on the body — and both are checked twice.** The writer refuses a payload
   that does not fit the length field; the reader refuses a length that does not fit the buffer. The frame is
   then bounded by `Limits` on top, which is the only defence against a self-consistent 4 GB `body_len`.
5. **Unknown tags are data, not errors.** A reader that rejects tag 200 makes every extension a coordinated
   release; one that keeps it lets a newer writer talk to an older reader, and `find(200)` still answers. The
   test puts an unknown field *between* two known ones and checks the known ones still decode.
6. **Duplicates are resolved by a documented rule, not by luck.** `find` deliberately returns the last match:
   writers that append an override are common, and "first wins" would silently ignore them. The test pins it
   so the choice cannot drift.
7. **Width is an accessor concern.** `expect_u64` on a 4-byte field is `WrongWidth`, not zero-padding: a
   padded read turns a protocol bug into a plausible number, which is worse than an error because it travels.
8. **Invalid UTF-8 has its own variant.** `expect_str` could report `MissingTag` for a non-text field, but
   "there is no such field" and "that field is not text" are different bugs on different sides of the wire.

## Complexity

| operation | cost |
|---|---|
| `put_bytes` | O(len) copy, plus two limit comparisons |
| `finish` | O(n) copy into a frame with the header in front; one allocation of the exact size |
| `Reader::new` | O(n) validation plus O(fields) `Field` records; each `value` is a borrowed slice, so no payload is copied |
| `find` | O(fields) scan from the end — last-wins without a second pass |
| `expect_u64` | O(1) after that scan |
| memory | `Writer` holds the body; `Reader` holds one `(tag, slice)` per field and borrows the frame |

The reader never copies a payload: `Field<'a>` is a tag and a `&'a [u8]`, so decoding a 10 MB frame allocates
one `Vec<Field>` — 24 bytes per field — and nothing else.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| Trusting `u16_len` before comparing it with the buffer | a 3-byte field claiming 65 535 bytes panics or reads out of bounds | `every_truncation_is_rejected` (all 42 prefixes refused) |
| Accepting trailing bytes | a frame and a prefix of a larger frame are indistinguishable | `a_length_that_disagrees_with_the_buffer_is_rejected` (`TrailingBytes`) |
| Rejecting unknown tags | every protocol extension needs every client upgraded in lock-step | `an_unknown_tag_is_kept_not_rejected` |
| "First duplicate wins" | a writer that appends an override is silently ignored | `a_duplicate_tag_resolves_to_the_last_one` |
| Padding a short field on read | a 32-bit value becomes a plausible 64-bit one | `a_missing_tag_and_a_wrong_width_are_different_errors` |
| No frame limit | a peer sends `body_len = 4 GiB` and the process allocates it | `limits_are_enforced_before_the_memory_is_used` |
| Byte order inherited from the host | x86 and ARM disagree about every number | `the_wire_is_little_endian` (`0x01020304` → `04 03 02 01`) |
| One error for "missing" and "not text" | a UTF-8 bug looks like a missing field in the logs | `a_non_utf8_text_field_is_its_own_error` (`InvalidUtf8`) |

## Follow-ups

- **`impl Display` for `Reader`** so a log line is `format!("{reader}")` rather than `reader.describe()`.
- **A `Cursor`-based reader** for streaming a body without collecting `Vec<Field>`: the same validation, one
  field in memory at a time. That is where a 10 MB frame stops costing 24 bytes per field.
- **Fuzzing the parser** (drill `P05`, and item 038's tooling): `Reader::new` is a pure function from bytes to
  `Result`, which is exactly the shape a fuzzer wants. Property: no input panics, and no `Ok` is returned for a
  buffer where `body_len` disagrees with the length.

## Drills

**W01 · Integers, sizes, endianness.** The item is that drill applied to a wire format: `u8`/`u16`/`u32`/`u64`
little-endian, `to_le_bytes`/`from_le_bytes` on both sides, and a test that reads the bytes by hand rather than
trusting the round-trip. Exercise: write the same `0x01020304` with `to_be_bytes` and predict which test fails
(it is `the_wire_is_little_endian`, and only that one — which is the point of testing the wire and not the
codec).

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The format is the one item
030 of the C++ ladder specifies (same header, same field layout), rewritten with Rust's `Result` and borrowed
slices so the reader copies nothing. Written for this item: the error enum with the numbers in it, `Limits` on
both sides, the `Reading` record on top of the codec, and the twelve tests — including the exhaustive prefix
sweep and the both-sides limit checks.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
