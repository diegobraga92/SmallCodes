//! Serde schema evolution: renaming, defaults, tags and unknown-field policy.

use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct Config {
    pub listen_port: u16,
    #[serde(default)]
    pub verbose: bool,
    #[serde(default = "default_name")]
    pub name: String,
}

fn default_name() -> String {
    "service".into()
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    Started { pid: u32 },
    Stopped,
}

pub fn from_json(text: &str) -> Result<Config, serde_json::Error> {
    serde_json::from_str(text)
}

pub fn to_json(config: &Config) -> String {
    serde_json::to_string(config).expect("config is serialisable")
}

pub fn from_toml(text: &str) -> Result<Config, toml::de::Error> {
    toml::from_str(text)
}

pub fn to_toml(config: &Config) -> String {
    toml::to_string(config).expect("config is serialisable")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_renames_and_defaults_fields() {
        let config = from_json(r#"{"listen-port":8080}"#).unwrap();
        assert_eq!(config, Config { listen_port: 8080, verbose: false, name: "service".into() });
    }

    #[test]
    fn unknown_fields_are_rejected() {
        assert!(from_json(r#"{"listen-port":1,"extra":true}"#).is_err());
    }

    #[test]
    fn toml_round_trip() {
        let config = Config { listen_port: 9000, verbose: true, name: "api".into() };
        assert_eq!(from_toml(&to_toml(&config)).unwrap(), config);
    }

    #[test]
    fn internally_tagged_enum_round_trips() {
        let event = Event::Started { pid: 7 };
        let text = serde_json::to_string(&event).unwrap();
        assert_eq!(text, r#"{"kind":"started","pid":7}"#);
        assert_eq!(serde_json::from_str::<Event>(&text).unwrap(), event);
    }
}
