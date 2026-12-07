//! One typed configuration loaded from either JSON or TOML. `serde` does the
//! parsing; `#[serde(default)]` fills missing fields so partial files still
//! deserialise. Errors are boxed so callers can treat them uniformly.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppConfig {
    pub name: String,
    pub port: u16,
    #[serde(default)]
    pub debug: bool,
    #[serde(default = "default_workers")]
    pub workers: usize,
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

    /// Overlay a second config, taking each of its fields when present. Here
    /// "present" means we model an override with an `Option`-typed twin.
    pub fn merged_with(&self, overrides: &ConfigOverrides) -> Self {
        AppConfig {
            name: overrides.name.clone().unwrap_or_else(|| self.name.clone()),
            port: overrides.port.unwrap_or(self.port),
            debug: overrides.debug.unwrap_or(self.debug),
            workers: overrides.workers.unwrap_or(self.workers),
        }
    }
}

/// All-optional patch describing which fields to override.
#[derive(Debug, Default, Deserialize)]
pub struct ConfigOverrides {
    pub name: Option<String>,
    pub port: Option<u16>,
    pub debug: Option<bool>,
    pub workers: Option<usize>,
}
