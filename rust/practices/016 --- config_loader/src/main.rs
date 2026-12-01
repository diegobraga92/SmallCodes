//! Load an application configuration from a JSON or TOML file.
//!
//! Four layers, deliberately: domain model, error model, I/O, parsing, with the
//! orchestration at the bottom composing them. That split is what makes the
//! interesting half testable without touching the filesystem -- `parse_config`
//! takes `&str`, so every format and validation case is a pure string in, a value
//! out.
//!
//! Two ideas carry the item:
//!
//! * **Deserialisation proves shape, not meaning.** `{"port": 0}` is a valid
//!   `AppConfig`; it is not a service that can bind. `AppConfig::validate` is a
//!   separate, explicit step for exactly that reason.
//! * **Every failure is a variant, not a string.** `ConfigError` separates I/O
//!   problems, syntax problems and semantic problems, because the fixes differ:
//!   check the path, fix the file, change a value.

use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

// =====================
// Domain Model
// =====================

#[derive(Debug, Deserialize, PartialEq)]
pub struct AppConfig {
    pub app_name: String,
    pub port: u16,
    pub debug: bool,
}

impl AppConfig {
    /// Rejects values that deserialise but cannot work.
    ///
    /// why: serde only proves the *shape* -- `port` is a `u16`, `app_name` is a
    /// `String`. Zero is a valid `u16` and a broken listener, and a blank name is
    /// a valid `String` and an unusable service, so the meaning is checked here
    /// instead of being re-checked by every consumer.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.app_name.trim().is_empty() {
            return Err(ConfigError::Invalid("app_name is empty"));
        }
        if self.port == 0 {
            return Err(ConfigError::Invalid("port must be non-zero"));
        }
        Ok(())
    }
}

// =====================
// Error Modeling
// =====================

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("I/O error while reading config: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("TOML parse error: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("Unsupported config format")]
    UnsupportedFormat,

    /// Parsed, but the values are not usable. Separate from the parser variants
    /// because the file is not the problem -- the values are.
    #[error("invalid configuration: {0}")]
    Invalid(&'static str),
}

// =====================
// IO Layer
// =====================

/// Reads the file into a `String`.
///
/// why: a one-line function with its own name. The boundary is what lets the rest
/// of the module be tested with string literals -- delete it and every parse test
/// needs a temporary file.
pub fn load_file(path: &Path) -> Result<String, ConfigError> {
    Ok(fs::read_to_string(path)?)
}

// =====================
// Parsing Layer
// =====================

/// Parses `contents` as the format named by `extension`.
///
/// The comparison is case-insensitive and allocation-free: `CONFIG.TOML` has to
/// load, and `to_lowercase()` would allocate a `String` for the lower-case case
/// that is 99% of the calls.
pub fn parse_config(contents: &str, extension: &str) -> Result<AppConfig, ConfigError> {
    if extension.eq_ignore_ascii_case("json") {
        Ok(serde_json::from_str(contents)?)
    } else if extension.eq_ignore_ascii_case("toml") {
        Ok(toml::from_str(contents)?)
    } else {
        Err(ConfigError::UnsupportedFormat)
    }
}

// =====================
// Orchestration Layer
// =====================

/// Reads `path`, parses it by extension, and validates the result.
///
/// why: validation is called here rather than inside `parse_config`, so the pure
/// parsing layer stays a faithful "what the file says" and a caller that wants to
/// inspect an invalid config (a linter, a `--check` mode) can still get it.
pub fn load_config(path: &Path) -> Result<AppConfig, ConfigError> {
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .ok_or(ConfigError::UnsupportedFormat)?;

    let contents = load_file(path)?;
    let config = parse_config(&contents, extension)?;
    config.validate()?;
    Ok(config)
}

// =====================
// Main
// =====================

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "config.toml".to_string());

    match load_config(Path::new(&path)) {
        Ok(config) => {
            println!("Config loaded successfully:");
            println!("{:#?}", config);
        }
        Err(e) => {
            eprintln!("Failed to load config: {}", e);
            std::process::exit(1);
        }
    }
}

// =====================
// Tests
// =====================

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    // -------- Parsing Tests --------

    #[test]
    fn parse_valid_json() {
        let json = r#"
        {
            "app_name": "test-app",
            "port": 8080,
            "debug": true
        }
        "#;

        let config = parse_config(json, "json").unwrap();

        assert_eq!(
            config,
            AppConfig {
                app_name: "test-app".into(),
                port: 8080,
                debug: true
            }
        );
    }

    #[test]
    fn parse_valid_toml() {
        let toml = r#"
            app_name = "test-app"
            port = 3000
            debug = false
        "#;

        let config = parse_config(toml, "toml").unwrap();

        assert_eq!(
            config,
            AppConfig {
                app_name: "test-app".into(),
                port: 3000,
                debug: false
            }
        );
    }

    #[test]
    fn parse_unsupported_format() {
        let result = parse_config("{}", "yaml");
        assert!(matches!(result, Err(ConfigError::UnsupportedFormat)));
    }

    // -------- Integration-Style Test --------

    #[test]
    fn load_config_from_file() {
        let content = r#"
            app_name = "file-app"
            port = 1234
            debug = true
        "#;

        let file_path = temp_file_path("config.toml");
        fs::write(&file_path, content).unwrap();

        let config = load_config(&file_path).unwrap();

        assert_eq!(
            config,
            AppConfig {
                app_name: "file-app".into(),
                port: 1234,
                debug: true
            }
        );

        fs::remove_file(file_path).unwrap();
    }

    #[test]
    fn the_extension_is_case_insensitive() {
        let toml = "app_name = \"x\"\nport = 1\ndebug = false\n";
        assert!(parse_config(toml, "TOML").is_ok());
        assert!(parse_config(toml, "Toml").is_ok());
    }

    #[test]
    fn a_syntax_error_keeps_its_own_variant() {
        // The distinction matters: `Json`/`Toml` mean "fix the file", `Io` means
        // "fix the path", and the caller's recovery differs.
        assert!(matches!(
            parse_config("{ not json", "json"),
            Err(ConfigError::Json(_))
        ));
        assert!(matches!(
            parse_config("app_name = ", "toml"),
            Err(ConfigError::Toml(_))
        ));
    }

    #[test]
    fn unknown_fields_are_ignored_so_old_binaries_read_new_files() {
        let json = r#"{"app_name":"a","port":1,"debug":false,"future_flag":true}"#;
        assert!(parse_config(json, "json").is_ok());
    }

    #[test]
    fn validate_rejects_an_empty_name_and_a_zero_port() {
        let valid = AppConfig {
            app_name: "app".into(),
            port: 80,
            debug: false,
        };
        assert!(valid.validate().is_ok());

        let blank_name = AppConfig {
            app_name: "   ".into(),
            port: 80,
            debug: false,
        };
        assert!(matches!(blank_name.validate(), Err(ConfigError::Invalid(_))));

        let zero_port = AppConfig {
            app_name: "app".into(),
            port: 0,
            debug: false,
        };
        assert!(matches!(zero_port.validate(), Err(ConfigError::Invalid(_))));
    }

    #[test]
    fn a_missing_file_is_an_io_error_not_a_parse_error() {
        let path = temp_file_path("does-not-exist.toml");
        assert!(matches!(load_config(&path), Err(ConfigError::Io(_))));
    }

    #[test]
    fn a_path_without_an_extension_is_unsupported() {
        let path = temp_file_path("config");
        fs::write(&path, "app_name = \"a\"\nport = 1\ndebug = false\n").unwrap();

        assert!(matches!(
            load_config(&path),
            Err(ConfigError::UnsupportedFormat)
        ));

        fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_parseable_but_invalid_file_fails_validation() {
        // The file is perfect TOML; the *values* are wrong. This is the case that
        // deserialisation alone cannot catch.
        let path = temp_file_path("invalid.toml");
        fs::write(&path, "app_name = \"\"\nport = 0\ndebug = false\n").unwrap();

        assert!(matches!(load_config(&path), Err(ConfigError::Invalid(_))));

        fs::remove_file(path).unwrap();
    }

    // -------- Helpers --------

    fn temp_file_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();

        std::env::temp_dir().join(format!("{}_{}", nanos, name))
    }
}
