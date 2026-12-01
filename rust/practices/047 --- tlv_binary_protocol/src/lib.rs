//! A TLV (tag, length, value) binary protocol, written the way a wire format has to be
//! written: every length checked before it is used, every truncation rejected, and the
//! error type carrying the numbers that make a failure reportable.
//!
//! The frame is a fixed header and a body of fields:
//!
//! ```text
//! frame := magic version body_len body
//!   magic    := "TLV1"                 4 bytes
//!   version  := u8                     1 byte, must be 1
//!   body_len := u32 little-endian      4 bytes, exactly the body's length
//!   body     := field*
//! field := tag u16_len payload
//!   tag      := u8
//!   u16_len  := u16 little-endian, the payload's length
//! ```
//!
//! * **Little-endian by decree, and a test proves it.** A wire format that inherits the
//!   host's byte order is a format that breaks between an x86 box and an ARM one, and the
//!   failure is a wrong number rather than an error. `wire_bytes_are_little_endian` reads
//!   the frame byte by byte.
//! * **`body_len` must match the buffer exactly, not "at most".** A parser that tolerates
//!   trailing bytes is a parser that cannot tell a complete frame from a prefix of a
//!   larger one -- which is precisely the confusion length-prefixed framing (item 049)
//!   has to avoid. Extra bytes are `TrailingBytes`, a distinct error.
//! * **Unknown tags are kept and skipped, never fatal.** A reader that rejects an unknown
//!   tag makes every protocol extension a coordinated release across every client; one
//!   that keeps it lets a newer writer talk to an older reader. `find` sees the tag.
//! * **Last duplicate wins, and that rule is documented.** Two fields with one tag is
//!   ambiguous; the alternatives are "error" (breaks writers that append overrides) and
//!   "last wins" (what every key-value format does). The test pins the choice.
//! * **Widths are checked by accessor, not by the caller.** `expect_u64` refuses a 4-byte
//!   field instead of padding it: silently widening a value is how a 32-bit field becomes
//!   a plausible 64-bit one.
//! * **Limits are part of the type.** `Limits` bounds the frame, one field, and the field
//!   count, and every one of them is enforced *before* the allocation or the slice that
//!   would have used it. A protocol without limits is a denial-of-service with a spec.

use std::fmt;

/// The four ASCII bytes every frame starts with.
pub const MAGIC: [u8; 4] = *b"TLV1";
/// The only version this build writes, and the only one it accepts.
pub const VERSION: u8 = 1;
/// magic + version + body_len
pub const HEADER_BYTES: usize = 9;
/// tag + u16 length
pub const FIELD_HEADER_BYTES: usize = 3;

/// Everything a frame is not allowed to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub max_frame_bytes: usize,
    pub max_field_bytes: usize,
    pub max_fields: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_frame_bytes: 64 * 1024,
            max_field_bytes: 16 * 1024,
            max_fields: 64,
        }
    }
}

/// Every way a frame can be wrong, with the numbers needed to report it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TlvError {
    Truncated {
        needed: usize,
        available: usize,
    },
    BadMagic,
    UnsupportedVersion(u8),
    FrameTooLarge {
        len: usize,
        limit: usize,
    },
    FieldTooLarge {
        tag: u8,
        len: usize,
        limit: usize,
    },
    TooManyFields {
        limit: usize,
    },
    TrailingBytes {
        declared: usize,
        actual: usize,
    },
    MissingTag(u8),
    InvalidUtf8 {
        tag: u8,
    },
    WrongWidth {
        tag: u8,
        expected: usize,
        actual: usize,
    },
}

impl fmt::Display for TlvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Truncated { needed, available } => {
                write!(f, "truncated: needed {needed} bytes, had {available}")
            }
            Self::BadMagic => write!(f, "bad magic: expected TLV1"),
            Self::UnsupportedVersion(version) => {
                write!(f, "unsupported version {version}, expected {VERSION}")
            }
            Self::FrameTooLarge { len, limit } => {
                write!(f, "frame of {len} bytes exceeds the limit of {limit}")
            }
            Self::FieldTooLarge { tag, len, limit } => {
                write!(
                    f,
                    "field {tag} holds {len} bytes, over the limit of {limit}"
                )
            }
            Self::TooManyFields { limit } => write!(f, "more than {limit} fields"),
            Self::TrailingBytes { declared, actual } => {
                write!(f, "body_len says {declared}, the frame has {actual}")
            }
            Self::MissingTag(tag) => write!(f, "no field with tag {tag}"),
            Self::InvalidUtf8 { tag } => write!(f, "tag {tag} is not valid UTF-8"),
            Self::WrongWidth {
                tag,
                expected,
                actual,
            } => write!(f, "tag {tag} holds {actual} bytes, expected {expected}"),
        }
    }
}

impl std::error::Error for TlvError {}

/// Builds a frame field by field. Every `put_*` returns a `Result` because a limit can be
/// hit at any of them, and a writer that cannot fail is a writer that silently truncates.
#[derive(Debug, Clone)]
pub struct Writer {
    body: Vec<u8>,
    fields: usize,
    limits: Limits,
}

impl Default for Writer {
    fn default() -> Self {
        Self::new()
    }
}

impl Writer {
    pub fn new() -> Self {
        Self::with_limits(Limits::default())
    }

    pub fn with_limits(limits: Limits) -> Self {
        Self {
            body: Vec::new(),
            fields: 0,
            limits,
        }
    }

    /// Appends one field. `payload` is copied, and the length is checked before the copy.
    pub fn put_bytes(&mut self, tag: u8, payload: &[u8]) -> Result<(), TlvError> {
        if payload.len() > self.limits.max_field_bytes {
            return Err(TlvError::FieldTooLarge {
                tag,
                len: payload.len(),
                limit: self.limits.max_field_bytes,
            });
        }
        if self.fields >= self.limits.max_fields {
            return Err(TlvError::TooManyFields {
                limit: self.limits.max_fields,
            });
        }
        let len = u16::try_from(payload.len()).map_err(|_| TlvError::FieldTooLarge {
            tag,
            len: payload.len(),
            limit: u16::MAX as usize,
        })?;
        self.body.push(tag);
        self.body.extend_from_slice(&len.to_le_bytes());
        self.body.extend_from_slice(payload);
        self.fields += 1;
        Ok(())
    }

    pub fn put_u8(&mut self, tag: u8, value: u8) -> Result<(), TlvError> {
        self.put_bytes(tag, &[value])
    }

    pub fn put_u16(&mut self, tag: u8, value: u16) -> Result<(), TlvError> {
        self.put_bytes(tag, &value.to_le_bytes())
    }

    pub fn put_u32(&mut self, tag: u8, value: u32) -> Result<(), TlvError> {
        self.put_bytes(tag, &value.to_le_bytes())
    }

    pub fn put_u64(&mut self, tag: u8, value: u64) -> Result<(), TlvError> {
        self.put_bytes(tag, &value.to_le_bytes())
    }

    pub fn put_str(&mut self, tag: u8, text: &str) -> Result<(), TlvError> {
        self.put_bytes(tag, text.as_bytes())
    }

    pub fn field_count(&self) -> usize {
        self.fields
    }

    /// Writes the header around the body. Consumes the writer: a frame is written once.
    pub fn finish(self) -> Result<Vec<u8>, TlvError> {
        let total = HEADER_BYTES + self.body.len();
        if total > self.limits.max_frame_bytes {
            return Err(TlvError::FrameTooLarge {
                len: total,
                limit: self.limits.max_frame_bytes,
            });
        }
        let mut frame = Vec::with_capacity(total);
        frame.extend_from_slice(&MAGIC);
        frame.push(VERSION);
        frame.extend_from_slice(
            &u32::try_from(self.body.len())
                .map_err(|_| TlvError::FrameTooLarge {
                    len: total,
                    limit: u32::MAX as usize,
                })?
                .to_le_bytes(),
        );
        frame.extend_from_slice(&self.body);
        Ok(frame)
    }
}

/// One decoded field: a tag and a borrowed slice of the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field<'a> {
    pub tag: u8,
    pub value: &'a [u8],
}

/// A validated view over a frame. Construction is the validation: if you have a `Reader`,
/// the magic, version, lengths, field count and limits have all already been checked.
#[derive(Debug, Clone)]
pub struct Reader<'a> {
    version: u8,
    fields: Vec<Field<'a>>,
    limits: Limits,
}

impl<'a> Reader<'a> {
    pub fn new(frame: &'a [u8]) -> Result<Self, TlvError> {
        Self::with_limits(frame, Limits::default())
    }

    /// Parses and validates the whole frame. Every length is compared against what is
    /// actually left before it is used, which is the only way this function may touch a slice.
    pub fn with_limits(frame: &'a [u8], limits: Limits) -> Result<Self, TlvError> {
        if frame.len() < HEADER_BYTES {
            return Err(TlvError::Truncated {
                needed: HEADER_BYTES,
                available: frame.len(),
            });
        }
        if frame[..4] != MAGIC {
            return Err(TlvError::BadMagic);
        }
        let version = frame[4];
        if version != VERSION {
            return Err(TlvError::UnsupportedVersion(version));
        }
        let declared = u32::from_le_bytes([frame[5], frame[6], frame[7], frame[8]]) as usize;
        let body = &frame[HEADER_BYTES..];
        if declared != body.len() {
            return Err(TlvError::TrailingBytes {
                declared,
                actual: body.len(),
            });
        }
        if frame.len() > limits.max_frame_bytes {
            return Err(TlvError::FrameTooLarge {
                len: frame.len(),
                limit: limits.max_frame_bytes,
            });
        }

        let mut fields = Vec::new();
        let mut offset = 0usize;
        while offset < body.len() {
            if body.len() - offset < FIELD_HEADER_BYTES {
                return Err(TlvError::Truncated {
                    needed: FIELD_HEADER_BYTES,
                    available: body.len() - offset,
                });
            }
            let tag = body[offset];
            let len = u16::from_le_bytes([body[offset + 1], body[offset + 2]]) as usize;
            if len > limits.max_field_bytes {
                return Err(TlvError::FieldTooLarge {
                    tag,
                    len,
                    limit: limits.max_field_bytes,
                });
            }
            if fields.len() >= limits.max_fields {
                return Err(TlvError::TooManyFields {
                    limit: limits.max_fields,
                });
            }
            let start = offset + FIELD_HEADER_BYTES;
            let end = start + len;
            if end > body.len() {
                return Err(TlvError::Truncated {
                    needed: len,
                    available: body.len() - start,
                });
            }
            fields.push(Field {
                tag,
                value: &body[start..end],
            });
            offset = end;
        }

        Ok(Self {
            version,
            fields,
            limits,
        })
    }

    pub fn version(&self) -> u8 {
        self.version
    }

    pub fn limits(&self) -> Limits {
        self.limits
    }

    pub fn field_count(&self) -> usize {
        self.fields.len()
    }

    pub fn fields(&self) -> &[Field<'a>] {
        &self.fields
    }

    /// The **last** field with `tag`, which is the documented duplicate rule. Unknown tags are
    /// ordinary fields here: `find(200)` works even though this build has no name for 200.
    pub fn find(&self, tag: u8) -> Option<&'a [u8]> {
        self.fields
            .iter()
            .rev()
            .find(|field| field.tag == tag)
            .map(|field| field.value)
    }

    fn expect(&self, tag: u8, width: usize) -> Result<&'a [u8], TlvError> {
        let value = self.find(tag).ok_or(TlvError::MissingTag(tag))?;
        if value.len() != width {
            return Err(TlvError::WrongWidth {
                tag,
                expected: width,
                actual: value.len(),
            });
        }
        Ok(value)
    }

    pub fn expect_u8(&self, tag: u8) -> Result<u8, TlvError> {
        Ok(self.expect(tag, 1)?[0])
    }

    pub fn expect_u16(&self, tag: u8) -> Result<u16, TlvError> {
        let bytes = self.expect(tag, 2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    pub fn expect_u32(&self, tag: u8) -> Result<u32, TlvError> {
        let bytes = self.expect(tag, 4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub fn expect_u64(&self, tag: u8) -> Result<u64, TlvError> {
        let bytes = self.expect(tag, 8)?;
        let mut array = [0u8; 8];
        array.copy_from_slice(bytes);
        Ok(u64::from_le_bytes(array))
    }

    /// A UTF-8 field. Invalid UTF-8 is a wrong *content* error, and it has its own variant so a
    /// caller can tell "not there" from "not text".
    pub fn expect_str(&self, tag: u8) -> Result<&'a str, TlvError> {
        let value = self.find(tag).ok_or(TlvError::MissingTag(tag))?;
        std::str::from_utf8(value).map_err(|_| TlvError::InvalidUtf8 { tag })
    }

    /// One line per field, for a log or a demo. Unknown tags print their number.
    pub fn describe(&self) -> String {
        self.fields
            .iter()
            .map(|field| format!("tag {} = {} byte(s)", field.tag, field.value.len()))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// The tags this build knows about. A u8, so 256 values with names for three of them.
pub mod tag {
    pub const DEVICE_ID: u8 = 1;
    pub const TIMESTAMP: u8 = 2;
    pub const LABEL: u8 = 3;
    pub const CALIBRATED: u8 = 4;
}

/// A decoded record: the protocol applied to something real, so the codec is not only round-trips.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    pub device_id: u32,
    pub timestamp: u64,
    pub label: String,
    pub calibrated: bool,
}

impl Reading {
    pub fn encode(&self) -> Result<Vec<u8>, TlvError> {
        let mut writer = Writer::new();
        writer.put_u32(tag::DEVICE_ID, self.device_id)?;
        writer.put_u64(tag::TIMESTAMP, self.timestamp)?;
        writer.put_str(tag::LABEL, &self.label)?;
        writer.put_u8(tag::CALIBRATED, u8::from(self.calibrated))?;
        writer.finish()
    }

    pub fn decode(frame: &[u8]) -> Result<Self, TlvError> {
        let reader = Reader::new(frame)?;
        Ok(Self {
            device_id: reader.expect_u32(tag::DEVICE_ID)?,
            timestamp: reader.expect_u64(tag::TIMESTAMP)?,
            label: reader.expect_str(tag::LABEL)?.to_owned(),
            calibrated: reader.expect_u8(tag::CALIBRATED)? != 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_frame() -> Vec<u8> {
        let mut writer = Writer::new();
        writer.put_u8(1, 0x7f).unwrap();
        writer.put_u16(2, 0xbeef).unwrap();
        writer.put_u32(3, 0xdead_beef).unwrap();
        writer.put_u64(4, 0x0123_4567_89ab_cdef).unwrap();
        writer.put_str(5, "hello, wire").unwrap();
        writer.put_bytes(6, b"raw").unwrap();
        writer.finish().unwrap()
    }

    #[test]
    fn scalars_round_trip_through_the_wire() {
        let frame = sample_frame();
        let reader = Reader::new(&frame).unwrap();

        assert_eq!(reader.version(), VERSION);
        assert_eq!(reader.field_count(), 6);
        assert_eq!(reader.expect_u8(1).unwrap(), 0x7f);
        assert_eq!(reader.expect_u16(2).unwrap(), 0xbeef);
        assert_eq!(reader.expect_u32(3).unwrap(), 0xdead_beef);
        assert_eq!(reader.expect_u64(4).unwrap(), 0x0123_4567_89ab_cdef);
        assert_eq!(reader.expect_str(5).unwrap(), "hello, wire");
        assert_eq!(reader.find(6).unwrap(), b"raw");
    }

    #[test]
    fn the_wire_is_little_endian() {
        let frame = sample_frame();
        assert_eq!(&frame[0..4], b"TLV1", "magic first");
        assert_eq!(frame[4], VERSION, "then the version byte");
        // 3 + 1 + 3 + 2 + 3 + 4 + 3 + 8 + 3 + 11 + 3 + 3 = 47 bytes of body
        assert_eq!(frame.len(), HEADER_BYTES + 47);

        let mut writer = Writer::new();
        writer.put_u32(7, 0x0102_0304).unwrap();
        let frame = writer.finish().unwrap();
        // header(9) + tag(1) + len(2) + payload(4)
        assert_eq!(&frame[12..], &[0x04, 0x03, 0x02, 0x01], "low byte first");
    }

    #[test]
    fn an_unknown_tag_is_kept_not_rejected() {
        let mut writer = Writer::new();
        writer.put_u32(tag::DEVICE_ID, 42).unwrap();
        writer.put_str(200, "from a newer writer").unwrap();
        writer.put_u64(tag::TIMESTAMP, 42).unwrap();
        let frame = writer.finish().unwrap();

        let reader = Reader::new(&frame).unwrap();
        assert_eq!(reader.field_count(), 3, "all three fields are in the list");
        assert_eq!(reader.expect_u32(tag::DEVICE_ID).unwrap(), 42);
        assert_eq!(
            reader.expect_u64(tag::TIMESTAMP).unwrap(),
            42,
            "a field after the unknown one still decodes"
        );
        assert_eq!(reader.find(200).unwrap(), b"from a newer writer");
    }

    #[test]
    fn a_duplicate_tag_resolves_to_the_last_one() {
        let mut writer = Writer::new();
        writer.put_u16(9, 1).unwrap();
        writer.put_u16(9, 2).unwrap();
        let frame = writer.finish().unwrap();

        let reader = Reader::new(&frame).unwrap();
        assert_eq!(reader.field_count(), 2, "both copies are kept");
        assert_eq!(
            reader.expect_u16(9).unwrap(),
            2,
            "the documented rule is last wins"
        );
    }

    #[test]
    fn every_truncation_is_rejected() {
        let frame = sample_frame();
        // Not "most prefixes": every single one. A parser that is safe by accident passes the
        // first few of these; one that is safe by construction passes all of them.
        for length in 0..frame.len() {
            let prefix = &frame[..length];
            assert!(
                Reader::new(prefix).is_err(),
                "a {length}-byte prefix of a valid frame must not parse"
            );
        }
        assert!(Reader::new(&frame).is_ok(), "the whole frame still parses");
    }

    #[test]
    fn a_length_that_disagrees_with_the_buffer_is_rejected() {
        let frame = sample_frame();

        let mut trailing = frame.clone();
        trailing.push(0);
        assert!(matches!(
            Reader::new(&trailing),
            Err(TlvError::TrailingBytes { .. })
        ));

        let mut short = frame.clone();
        short.truncate(frame.len() - 1);
        assert!(
            Reader::new(&short).is_err(),
            "a cut tail is not a shorter frame"
        );
    }

    #[test]
    fn a_bad_magic_or_version_is_named_precisely() {
        let mut frame = sample_frame();
        frame[0] = b'X';
        assert_eq!(Reader::new(&frame).unwrap_err(), TlvError::BadMagic);

        let mut frame = sample_frame();
        frame[4] = 2;
        assert_eq!(
            Reader::new(&frame).unwrap_err(),
            TlvError::UnsupportedVersion(2)
        );
    }

    #[test]
    fn a_missing_tag_and_a_wrong_width_are_different_errors() {
        let frame = sample_frame();
        let reader = Reader::new(&frame).unwrap();

        assert_eq!(reader.expect_u32(99), Err(TlvError::MissingTag(99)));
        assert_eq!(
            reader.expect_u64(3),
            Err(TlvError::WrongWidth {
                tag: 3,
                expected: 8,
                actual: 4
            }),
            "a 4-byte field is not a padded 8-byte one"
        );
    }

    #[test]
    fn limits_are_enforced_before_the_memory_is_used() {
        let limits = Limits {
            max_frame_bytes: 64,
            max_field_bytes: 8,
            max_fields: 2,
        };

        let mut writer = Writer::with_limits(limits);
        assert_eq!(
            writer.put_bytes(1, &[0u8; 9]),
            Err(TlvError::FieldTooLarge {
                tag: 1,
                len: 9,
                limit: 8
            })
        );
        writer.put_u64(2, 7).unwrap();
        writer.put_u64(3, 7).unwrap();
        assert_eq!(
            writer.put_u8(4, 1),
            Err(TlvError::TooManyFields { limit: 2 })
        );

        let small = Limits {
            max_frame_bytes: 16,
            ..Limits::default()
        };
        let mut writer = Writer::with_limits(small);
        for index in 0..5u8 {
            writer.put_u8(index, 0).unwrap();
        }
        assert!(matches!(
            writer.finish(),
            Err(TlvError::FrameTooLarge { .. })
        ));

        // The reader enforces the same limits on the way back in.
        let frame = sample_frame();
        assert!(matches!(
            Reader::with_limits(&frame, limits),
            Err(TlvError::FieldTooLarge { .. }) | Err(TlvError::TooManyFields { .. })
        ));
    }

    #[test]
    fn a_reading_round_trips_through_the_codec() {
        let reading = Reading {
            device_id: 7,
            timestamp: 1_700_000_000_000,
            label: "sensor-a".to_owned(),
            calibrated: true,
        };
        let frame = reading.encode().unwrap();
        assert_eq!(Reading::decode(&frame).unwrap(), reading);

        // And an unknown field from a newer writer does not stop the older reader.
        let mut writer = Writer::new();
        writer.put_u32(tag::DEVICE_ID, 7).unwrap();
        writer.put_u64(tag::TIMESTAMP, 1).unwrap();
        writer.put_str(tag::LABEL, "sensor-a").unwrap();
        writer.put_u8(tag::CALIBRATED, 0).unwrap();
        writer.put_str(250, "future").unwrap();
        let frame = writer.finish().unwrap();
        let decoded = Reading::decode(&frame).unwrap();
        assert_eq!(decoded.device_id, 7);
        assert!(!decoded.calibrated);
    }

    #[test]
    fn a_non_utf8_text_field_is_its_own_error() {
        let mut writer = Writer::new();
        writer.put_bytes(tag::LABEL, &[0xff, 0xfe]).unwrap();
        let frame = writer.finish().unwrap();
        let reader = Reader::new(&frame).unwrap();
        assert_eq!(
            reader.expect_str(tag::LABEL),
            Err(TlvError::InvalidUtf8 { tag: tag::LABEL })
        );
    }

    #[test]
    fn an_empty_body_is_a_valid_frame() {
        let frame = Writer::new().finish().unwrap();
        assert_eq!(frame.len(), HEADER_BYTES);
        let reader = Reader::new(&frame).unwrap();
        assert_eq!(reader.field_count(), 0);
        assert_eq!(reader.describe(), "");
    }
}
