//! CLI parsing with flag > environment > file precedence.

use std::collections::HashMap;

#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    pub input: String,
    pub port: u16,
    pub verbose: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    Missing(&'static str),
    Invalid(&'static str),
}

pub fn load(args: &[String], env: &HashMap<String, String>, file: &str) -> Result<Config, ConfigError> {
    let mut values = HashMap::new();
    for line in file.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line.split_once('=').ok_or(ConfigError::Invalid("file line"))?;
        values.insert(key.trim().to_owned(), value.trim().trim_matches('"').to_owned());
    }
    for (key, value) in env {
        values.insert(key.clone(), value.clone());
    }
    let mut verbose = 0;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-v" => verbose += 1,
            "-i" | "--input" => {
                index += 1;
                let value = args.get(index).ok_or(ConfigError::Missing("input"))?;
                values.insert("input".into(), value.clone());
            }
            "-p" | "--port" => {
                index += 1;
                let value = args.get(index).ok_or(ConfigError::Missing("port"))?;
                values.insert("port".into(), value.clone());
            }
            other => {
                if let Some(value) = other.strip_prefix("--input=") {
                    values.insert("input".into(), value.into());
                } else if let Some(value) = other.strip_prefix("--port=") {
                    values.insert("port".into(), value.into());
                } else {
                    return Err(ConfigError::Invalid("argument"));
                }
            }
        }
        index += 1;
    }
    let input = values.remove("input").ok_or(ConfigError::Missing("input"))?;
    let port = values.remove("port").ok_or(ConfigError::Missing("port"))?
        .parse().map_err(|_| ConfigError::Invalid("port"))?;
    Ok(Config { input, port, verbose })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(k, v)| ((*k).into(), (*v).into())).collect()
    }

    #[test]
    fn flags_override_environment_and_file() {
        let config = load(
            &["--input=flags".into(), "-v".into()],
            &env(&[("input", "env"), ("port", "9000")]),
            "input=file\nport=8000\n",
        ).unwrap();
        assert_eq!(config, Config { input: "flags".into(), port: 9000, verbose: 1 });
    }

    #[test]
    fn file_supplies_defaults() {
        let config = load(&[], &HashMap::new(), "input=\"notes\"\nport=8080\n").unwrap();
        assert_eq!(config.input, "notes");
        assert_eq!(config.port, 8080);
    }

    #[test]
    fn missing_input_is_an_error() {
        assert_eq!(load(&[], &HashMap::new(), "port=1\n"), Err(ConfigError::Missing("input")));
    }
}
