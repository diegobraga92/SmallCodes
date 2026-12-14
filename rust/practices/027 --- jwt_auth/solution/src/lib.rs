//! Minimal JWT issuing and verification around `jsonwebtoken`: HS256 tokens,
//! explicit expiry, and a small API that an HTTP layer can wrap later.

use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};

/// Claims embedded in a signed token. `exp` is a Unix timestamp in seconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub exp: usize,
}

/// Issues and verifies HS256 tokens with one shared secret.
#[derive(Clone)]
pub struct JwtConfig {
    secret: String,
}

impl JwtConfig {
    pub fn new(secret: &str) -> Self {
        JwtConfig {
            secret: secret.to_string(),
        }
    }

    /// Issue a token for `subject` that expires at `exp` (Unix seconds).
    pub fn issue(&self, subject: &str, exp: usize) -> Result<String, jsonwebtoken::errors::Error> {
        let claims = Claims {
            sub: subject.to_string(),
            exp,
        };
        encode(
            &Header::new(Algorithm::HS256),
            &claims,
            &EncodingKey::from_secret(self.secret.as_bytes()),
        )
    }

    /// Verify signature, algorithm and expiry, returning the claims.
    pub fn verify(&self, token: &str) -> Result<Claims, jsonwebtoken::errors::Error> {
        let validation = Validation::new(Algorithm::HS256);
        decode::<Claims>(
            token,
            &DecodingKey::from_secret(self.secret.as_bytes()),
            &validation,
        )
        .map(|data| data.claims)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn far_future() -> usize {
        9_999_999_999
    }

    #[test]
    fn issued_token_round_trips_claims() {
        let jwt = JwtConfig::new("test-secret");
        let token = jwt.issue("alice", far_future()).unwrap();
        assert_eq!(token.split('.').count(), 3);

        let claims = jwt.verify(&token).unwrap();
        assert_eq!(claims.sub, "alice");
        assert_eq!(claims.exp, far_future());
    }

    #[test]
    fn tampered_token_is_rejected() {
        let jwt = JwtConfig::new("test-secret");
        let token = jwt.issue("alice", far_future()).unwrap();
        let mut chars: Vec<char> = token.chars().collect();
        let last = chars.len() - 2;
        chars[last] = if chars[last] == 'a' { 'b' } else { 'a' };
        let tampered: String = chars.into_iter().collect();
        assert!(jwt.verify(&tampered).is_err());
    }

    #[test]
    fn token_signed_with_another_secret_is_rejected() {
        let issuer = JwtConfig::new("secret-one");
        let verifier = JwtConfig::new("secret-two");
        let token = issuer.issue("alice", far_future()).unwrap();
        assert!(verifier.verify(&token).is_err());
    }

    #[test]
    fn expired_token_is_rejected() {
        let jwt = JwtConfig::new("test-secret");
        let token = jwt.issue("alice", 1).unwrap();
        assert!(jwt.verify(&token).is_err());
    }
}