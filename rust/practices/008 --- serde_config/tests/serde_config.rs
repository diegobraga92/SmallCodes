use serde_config::{AppConfig, ConfigOverrides};

#[test]
fn parses_json_with_defaults() {
    let config = AppConfig::from_json(r#"{"name":"svc","port":8080}"#).unwrap();
    assert_eq!(config.name, "svc");
    assert_eq!(config.port, 8080);
    assert!(!config.debug);
    assert_eq!(config.workers, 4); // defaulted
}

#[test]
fn parses_toml() {
    let config = AppConfig::from_toml("name = \"svc\"\nport = 9000\nworkers = 8\n").unwrap();
    assert_eq!(config.port, 9000);
    assert_eq!(config.workers, 8);
}

#[test]
fn rejects_malformed_json() {
    let err = AppConfig::from_json("{not json").unwrap_err();
    assert!(err.starts_with("json:"));
}

#[test]
fn json_round_trips() {
    let config = AppConfig::from_json(r#"{"name":"a","port":1,"debug":true}"#).unwrap();
    let again = AppConfig::from_json(&config.to_json()).unwrap();
    assert_eq!(config, again);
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
