//! Domain errors, application errors and source chains without external crates.

use std::error::Error;
use std::fmt;

#[derive(Debug, PartialEq, Eq)]
pub enum DomainError {
    InvalidEmail,
    NameTooLong,
}

impl fmt::Display for DomainError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidEmail => write!(out, "invalid email"),
            Self::NameTooLong => write!(out, "name is too long"),
        }
    }
}

impl Error for DomainError {}

#[derive(Debug)]
pub enum AppError {
    Domain(DomainError),
    Io(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(error) => write!(out, "validation: {error}"),
            Self::Io(message) => write!(out, "io: {message}"),
        }
    }
}

impl Error for AppError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Domain(error) => Some(error),
            Self::Io(_) => None,
        }
    }
}

impl From<DomainError> for AppError {
    fn from(error: DomainError) -> Self {
        Self::Domain(error)
    }
}

pub fn validate_email(email: &str) -> Result<(), DomainError> {
    if email.contains('@') && !email.starts_with('@') {
        Ok(())
    } else {
        Err(DomainError::InvalidEmail)
    }
}

pub fn validate_name(name: &str) -> Result<(), DomainError> {
    if name.chars().count() <= 20 {
        Ok(())
    } else {
        Err(DomainError::NameTooLong)
    }
}

pub fn validate_user(name: &str, email: &str) -> Result<(), AppError> {
    validate_name(name)?;
    validate_email(email)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn question_mark_converts_domain_errors() {
        let error = validate_user("ok", "bad").unwrap_err();
        assert!(matches!(error, AppError::Domain(DomainError::InvalidEmail)));
        assert!(error.source().is_some());
        assert!(error.to_string().contains("validation"));
    }

    #[test]
    fn validates_boundaries() {
        assert!(validate_name(&"a".repeat(20)).is_ok());
        assert_eq!(validate_name(&"a".repeat(21)), Err(DomainError::NameTooLong));
    }
}
