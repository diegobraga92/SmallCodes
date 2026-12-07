//! Turning invalid states into unrepresentable ones. A validated `Email` newtype
//! built with [`TryFrom`], error enums derived with [`thiserror`] so `Display`
//! and `Error` come for free, an `AppError` that composes via `#[from]`, an
//! `anyhow` boundary for application code, and a typestate `Account` whose methods
//! only exist in the right state.

use std::marker::PhantomData;

use anyhow::Context;
use thiserror::Error;

/// A validation failure for [`Email`].
#[derive(Debug, Error, PartialEq, Eq)]
pub enum EmailError {
    #[error("email is empty")]
    Empty,
    #[error("email is missing '@'")]
    MissingAt,
    #[error("email is missing a domain")]
    MissingDomain,
}

/// A string that is guaranteed to look like `local@domain`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Email(String);

impl Email {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for Email {
    type Error = EmailError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        let value = value.trim();
        if value.is_empty() {
            return Err(EmailError::Empty);
        }
        let (local, domain) = value.split_once('@').ok_or(EmailError::MissingAt)?;
        if local.is_empty() || domain.is_empty() {
            return Err(EmailError::MissingDomain);
        }
        Ok(Email(value.to_string()))
    }
}

/// Application-level error composing several failure sources via `#[from]`, so
/// `?` converts at the call site.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("invalid email: {0}")]
    Email(#[from] EmailError),
    #[error("too many recipients: {0}")]
    TooMany(usize),
}

/// Parse a `;`-separated recipient list, rejecting more than `limit` addresses.
pub fn parse_recipients(raw: &str, limit: usize) -> Result<Vec<Email>, AppError> {
    let parts: Vec<&str> = raw
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if parts.len() > limit {
        return Err(AppError::TooMany(parts.len()));
    }
    let emails = parts.into_iter().map(Email::try_from).collect::<Result<Vec<_>, _>>()?;
    Ok(emails)
}

/// Application boundary: return the validated addresses as owned strings, adding
/// context so a failure is traceable once it reaches `main`.
pub fn load_accounts(raw: &str, limit: usize) -> anyhow::Result<Vec<String>> {
    let emails = parse_recipients(raw, limit).with_context(|| "parsing recipient list")?;
    Ok(emails.into_iter().map(|e| e.as_str().to_string()).collect())
}

/// Typestate markers: only a [`Verified`] account may be used to send.
pub struct Unverified;
pub struct Verified;

pub struct Account<State> {
    pub email: Email,
    state: PhantomData<State>,
}

impl Account<Unverified> {
    pub fn new(email: Email) -> Self {
        Account {
            email,
            state: PhantomData,
        }
    }

    /// The only way to reach the `Verified` state.
    pub fn verify(self, token: &str) -> Account<Verified> {
        assert_eq!(token, "ok", "demo verification token must be \"ok\"");
        Account {
            email: self.email,
            state: PhantomData,
        }
    }
}

impl Account<Verified> {
    /// Only exists on verified accounts, so "send before verify" is a compile
    /// error rather than a runtime check.
    pub fn send(&self, body: &str) -> String {
        format!("to {}: {body}", self.email.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newtype_rejects_bad_emails() {
        assert_eq!(Email::try_from("").unwrap_err(), EmailError::Empty);
        assert_eq!(Email::try_from("nope").unwrap_err(), EmailError::MissingAt);
        assert_eq!(Email::try_from("a@").unwrap_err(), EmailError::MissingDomain);
        assert_eq!(Email::try_from("a@b.com").unwrap().as_str(), "a@b.com");
    }

    #[test]
    fn thiserror_generates_display() {
        let err = Email::try_from("nope").unwrap_err();
        assert_eq!(err.to_string(), "email is missing '@'");
        let app = AppError::from(err);
        assert_eq!(app.to_string(), "invalid email: email is missing '@'");
    }

    #[test]
    fn recipients_compose_errors() {
        let good = parse_recipients("a@b.com; c@d.org", 5).unwrap();
        assert_eq!(good.len(), 2);
        assert!(matches!(
            parse_recipients("a@b;c@d;e@f", 2).unwrap_err(),
            AppError::TooMany(3)
        ));
        assert!(matches!(
            parse_recipients("bogus", 5).unwrap_err(),
            AppError::Email(EmailError::MissingAt)
        ));
    }

    #[test]
    fn anyhow_wraps_and_adds_context() {
        assert_eq!(
            load_accounts("x@y.z", 5).unwrap(),
            vec!["x@y.z".to_string()]
        );
        let err = load_accounts("bad", 5).unwrap_err();
        assert_eq!(err.to_string(), "parsing recipient list");
        assert!(format!("{err:#}").contains("invalid email"));
    }

    #[test]
    fn typestate_gates_sending() {
        let email = Email::try_from("x@y.z").unwrap();
        let account = Account::new(email).verify("ok");
        assert_eq!(account.send("hi"), "to x@y.z: hi");
    }
}
