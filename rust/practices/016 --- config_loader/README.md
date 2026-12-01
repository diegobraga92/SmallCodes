# 016 — Config loader (JSON or TOML, layered)

## Problem

Load an `AppConfig` from a file whose format is chosen by its extension. Three things go wrong
in real config loaders: the file cannot be read, the file cannot be parsed, and the file is
perfectly valid but the values are unusable. A good answer keeps those distinct and keeps the
parsing testable without a filesystem.

## Interface

```rust
load_config(path: &Path) -> Result<AppConfig, ConfigError>   // read + parse + validate
parse_config(contents: &str, extension: &str) -> Result<AppConfig, ConfigError>
load_file(path: &Path)  -> Result<String, ConfigError>
AppConfig::validate(&self) -> Result<(), ConfigError>

enum ConfigError { Io(io::Error), Json(serde_json::Error), Toml(toml::de::Error),
                   UnsupportedFormat, Invalid(&'static str) }
```

## Why this design

1. **Parsing takes `&str`, not a path.** It is one extra function, and it means every format,
   syntax-error and validation test is a string literal — no temp files, no cleanup, no
   flakiness. The filesystem only appears in the two tests that are *about* the filesystem.
2. **`thiserror` with `#[from]`, not `anyhow` or `Box<dyn Error>`.** Each variant is
   distinguishable, so the caller can decide that a missing file deserves a default while a
   syntax error is fatal. `#[from]` gives `?` for free, so the layering costs no `map_err`
   boilerplate — and unlike `anyhow`, the enum is part of the API and does not need downcasting.
3. **Validation is a separate step, called by `load_config`.** Deserialisation proves shape:
   `port` is a `u16`, `app_name` is a `String`. It does not prove meaning: `0` is a valid `u16`
   and an un-bindable port. Splitting the two also leaves `parse_config` faithful ("what the
   file says"), which a `--check` or lint mode needs.
4. **Extension dispatch, case-insensitively and without allocating.** Content sniffing is the
   alternative and it is worse here: a valid TOML document and a valid JSON one are told apart
   by trying to parse, so every load doubles the error paths. `eq_ignore_ascii_case` keeps
   `CONFIG.TOML` working with no `String` allocation.

## Complexity

| | |
|---|---|
| `load_file` | O(size) I/O, whole file in memory |
| `parse_config` | O(size) for both parsers |
| `validate` | O(1) |
| space | O(size) — the file and the parsed value |

## What breaks

- **Unknown fields are ignored.** `{"app_name":…,"future_flag":true}` loads fine, which is
  forward-compatible and means a typo (`"prot": 8080`) silently becomes "use the default".
  `#[serde(deny_unknown_fields)]` flips it — a policy choice, and the test pins the current one.
- **A path with no extension** is `UnsupportedFormat`, even if the content is obviously TOML.
- **A missing file** is `Io`, not `UnsupportedFormat`; conflating them sends the operator
  looking at the wrong thing.
- **A parseable but invalid file** (`port = 0`) is `Invalid`, and only reachable through
  `load_config` — `parse_config` still returns it, by design.
- **Number flexibility.** `port = "8080"` (a string) fails in both formats; TOML's integer
  types and JSON's single number type differ, so a config shared between them needs care.
- **Relative paths** resolve against the process CWD, which differs between `cargo run`, a
  service manager and a test — the reason production loaders resolve from a known root.
- **Secrets in the file.** Nothing here stops `password = "hunter2"` living in a
  world-readable `config.toml`; env-var overrides are the follow-up, not an afterthought.

## Follow-ups

1. **Environment overrides with a documented precedence** (file < env < CLI flag), which is
   where `figment`/`config` earn their dependency weight.
2. **`#[serde(deny_unknown_fields)]`** plus a test that a typo'd key is an error — the opposite
   policy to today's, and the right one for a service's own config.
3. **Streaming/async read** so a huge config does not need a `String` copy, though for config
   files the honest answer is that this never matters.
4. **A `Config` trait with `validate`** so each domain type owns its own checks instead of one
   `impl` accumulating every rule.

## Drills

[`W07`](../../README.md#w07--generics-impl-trait-closures-as-parameters) in
[§5](../../README.md#5-theory-drills).

## Provenance

The original was 187 lines: the four-layer split and `thiserror` were already right, and there
were four tests. What it lacked was any statement of *why* — no module docs, no doc comments, no
validation step, and a case-sensitive extension match that rejected `CONFIG.TOML`. It now has
eleven tests, `AppConfig::validate`, an `Invalid` variant, case-insensitive dispatch, and the
two design arguments above written down.
