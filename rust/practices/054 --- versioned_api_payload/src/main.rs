//! Demo: three wire versions of the same user, upgraded to one struct.

use std::collections::BTreeMap;

use versioned_api_payload::{Wire, upgrade};

fn payload(pairs: &[(&str, &str)]) -> Wire {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect::<BTreeMap<_, _>>()
}

fn main() {
    let payloads = [
        (
            "v1 client",
            payload(&[
                ("version", "1"),
                ("id", "7"),
                ("name", "Ana Silva"),
                ("active", "true"),
            ]),
        ),
        (
            "v2 client",
            payload(&[
                ("version", "2"),
                ("id", "8"),
                ("name", "Bo Chen"),
                ("active", "1"),
            ]),
        ),
        (
            "v3 client",
            payload(&[
                ("version", "3"),
                ("id", "9"),
                ("first", "Gil"),
                ("last", "Pires"),
                ("email", "gil@example.com"),
                ("active", "yes"),
            ]),
        ),
        ("unknown", payload(&[("version", "9"), ("id", "10")])),
        ("no version", payload(&[("id", "11"), ("name", "Nobody")])),
    ];

    for (label, wire) in payloads {
        match upgrade(&wire) {
            Ok(payload) => println!("{label:<12} -> {payload:?}"),
            Err(error) => println!(
                "{label:<12} -> rejected: {error:?} (field {:?})",
                error.field()
            ),
        }
    }
}
