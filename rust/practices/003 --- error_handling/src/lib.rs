//! Turning invalid states into unrepresentable ones: a custom error type that
//! implements [`std::error::Error`], a validated newtype built with
//! [`TryFrom`], and a typestate `Account` whose methods only exist in the right
//! state. No dependencies — the standard library is enough.

use std::fmt;

/// A validation failure for [`Email`].
#[derive(Debug, PartialEq, Eq)]
pub enum EmailError {
    Empty,
    MissingAt,
    MissingDomain,
}

impl fmt::Display for EmailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            EmailError::Empty => "email is empty",
            EmailError::MissingAt => "email is missing '@'",
            EmailError::MissingDomain => "email is missing a domain",
        };
        f.write_str(msg)
    }
}

impl std::error::Error for EmailError {}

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

/// Application-level error wrapping several failure sources via `#[from]`-style
/// `From` impls, so `?` composes at the call site.
#[derive(Debug)]
pub enum AppError {
    Email(EmailError),
    TooMany(usize),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Email(e) => write!(f, "invalid email: {e}"),
            AppError::TooMany(n) => write!(f, "too many recipients: {n}"),
        }
    }
}

impl std::error::Error for AppError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AppError::Email(e) => Some(e),
            AppError::TooMany(_) => None,
        }
    }
}

impl From<EmailError> for AppError {
    fn from(e: EmailError) -> Self {
        AppError::Email(e)
    }
}

/// Parse a `;`-separated recipient list, rejecting more than `limit` addresses.
pub fn parse_recipients(raw: &str, limit: usize) -> Result<Vec<Email>, AppError> {
    let parts: Vec<&str> = raw.split(';').map(str::trim).filter(|s| !s.is_empty()).collect();
    if parts.len() > limit {
        return Err(AppError::TooMany(parts.len()));
    }
    let emails = parts.into_iter().map(Email::try_from).collect::<Result<Vec<_>, _>>()?;
    Ok(emails)
}

/// Typestate: only a [`Verified`] account may be used to send.
pub struct Unverified;
pub struct Verified;

pub struct Account<State> {
    pub email: Email,
    state: std::marker::PhantomData<State>,
}

impl Account<Unverified> {
    pub fn new(email: Email) -> Self {
        Account {
            email,
            state: std::marker::PhantomData,
        }
    }

    /// The only way to reach the `Verified` state.
    pub fn verify(self, token: &str) -> Account<Verified> {
        assert_eq!(token, "ok", "demo verification token must be \"ok\"");
        Account {
            email: self.email,
            state: std::marker::PhantomData,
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
