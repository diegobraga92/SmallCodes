//! One typed configuration loaded from JSON or TOML, patched from all-optional
//! overrides, and finally tweaked by command-line flags. A tagged `Backend` enum
//! shows schema evolution: a new variant with a `#[serde(default)]` keeps old
//! files loading unchanged.

use serde::{Deserialize, Serialize};

/// An interchangeable storage backend, tagged on its `kind` field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Backend {
    #[default]
    InMemory,
    File { path: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    pub name: String,
    pub port: u16,
    #[serde(default)]
    pub debug: bool,
    #[serde(default = "default_workers")]
    pub workers: usize,
    #[serde(default)]
    pub backend: Backend,
}

fn default_workers() -> usize {
    4
}

impl AppConfig {
    /// Parse from JSON; the error carries enough context to debug a bad file.
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("json: {e}"))
    }

    /// Parse from TOML.
    pub fn from_toml(text: &str) -> Result<Self, String> {
        toml::from_str(text).map_err(|e| format!("toml: {e}"))
    }

    /// Round-trip back to pretty JSON.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("serialising a plain struct cannot fail")
    }

    /// Overlay a set of overrides, taking each field that is present.
    pub fn merged_with(&self, overrides: &ConfigOverrides) -> Self {
        AppConfig {
            name: overrides.name.clone().unwrap_or_else(|| self.name.clone()),
            port: overrides.port.unwrap_or(self.port),
            debug: overrides.debug.unwrap_or(self.debug),
            workers: overrides.workers.unwrap_or(self.workers),
            backend: self.backend.clone(),
        }
    }
}

/// All-optional patch describing which fields to override.
#[derive(Debug, Default)]
pub struct ConfigOverrides {
    pub name: Option<String>,
    pub port: Option<u16>,
    pub debug: Option<bool>,
    pub workers: Option<usize>,
}

/// Parse a `--key=value` token into its parts, or `None` if malformed.
pub fn parse_flag(arg: &str) -> Option<(&str, &str)> {
    let rest = arg.strip_prefix("--")?;
    rest.split_once('=')
}

/// Apply `--name=`, `--port=`, `--debug=` and `--workers=` flags to a config.
/// Unknown flags are an error, so typos do not silently do nothing.
pub fn apply_args(config: &AppConfig, args: &[&str]) -> Result<AppConfig, String> {
    let mut overrides = ConfigOverrides::default();
    for arg in args {
        let Some((key, value)) = parse_flag(arg) else {
            return Err(format!("unrecognised argument {arg:?}"));
        };
        match key {
            "name" => overrides.name = Some(value.to_string()),
            "port" => overrides.port = Some(value.parse().map_err(|_| format!("bad port {value}"))?),
            "debug" => overrides.debug = Some(value.parse().map_err(|_| format!("bad debug {value}"))?),
            "workers" => overrides.workers = Some(value.parse().map_err(|_| format!("bad workers {value}"))?),
            other => return Err(format!("unknown flag {other}")),
        }
    }
    Ok(config.merged_with(&overrides))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_json_with_defaults() {
        let config = AppConfig::from_json(r#"{"name":"svc","port":8080}"#).unwrap();
        assert_eq!(config.name, "svc");
        assert_eq!(config.port, 8080);
        assert!(!config.debug);
        assert_eq!(config.workers, 4);
        assert_eq!(config.backend, Backend::InMemory);
    }

    #[test]
    fn parses_toml() {
        let config = AppConfig::from_toml("name = \"svc\"\nport = 9000\nworkers = 8\n").unwrap();
        assert_eq!(config.port, 9000);
        assert_eq!(config.workers, 8);
    }

    #[test]
    fn rejects_malformed_json() {
        assert!(AppConfig::from_json("{not json").unwrap_err().starts_with("json:"));
    }

    #[test]
    fn json_round_trips() {
        let config = AppConfig::from_json(r#"{"name":"a","port":1,"debug":true}"#).unwrap();
        let again = AppConfig::from_json(&config.to_json()).unwrap();
        assert_eq!(config, again);
    }

    #[test]
    fn tagged_backend_evolves_without_breaking_old_files() {
        let config = AppConfig::from_json(
            r#"{"name":"a","port":1,"backend":{"kind":"file","path":"/var/db"}}"#,
        )
        .unwrap();
        assert_eq!(config.backend, Backend::File { path: "/var/db".to_string() });
    }

    #[test]
    fn overrides_patch_only_given_fields() {
        let base = AppConfig::from_json(r#"{"name":"a","port":1,"workers":2}"#).unwrap();
        let patch = ConfigOverrides {
            port: Some(5555),
            ..Default::default()
        };
        let merged = base.merged_with(&patch);
        assert_eq!(merged.port, 5555);
        assert_eq!(merged.name, "a");
        assert_eq!(merged.workers, 2);
    }

    #[test]
    fn cli_flags_override_config() {
        let base = AppConfig::from_json(r#"{"name":"a","port":1}"#).unwrap();
        let merged = apply_args(&base, &["--port=7000", "--debug=true", "--name=prod"]).unwrap();
        assert_eq!(merged.port, 7000);
        assert!(merged.debug);
        assert_eq!(merged.name, "prod");
        assert!(apply_args(&base, &["--bogus=1"]).is_err());
    }
}
