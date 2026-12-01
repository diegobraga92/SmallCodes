# 046 · Versioned API payload handling

Three wire schemas, one struct. The server upgrades on the way in through a chain of small steps (v1 → v2 → v3), so
every handler is written against the current schema and version drift stays in one place.

## Problem

- The wire payload is a string map with a mandatory `version` field.
- `upgrade(&Wire) -> Result<PayloadV3, VersionError>` accepts v1, v2 and v3 and returns the current struct.
- A payload without `version` is `MissingVersion`; an unknown number is `UnknownVersion(n)`.
- A required-but-absent field is `MissingField`; a present-but-unparseable field is `InvalidValue { field, reason }`.
- v2 → v3 splits `name` on the **last** space and defaults `email` to empty (which v3 validation then rejects).

## Interface

```rust
pub type Wire = BTreeMap<String, String>;

pub struct PayloadV1 { pub id: String, pub name: String, pub active: String }
pub struct PayloadV2 { pub id: u64, pub name: String, pub active: bool }
pub struct PayloadV3 { pub id: u64, pub first: String, pub last: String, pub email: String, pub active: bool }

pub enum VersionError {
    MissingVersion,
    UnknownVersion(u32),
    MissingField(String),
    InvalidValue { field: String, reason: String },
}
impl VersionError { pub fn field(&self) -> Option<&str>; }

pub fn parse_v1(&Wire) -> Result<PayloadV1, VersionError>;
pub fn parse_v2(&Wire) -> Result<PayloadV2, VersionError>;
pub fn parse_v3(&Wire) -> Result<PayloadV3, VersionError>;
pub fn v1_to_v2(PayloadV1) -> Result<PayloadV2, VersionError>;
pub fn v2_to_v3(PayloadV2) -> PayloadV3;
pub fn upgrade(&Wire) -> Result<PayloadV3, VersionError>;
```

## Why this design

1. **Upcasting is the direction that can be automated.** Every payload is upgraded to the current schema at the
   boundary, so the handler sees one type. Downgrading (a v4 client against a v1 server) loses fields and is a
   product decision; a server that silently drops data is worse than one that returns 426 Upgrade Required.
2. **One step per version, each independently testable.** `v1_to_v2` types the strings, `v2_to_v3` splits the name.
   A chain of `Fn(PayloadVn) -> PayloadVn+1` steps means adding v4 is a new function plus a new arm, and the tests for
   old clients keep passing unchanged — which is the property that makes version migrations survivable.
3. **`MissingField` and `InvalidValue` are separate variants.** They map to different HTTP statuses (422 vs 400 in
   most APIs), they need different client fixes, and `field()` gives the response body its `"field": "email"` without
   the caller parsing a message string. A single `BadPayload(String)` forces every consumer to match on prose.
4. **Defaults are documented and then validated, not invented.** v1 and v2 have no `email`, so the upcast sets `""`
   and v3's validation rejects it with `field: "email"`. Fabricating `unknown@example.com` would write junk into the
   database and hide the fact that the client is three versions behind.
5. **`rsplit_once(' ')` for the name split.** "Ana Maria Silva" must be `first = "Ana Maria"`, `last = "Silva"`. The
   obvious `split_once(' ')` gives `last = "Maria Silva"`, which is wrong for every compound given name — a bug that
   only shows up with real names, in production, in a country you did not test with.
6. **A missing `version` is an error, not "assume v1".** Guessing means a v3 payload missing its `version` field gets
   parsed as v1: `first`/`last` vanish, `name` is missing, and the client sees a confusing "missing field name"
   instead of "you forgot the version". `MissingVersion` names the real problem.
7. **A `BTreeMap<String, String>` for the wire.** JSON would add a dependency and a parser to an item about
   versioning; the schema questions are identical either way, and the map keeps the *transformations* — which is what
   the item is teaching — in plain sight. The `Wire` alias means swapping in `serde_json::Value` later is one file.

## Complexity

| operation | time | space |
|---|---|---|
| `upgrade` from v3 | O(f) field lookups, f = fields in the payload | O(1) |
| `upgrade` from v1 | O(f) — two transformation steps | O(1) |
| adding version n+1 | one function, one arm, one test | — |

Every step is O(fields), so the chain is O(versions × fields) — with three versions that is a handful of hash lookups
per request, which never appears in a profile next to the database call it precedes.

## What breaks

| break | symptom | pinned by |
|---|---|---|
| A `match version` inside every handler | n handlers × m versions of duplication, and one is always missed | the upcast chain |
| Missing `version` defaulted to 1 | a malformed v3 payload parses as v1 and fails confusingly | `an_unknown_version_and_a_missing_version_are_distinguished` |
| `MissingField` and `InvalidValue` collapsed | every client error becomes "bad payload", and support cannot triage | `a_missing_field_is_not_an_invalid_value` |
| Inventing a default email | junk written to the database, and the version drift stays invisible | `an_empty_email_fails_v3_validation_with_the_field_named` |
| `split_once(' ')` on the name | "Ana Maria Silva" → last = "Maria Silva" | `a_v2_payload_gains_the_split_name` |
| Splitting the name in the v1 step | two places own the transform; they drift apart | the design: one step per version |
| Parsing without `field()` | the client gets a 400 with no idea which field | `error.field()` assertions |
| Silently ignoring unknown fields | a typo (`emial`) becomes a missing field, two layers away | `parse_v3` requires each field explicitly |

## Follow-ups

- **`serde` with `#[serde(untagged)]` or an enum on `version`**: the real-world version, where the parser does the
  dispatch. Keep the `v1_to_v2`/`v2_to_v3` functions — they are the part that carries the business rules.
- **Downgrade for old clients**, with an explicit `Lossy` marker on any field that survives: `email` cannot be
  downgraded to v2 and must be a documented loss rather than a silent one.
- **Contract tests**: a snapshot of every supported payload per version, run in CI, so removing a version is a
  deliberate change to a fixture instead of a 400 discovered by a customer.

## Drills

**S06 · Trait objects, generics and versioned APIs.** Exercise: add `PayloadV4` with a `full_name` field that v3
derives, then find how much of `upgrade` had to change (one function, one arm). Then make `upgrade` generic over a
`Schema` trait with an associated `Output`, and argue for or against it: the generic version moves the version
dispatch into the type system but cannot handle a wire payload whose version is a runtime value.

## Provenance

No seed snippet, `action = new`: the manifest reserves no source file for this row. The C++ counterpart of this
number hand-rolls the same upcast chain with `std::variant`; this version shows the error taxonomy that makes the
chain usable in an API. Written for this item: the `Wire` alias, the four error variants with `field()`, the
`rsplit_once` name split, and the ten tests.

Contract: `src/lib.rs` + tests + this file (see `docs/ARTEFACT.md`).
