//! Versioned payloads: one wire shape, three schema versions, and an explicit upcast chain.
//!
//! * **Versioning is a parsing problem, not a `match` in every handler.** A payload arrives as a string map with a
//!   `version` field. `upgrade()` walks it to the latest version through a chain of small, individually testable
//!   transformations (v1 → v2 → v3), so a handler only ever sees `PayloadV3`, and adding v4 means one new step plus
//!   one test rather than a hunt for `if version == 2` across the codebase.
//! * **Upcasting, not downgrading.** A v1 client can talk to a v4 server because the server upgrades on the way in; a
//!   v4 client talking to a v1 server needs a downgrade, which loses fields and is a product decision rather than a
//!   parsing one. This item implements the direction that is safe to automate.
//! * **Missing field ≠ wrong field.** `MissingField("email")` and `InvalidValue { field: "email", .. }` are different
//!   errors with different statuses (422 vs 400 in most APIs) and different fixes. Collapsing them into "bad payload"
//!   is what turns an integration into a week of debugging.
//! * **Defaults are documented, not invented.** v2 has no `email`, so v2 → v3 sets it to the empty string and v3
//!   *validation* then rejects it, naming the field. The alternative — defaulting to `unknown@example.com` — writes
//!   junk into the database, which is worse than a 422.
//! * **The version field is mandatory on the wire.** A payload with no `version` could be any of the three schemas,
//!   and guessing is how a v1 `name` gets parsed as a v3 `first`. Hence `MissingVersion` as its own variant.
//! * **The wire format is a string map, deliberately.** JSON (or protobuf) would add a dependency and a parser to an
//!   item about *versioning*; the schema questions are identical either way, and a `BTreeMap<String, String>` keeps
//!   them visible instead of hiding them behind `#[serde(flatten)]`.

use std::collections::BTreeMap;

/// The raw payload as it arrived: field name → string value.
pub type Wire = BTreeMap<String, String>;

/// The current schema. Handlers are written against this and nothing else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayloadV3 {
    pub id: u64,
    pub first: String,
    pub last: String,
    pub email: String,
    pub active: bool,
}

/// v2: `name` was still one field, and there was no `email`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayloadV2 {
    pub id: u64,
    pub name: String,
    pub active: bool,
}

/// v1: everything was a string, including the id and the flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PayloadV1 {
    pub id: String,
    pub name: String,
    pub active: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionError {
    /// No `version` field at all.
    MissingVersion,
    /// A version this server does not know how to read.
    UnknownVersion(u32),
    /// A field the schema requires is absent.
    MissingField(String),
    /// A field is present but not parseable by its schema.
    InvalidValue { field: String, reason: String },
}

impl VersionError {
    /// The field the error is about, for an error response body.
    pub fn field(&self) -> Option<&str> {
        match self {
            VersionError::MissingField(field) => Some(field),
            VersionError::InvalidValue { field, .. } => Some(field),
            _ => None,
        }
    }
}

fn required<'a>(wire: &'a Wire, field: &str) -> Result<&'a str, VersionError> {
    wire.get(field)
        .map(String::as_str)
        .ok_or_else(|| VersionError::MissingField(field.to_owned()))
}

fn parse_number(field: &str, raw: &str) -> Result<u64, VersionError> {
    raw.trim()
        .parse::<u64>()
        .map_err(|error| VersionError::InvalidValue {
            field: field.to_owned(),
            reason: error.to_string(),
        })
}

fn parse_flag(field: &str, raw: &str) -> Result<bool, VersionError> {
    match raw.trim() {
        "true" | "1" | "yes" => Ok(true),
        "false" | "0" | "no" => Ok(false),
        other => Err(VersionError::InvalidValue {
            field: field.to_owned(),
            reason: format!("expected a boolean, got {other:?}"),
        }),
    }
}

/// Reads a v1 payload. The `version` field is ignored here: `upgrade` has already checked it.
pub fn parse_v1(wire: &Wire) -> Result<PayloadV1, VersionError> {
    Ok(PayloadV1 {
        id: required(wire, "id")?.to_owned(),
        name: required(wire, "name")?.to_owned(),
        active: required(wire, "active")?.to_owned(),
    })
}

pub fn parse_v2(wire: &Wire) -> Result<PayloadV2, VersionError> {
    Ok(PayloadV2 {
        id: parse_number("id", required(wire, "id")?)?,
        name: required(wire, "name")?.to_owned(),
        active: parse_flag("active", required(wire, "active")?)?,
    })
}

pub fn parse_v3(wire: &Wire) -> Result<PayloadV3, VersionError> {
    let email = required(wire, "email")?.trim().to_owned();
    if email.is_empty() {
        return Err(VersionError::InvalidValue {
            field: String::from("email"),
            reason: String::from("v3 requires a non-empty email"),
        });
    }
    Ok(PayloadV3 {
        id: parse_number("id", required(wire, "id")?)?,
        first: required(wire, "first")?.to_owned(),
        last: required(wire, "last")?.to_owned(),
        email,
        active: parse_flag("active", required(wire, "active")?)?,
    })
}

/// v1 → v2: strings become typed values. A v1 `name` is one field already, so nothing is split here.
pub fn v1_to_v2(v1: PayloadV1) -> Result<PayloadV2, VersionError> {
    Ok(PayloadV2 {
        id: parse_number("id", &v1.id)?,
        name: v1.name,
        active: parse_flag("active", &v1.active)?,
    })
}

/// v2 → v3: `name` is split into `first`/`last`, and `email` defaults to empty (which v3 validation then rejects).
///
/// `why` the split is on the *last* space: "Ana Maria Silva" must give first="Ana Maria", last="Silva". Splitting on
/// the first space gives last="Maria Silva", which is wrong for every three-part name.
pub fn v2_to_v3(v2: PayloadV2) -> PayloadV3 {
    let (first, last) = match v2.name.rsplit_once(' ') {
        Some((first, last)) => (first.to_owned(), last.to_owned()),
        None => (v2.name, String::new()),
    };
    PayloadV3 {
        id: v2.id,
        first,
        last,
        email: String::new(),
        active: v2.active,
    }
}

/// Upgrades any known payload to the current schema.
pub fn upgrade(wire: &Wire) -> Result<PayloadV3, VersionError> {
    let version = match wire.get("version") {
        None => return Err(VersionError::MissingVersion),
        Some(raw) => parse_number("version", raw)?,
    };
    match version {
        1 => v1_to_v2(parse_v1(wire)?).map(v2_to_v3),
        2 => Ok(v2_to_v3(parse_v2(wire)?)),
        3 => parse_v3(wire),
        other => Err(VersionError::UnknownVersion(other as u32)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire(pairs: &[(&str, &str)]) -> Wire {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    fn v1_wire() -> Wire {
        // v1 sends everything as strings, including the id and the flag.
        wire(&[
            ("version", "1"),
            ("id", "7"),
            ("name", "Ana Silva"),
            ("active", "true"),
        ])
    }

    #[test]
    fn a_v1_payload_is_upcast_to_the_current_schema() {
        let payload = upgrade(&v1_wire()).expect("v1 is supported");
        assert_eq!(payload.id, 7);
        assert_eq!(payload.first, "Ana");
        assert_eq!(payload.last, "Silva");
        assert_eq!(
            payload.email, "",
            "v1 has no email: the default is empty, not invented"
        );
        assert!(payload.active);
    }

    #[test]
    fn a_v2_payload_gains_the_split_name() {
        let payload = upgrade(&wire(&[
            ("version", "2"),
            ("id", "9"),
            ("name", "Ana Maria Silva"),
            ("active", "0"),
        ]))
        .expect("v2 is supported");
        assert_eq!(payload.first, "Ana Maria", "split on the last space");
        assert_eq!(payload.last, "Silva");
        assert!(!payload.active, "v2 sends typed values");
    }

    #[test]
    fn a_v3_payload_passes_through_untouched() {
        let original = wire(&[
            ("version", "3"),
            ("id", "3"),
            ("first", "Gil"),
            ("last", "Pires"),
            ("email", "gil@example.com"),
            ("active", "yes"),
        ]);
        let payload = upgrade(&original).expect("v3 is current");
        assert_eq!(payload.email, "gil@example.com");
        assert_eq!(payload.first, "Gil");
        assert!(payload.active);
    }

    #[test]
    fn a_name_without_a_space_becomes_a_last_name_of_empty() {
        let payload = upgrade(&wire(&[
            ("version", "2"),
            ("id", "1"),
            ("name", "Cher"),
            ("active", "true"),
        ]))
        .expect("parses");
        assert_eq!(
            (payload.first.as_str(), payload.last.as_str()),
            ("Cher", "")
        );
    }

    #[test]
    fn an_empty_email_fails_v3_validation_with_the_field_named() {
        let error = upgrade(&wire(&[
            ("version", "3"),
            ("id", "3"),
            ("first", "Gil"),
            ("last", "Pires"),
            ("email", "   "),
            ("active", "true"),
        ]))
        .expect_err("a v3 payload must have an email");
        assert_eq!(error.field(), Some("email"));
        assert!(matches!(error, VersionError::InvalidValue { .. }));
    }

    #[test]
    fn a_missing_field_is_not_an_invalid_value() {
        let error = upgrade(&wire(&[("version", "2"), ("id", "1"), ("active", "true")]))
            .expect_err("no name");
        assert_eq!(error, VersionError::MissingField(String::from("name")));
        assert_eq!(error.field(), Some("name"));
    }

    #[test]
    fn a_bad_number_is_an_invalid_value_naming_the_field() {
        let error = upgrade(&wire(&[
            ("version", "2"),
            ("id", "seven"),
            ("name", "Ana Silva"),
            ("active", "true"),
        ]))
        .expect_err("id must be a number");
        match &error {
            VersionError::InvalidValue { field, .. } => assert_eq!(field, "id"),
            other => panic!("expected InvalidValue, got {other:?}"),
        }
    }

    #[test]
    fn an_unknown_version_and_a_missing_version_are_distinguished() {
        let unknown = upgrade(&wire(&[("version", "9"), ("id", "1")])).expect_err("no such schema");
        assert_eq!(unknown, VersionError::UnknownVersion(9));
        assert_eq!(unknown.field(), None, "not a field problem");

        let missing =
            upgrade(&wire(&[("id", "1"), ("name", "Ana Silva")])).expect_err("no version");
        assert_eq!(missing, VersionError::MissingVersion);
    }

    #[test]
    fn a_bad_flag_is_reported_as_the_active_field() {
        let error = upgrade(&wire(&[
            ("version", "2"),
            ("id", "1"),
            ("name", "Ana Silva"),
            ("active", "maybe"),
        ]))
        .expect_err("not a boolean");
        assert_eq!(error.field(), Some("active"));
    }

    #[test]
    fn every_version_reaches_the_same_struct() {
        // The point of the upcast chain: three wire shapes, one handler type.
        let payloads = [
            upgrade(&v1_wire()),
            upgrade(&wire(&[
                ("version", "2"),
                ("id", "7"),
                ("name", "Ana Silva"),
                ("active", "true"),
            ])),
        ];
        for payload in payloads {
            let payload = payload.expect("both upcast");
            assert_eq!(
                payload,
                PayloadV3 {
                    id: 7,
                    first: String::from("Ana"),
                    last: String::from("Silva"),
                    email: String::new(),
                    active: true,
                }
            );
        }
    }
}
