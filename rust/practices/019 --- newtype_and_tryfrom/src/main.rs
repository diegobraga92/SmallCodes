//! A validated `Email` newtype: parse once at the boundary, carry the proof.
//!
//! The type is the argument. `fn send(to: &Email)` cannot be called with an
//! unvalidated string, so every function below the boundary skips the "did anyone
//! check this?" question -- which is the whole point of a newtype.

use std::fmt;

/// A syntactically plausible email address.
///
/// The field is private, there is no `From<&str>`, and there is no public
/// constructor: the only way to obtain one is [`Email::try_from`]. Every function
/// taking `&Email` can therefore assume the `@` and the dot are present without
/// re-checking.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Email(String);

impl Email {
    /// The address as stored, already trimmed.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Email {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // why: `Display` because an email is written to logs, headers and error
        // messages constantly; without it every caller would write
        // `email.as_str()` and one of them would eventually write `{:?}`.
        f.write_str(&self.0)
    }
}

/// Why parsing failed. Each variant names a *different* thing to fix.
#[derive(Debug, PartialEq, Eq)]
pub enum EmailError {
    /// Empty or whitespace-only input.
    Empty,
    /// No `@` at all.
    MissingAt,
    /// An `@` with nothing before it (`@example.com`).
    EmptyLocal,
    /// Nothing after the `@`, or no dot in the domain (`a@b`).
    MissingDomain,
}

impl fmt::Display for EmailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("email cannot be empty"),
            Self::MissingAt => f.write_str("email missing @"),
            Self::EmptyLocal => f.write_str("email has no local part before @"),
            Self::MissingDomain => f.write_str("email missing or dotless domain"),
        }
    }
}

impl std::error::Error for EmailError {}

impl TryFrom<&str> for Email {
    type Error = EmailError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        // why: trim once and store the trimmed value. The original checked
        // `value.trim().is_empty()` but stored `value`, so `" a@b.com"` kept its
        // space -- and then compared unequal to a freshly parsed copy of the same
        // address, which is exactly the bug a newtype exists to prevent.
        let value = value.trim();
        if value.is_empty() {
            return Err(EmailError::Empty);
        }

        let (local, domain) = value.split_once('@').ok_or(EmailError::MissingAt)?;
        if local.is_empty() {
            return Err(EmailError::EmptyLocal);
        }

        // why: "domain contains a dot" is a *plausibility* check, not a validity
        // one -- `a@b.c` passes and `a@localhost` does not. RFC 5322 needs a real
        // parser, and even then the only definitive check is sending mail, so the
        // honest thing is a cheap filter plus this comment.
        if domain.is_empty() || !domain.contains('.') {
            return Err(EmailError::MissingDomain);
        }

        Ok(Self(value.to_owned()))
    }
}

impl TryFrom<String> for Email {
    type Error = EmailError;

    /// Delegates to the `&str` implementation. Present for API symmetry: a caller
    /// holding an owned `String` should not have to write `try_from(s.as_str())`.
    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::try_from(value.as_str())
    }
}

fn main() {
    for input in ["john@doe.com", "  spaced@doe.com  ", "@doe.com", "johndoe.com"] {
        match Email::try_from(input) {
            Ok(email) => println!("{input:>22?} -> ok: {email}"),
            Err(error) => println!("{input:>22?} -> {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Email, EmailError};

    #[test]
    fn a_valid_address_is_accepted_and_round_trips() {
        let email = Email::try_from("john@doe.com").unwrap();
        assert_eq!(email.as_str(), "john@doe.com");
        assert_eq!(email.to_string(), "john@doe.com");
    }

    #[test]
    fn surrounding_whitespace_is_trimmed_before_storing() {
        let email = Email::try_from("  john@doe.com\t").unwrap();
        assert_eq!(email.as_str(), "john@doe.com");
        assert_eq!(email, Email::try_from("john@doe.com").unwrap());
    }

    #[test]
    fn empty_input_is_rejected() {
        assert_eq!(Email::try_from("").unwrap_err(), EmailError::Empty);
        assert_eq!(Email::try_from("   \n").unwrap_err(), EmailError::Empty);
    }

    #[test]
    fn a_missing_at_sign_is_reported_as_such() {
        assert_eq!(Email::try_from("johndoe.com").unwrap_err(), EmailError::MissingAt);
    }

    #[test]
    fn an_empty_local_part_has_its_own_variant() {
        // The original reused `MissingAt` here, which sends the reader looking for
        // a missing `@` in a string that has one.
        assert_eq!(Email::try_from("@doe.com").unwrap_err(), EmailError::EmptyLocal);
    }

    #[test]
    fn a_dotless_domain_is_rejected() {
        assert_eq!(Email::try_from("john@doe").unwrap_err(), EmailError::MissingDomain);
        assert_eq!(Email::try_from("john@").unwrap_err(), EmailError::MissingDomain);
    }

    #[test]
    fn a_second_at_sign_is_accepted_and_that_is_a_known_limit() {
        // `split_once` puts everything after the first `@` into the domain, so
        // `a@b@c.com` passes. Rejecting it needs `domain.contains('@')` -- cheap,
        // and a deliberate omission here because the README lists it as a
        // follow-up rather than pretending the check is complete.
        assert!(Email::try_from("a@b@c.com").is_ok());
    }

    #[test]
    fn owned_strings_can_be_converted_too() {
        let email = Email::try_from(String::from("a@b.co")).unwrap();
        assert_eq!(email.as_str(), "a@b.co");
    }
}
