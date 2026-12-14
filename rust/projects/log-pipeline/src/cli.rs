//! Hand-rolled argument parsing: flags, `--flag=value`, `--`, defaults and the
//! environment.
//!
//! No `clap` here on purpose. Parsing is where a CLI's real grammar shows up:
//! precedence (flag > environment > default), the difference between "missing"
//! and "empty", and what happens to a file name that starts with a dash. Doing
//! it by hand keeps those decisions visible and, more usefully, testable — the
//! environment is a parameter, not a global, so every precedence rule has a
//! test that does not touch the process environment.
//!
//! The parser is deliberately strict:
//!
//! * unknown flags are an error, never silently ignored (a typo must not change
//!   behaviour quietly),
//! * numeric flags are range-checked at parse time, so the pipeline never sees
//!   a zero-capacity queue,
//! * `--input`, `--output` and `--report` must all be different files,
//! * `-h` and `-V` short-circuit, in left-to-right order.

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use crate::record::Level;

/// Help text, printed by `--help` and after a usage error.
pub const USAGE: &str = "\
log_pipeline -- ingest a log file through a bounded worker pipeline

Usage:
    log_pipeline --input <FILE> --output <FILE> [options]

Options:
    -i, --input <FILE>       log file to read (required)
    -o, --output <FILE>      TSV file that receives the parsed records (required)
    -r, --report <FILE>      summary report [default: <output>.summary.tsv]
    -w, --window <N>         records kept for the tail section [default: 16]
    -j, --workers <N>        parser threads [default: 4]
    -q, --queue <N>          capacity of each bounded queue [default: 64]
    -l, --min-level <LEVEL>  drop records below this level [default: info]
    -m, --max-bytes <N>      stop reading after N bytes
    -t, --timeout-ms <N>     give up on the whole run after N ms [default: 60000]
    -h, --help               print this help and exit
    -V, --version            print the version and exit

Every option also reads an environment variable (LOG_PIPELINE_INPUT,
LOG_PIPELINE_OUTPUT, LOG_PIPELINE_REPORT, LOG_PIPELINE_WINDOW,
LOG_PIPELINE_WORKERS, LOG_PIPELINE_QUEUE, LOG_PIPELINE_MIN_LEVEL,
LOG_PIPELINE_MAX_BYTES, LOG_PIPELINE_TIMEOUT_MS). A flag beats the
environment, which beats the default. Values may also be written as
--flag=value, and a value is taken verbatim, so --input -draft.log works
without a terminator. A bare -- stops flag parsing; anything after it is
reported as an unexpected argument.
";

/// Everything the pipeline needs, already validated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    pub input: PathBuf,
    pub output: PathBuf,
    pub report: PathBuf,
    pub window: usize,
    pub workers: usize,
    pub queue_capacity: usize,
    pub min_level: Level,
    pub max_bytes: Option<u64>,
    pub timeout_ms: u64,
}

/// What the command line asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Run(Args),
    Help,
    Version,
}

/// Why a command line was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliError {
    UnknownFlag(String),
    MissingValue(String),
    Missing(&'static str),
    Invalid { flag: &'static str, reason: String },
    UnexpectedArgument(String),
}

impl fmt::Display for CliError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::UnknownFlag(flag) => write!(formatter, "unknown flag {flag:?}, try --help"),
            CliError::MissingValue(flag) => write!(formatter, "flag {flag} needs a value"),
            CliError::Missing(flag) => {
                write!(formatter, "missing required {flag}, try --help")
            }
            CliError::Invalid { flag, reason } => write!(formatter, "invalid {flag}: {reason}"),
            CliError::UnexpectedArgument(argument) => {
                write!(formatter, "unexpected argument {argument:?}, try --help")
            }
        }
    }
}

impl std::error::Error for CliError {}

/// Reads an environment variable, treating an empty value as unset.
fn env_value(env: &HashMap<String, String>, key: &str) -> Option<String> {
    env.get(key).filter(|value| !value.is_empty()).cloned()
}

/// Takes the flag's value: either inline after `=` or the next token.
fn value_of<I: Iterator<Item = String>>(
    flag: &str,
    inline: Option<String>,
    tokens: &mut I,
) -> Result<String, CliError> {
    match inline {
        Some(value) if !value.is_empty() => Ok(value),
        Some(_) => Err(CliError::MissingValue(flag.to_owned())),
        None => tokens
            .next()
            .ok_or_else(|| CliError::MissingValue(flag.to_owned())),
    }
}

/// Parses one number, naming the flag in the error instead of the number alone.
fn parse_number<T: FromStr>(flag: &'static str, raw: &str) -> Result<T, CliError> {
    raw.parse::<T>().map_err(|_| CliError::Invalid {
        flag,
        reason: format!("expected a number, got {raw:?}"),
    })
}

fn reject_inline(flag: &str, inline: Option<String>) -> Result<(), CliError> {
    match inline {
        Some(_) => Err(CliError::Invalid {
            flag: "--help/--version",
            reason: format!("{flag} takes no value"),
        }),
        None => Ok(()),
    }
}

fn require_at_least_one<T>(flag: &'static str, value: T) -> Result<(), CliError>
where
    T: Copy + PartialEq + Default,
{
    if value == T::default() {
        return Err(CliError::Invalid {
            flag,
            reason: "must be at least 1".to_owned(),
        });
    }
    Ok(())
}

/// Parses the arguments **after** the program name.
///
/// Passing `env` in rather than reading `std::env` makes the precedence rules
/// testable and keeps the parser free of global state.
pub fn parse<I, S>(args: I, env: &HashMap<String, String>) -> Result<Command, CliError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut input: Option<String> = None;
    let mut output: Option<String> = None;
    let mut report: Option<String> = None;
    let mut window: Option<String> = None;
    let mut workers: Option<String> = None;
    let mut queue_capacity: Option<String> = None;
    let mut min_level: Option<String> = None;
    let mut max_bytes: Option<String> = None;
    let mut timeout_ms: Option<String> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut only_positional = false;

    let mut tokens = args.into_iter().map(|token| token.as_ref().to_owned());
    while let Some(token) = tokens.next() {
        if only_positional || !token.starts_with('-') {
            positional.push(token);
            continue;
        }
        if token == "--" {
            only_positional = true;
            continue;
        }

        let (flag, inline) = match token.split_once('=') {
            Some((flag, value)) => (flag.to_owned(), Some(value.to_owned())),
            None => (token, None),
        };

        match flag.as_str() {
            "-h" | "--help" => {
                reject_inline(&flag, inline)?;
                return Ok(Command::Help);
            }
            "-V" | "--version" => {
                reject_inline(&flag, inline)?;
                return Ok(Command::Version);
            }
            "-i" | "--input" => input = Some(value_of(&flag, inline, &mut tokens)?),
            "-o" | "--output" => output = Some(value_of(&flag, inline, &mut tokens)?),
            "-r" | "--report" => report = Some(value_of(&flag, inline, &mut tokens)?),
            "-w" | "--window" => window = Some(value_of(&flag, inline, &mut tokens)?),
            "-j" | "--workers" => workers = Some(value_of(&flag, inline, &mut tokens)?),
            "-q" | "--queue" => queue_capacity = Some(value_of(&flag, inline, &mut tokens)?),
            "-l" | "--min-level" => min_level = Some(value_of(&flag, inline, &mut tokens)?),
            "-m" | "--max-bytes" => max_bytes = Some(value_of(&flag, inline, &mut tokens)?),
            "-t" | "--timeout-ms" => timeout_ms = Some(value_of(&flag, inline, &mut tokens)?),
            other => return Err(CliError::UnknownFlag(other.to_owned())),
        }
    }

    if let Some(unexpected) = positional.into_iter().next() {
        return Err(CliError::UnexpectedArgument(unexpected));
    }

    // Precedence, in one place: flag, then environment, then default.
    let pick = |flag: Option<String>, key: &str, default: &str| -> String {
        flag.or_else(|| env_value(env, key))
            .unwrap_or_else(|| default.to_owned())
    };

    let input = input
        .or_else(|| env_value(env, "LOG_PIPELINE_INPUT"))
        .ok_or(CliError::Missing("--input"))?;
    let output = output
        .or_else(|| env_value(env, "LOG_PIPELINE_OUTPUT"))
        .ok_or(CliError::Missing("--output"))?;

    let window = parse_number::<usize>("--window", &pick(window, "LOG_PIPELINE_WINDOW", "16"))?;
    let workers = parse_number::<usize>("--workers", &pick(workers, "LOG_PIPELINE_WORKERS", "4"))?;
    let queue_capacity =
        parse_number::<usize>("--queue", &pick(queue_capacity, "LOG_PIPELINE_QUEUE", "64"))?;
    let timeout_ms = parse_number::<u64>(
        "--timeout-ms",
        &pick(timeout_ms, "LOG_PIPELINE_TIMEOUT_MS", "60000"),
    )?;

    let max_bytes = match max_bytes.or_else(|| env_value(env, "LOG_PIPELINE_MAX_BYTES")) {
        Some(raw) => Some(parse_number::<u64>("--max-bytes", &raw)?),
        None => None,
    };

    let min_level = match min_level.or_else(|| env_value(env, "LOG_PIPELINE_MIN_LEVEL")) {
        Some(raw) => raw.parse::<Level>().map_err(|_| CliError::Invalid {
            flag: "--min-level",
            reason: format!("unknown level {raw:?} (expected trace, debug, info, warn or error)"),
        })?,
        None => Level::Info,
    };

    // Range checks live here so the pipeline can trust its arguments: a zero
    // queue capacity or a zero worker count would only fail later, and worse.
    require_at_least_one("--window", window)?;
    require_at_least_one("--workers", workers)?;
    require_at_least_one("--queue", queue_capacity)?;
    require_at_least_one("--timeout-ms", timeout_ms)?;
    if let Some(bytes) = max_bytes {
        require_at_least_one("--max-bytes", bytes)?;
    }

    let input = PathBuf::from(input);
    let output = PathBuf::from(output);
    let report = match report.or_else(|| env_value(env, "LOG_PIPELINE_REPORT")) {
        Some(report) => PathBuf::from(report),
        None => default_report_path(&output),
    };

    // Lexical comparison only: two spellings of the same file get past this, and
    // the README says so. It still catches the mistake people actually make,
    // which is passing one path twice.
    if input == output {
        return Err(CliError::Invalid {
            flag: "--output",
            reason: "must differ from --input".to_owned(),
        });
    }
    if input == report || output == report {
        return Err(CliError::Invalid {
            flag: "--report",
            reason: "must differ from --input and --output".to_owned(),
        });
    }

    Ok(Command::Run(Args {
        input,
        output,
        report,
        window,
        workers,
        queue_capacity,
        min_level,
        max_bytes,
        timeout_ms,
    }))
}

/// `records.tsv` becomes `records.tsv.summary.tsv`: derived, predictable and
/// never equal to the records file itself.
fn default_report_path(output: &std::path::Path) -> PathBuf {
    let mut name = output
        .file_name()
        .map(|name| name.to_owned())
        .unwrap_or_else(|| "records.tsv".into());
    name.push(".summary.tsv");
    output.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    fn run(tokens: &[&str]) -> Args {
        match parse(tokens, &HashMap::new()).expect("parses") {
            Command::Run(args) => args,
            other => panic!("expected a run command, got {other:?}"),
        }
    }

    #[test]
    fn space_separated_flags_are_collected_into_args() {
        let args = run(&[
            "--input",
            "in.log",
            "--output",
            "out.tsv",
            "--window",
            "3",
            "--workers",
            "2",
            "--queue",
            "8",
            "--min-level",
            "warn",
            "--max-bytes",
            "1024",
            "--timeout-ms",
            "500",
        ]);
        assert_eq!(args.input, PathBuf::from("in.log"));
        assert_eq!(args.output, PathBuf::from("out.tsv"));
        assert_eq!(args.report, PathBuf::from("out.tsv.summary.tsv"));
        assert_eq!(args.window, 3);
        assert_eq!(args.workers, 2);
        assert_eq!(args.queue_capacity, 8);
        assert_eq!(args.min_level, Level::Warn);
        assert_eq!(args.max_bytes, Some(1024));
        assert_eq!(args.timeout_ms, 500);
    }

    #[test]
    fn equals_form_and_short_flags_parse_the_same() {
        let long = run(&[
            "--input=in.log",
            "--output=out.tsv",
            "--window=2",
            "--workers=3",
            "--queue=5",
            "--min-level=error",
            "--max-bytes=10",
            "--timeout-ms=250",
        ]);
        let short = run(&[
            "-i", "in.log", "-o", "out.tsv", "-w", "2", "-j", "3", "-q", "5", "-l", "error", "-m",
            "10", "-t", "250",
        ]);
        assert_eq!(long, short);
    }

    #[test]
    fn flags_beat_the_environment_which_beats_the_default() {
        let environment = env(&[
            ("LOG_PIPELINE_INPUT", "env.log"),
            ("LOG_PIPELINE_OUTPUT", "env.tsv"),
            ("LOG_PIPELINE_WINDOW", "9"),
            ("LOG_PIPELINE_MIN_LEVEL", "debug"),
            ("LOG_PIPELINE_MAX_BYTES", "77"),
        ]);

        let from_env = match parse(std::iter::empty::<&str>(), &environment).expect("parses") {
            Command::Run(args) => args,
            other => panic!("expected a run command, got {other:?}"),
        };
        assert_eq!(from_env.input, PathBuf::from("env.log"));
        assert_eq!(from_env.window, 9, "the environment supplies the window");
        assert_eq!(from_env.min_level, Level::Debug);
        assert_eq!(from_env.max_bytes, Some(77));
        assert_eq!(from_env.workers, 4, "but not a value nobody supplied");

        let overridden = match parse(["--window", "2"], &environment).expect("flags win") {
            Command::Run(args) => args,
            other => panic!("expected a run command, got {other:?}"),
        };
        assert_eq!(overridden.window, 2);
        assert_eq!(overridden.input, PathBuf::from("env.log"));
    }

    #[test]
    fn defaults_are_documented_values() {
        let args = run(&["-i", "a.log", "-o", "b.tsv"]);
        assert_eq!(args.window, 16);
        assert_eq!(args.workers, 4);
        assert_eq!(args.queue_capacity, 64);
        assert_eq!(args.timeout_ms, 60_000);
        assert_eq!(args.min_level, Level::Info);
        assert_eq!(args.max_bytes, None);
        assert_eq!(args.report, PathBuf::from("b.tsv.summary.tsv"));
    }

    #[test]
    fn a_flag_without_a_value_names_itself() {
        assert_eq!(
            parse(["--input"], &HashMap::new()),
            Err(CliError::MissingValue("--input".to_owned()))
        );
        assert_eq!(
            parse(["--input="], &HashMap::new()),
            Err(CliError::MissingValue("--input".to_owned()))
        );
        let error = parse(["--window"], &HashMap::new()).expect_err("no value");
        assert!(error.to_string().contains("--window"), "{error}");
    }

    #[test]
    fn an_unknown_flag_is_an_error_not_a_shrug() {
        let error = parse(["--verbose", "x"], &HashMap::new()).expect_err("unknown");
        assert_eq!(error, CliError::UnknownFlag("--verbose".to_owned()));
        assert!(error.to_string().contains("--verbose"), "{error}");
    }

    #[test]
    fn help_and_version_short_circuit_even_with_missing_required_flags() {
        assert_eq!(parse(["--help"], &HashMap::new()), Ok(Command::Help));
        assert_eq!(parse(["-h"], &HashMap::new()), Ok(Command::Help));
        assert_eq!(parse(["-V"], &HashMap::new()), Ok(Command::Version));
        assert_eq!(parse(["--version"], &HashMap::new()), Ok(Command::Version));
        let error = parse(["--help=1"], &HashMap::new()).expect_err("takes no value");
        assert!(error.to_string().contains("--help"), "{error}");
    }

    #[test]
    fn zero_is_refused_for_every_count() {
        for flag in ["--window", "--workers", "--queue", "--timeout-ms"] {
            let error = parse(["-i", "a.log", "-o", "b.tsv", flag, "0"], &HashMap::new())
                .expect_err("zero is invalid");
            assert!(
                matches!(error, CliError::Invalid { flag: named, .. } if named == flag),
                "{flag} must name itself, got {error}"
            );
        }
        let error = parse(["-i", "a.log", "-o", "b.tsv", "-m", "0"], &HashMap::new())
            .expect_err("zero is invalid");
        assert!(error.to_string().contains("--max-bytes"), "{error}");
    }

    #[test]
    fn a_number_that_is_not_a_number_is_rejected_with_the_flag_name() {
        let error = parse(
            ["-i", "a.log", "-o", "b.tsv", "--workers", "many"],
            &HashMap::new(),
        )
        .expect_err("not a number");
        assert_eq!(
            error,
            CliError::Invalid {
                flag: "--workers",
                reason: "expected a number, got \"many\"".to_owned(),
            }
        );
    }

    #[test]
    fn an_unknown_level_names_itself_and_the_token() {
        let error = parse(
            ["-i", "a.log", "-o", "b.tsv", "-l", "noisy"],
            &HashMap::new(),
        )
        .expect_err("not a level");
        assert!(error.to_string().contains("--min-level"), "{error}");
        assert!(error.to_string().contains("noisy"), "{error}");
    }

    #[test]
    fn required_paths_are_required() {
        assert_eq!(
            parse(std::iter::empty::<&str>(), &HashMap::new()),
            Err(CliError::Missing("--input"))
        );
        assert_eq!(
            parse(["-i", "a.log"], &HashMap::new()),
            Err(CliError::Missing("--output"))
        );
    }

    #[test]
    fn one_path_may_not_be_two_roles() {
        let same_input = parse(["-i", "a.log", "-o", "a.log"], &HashMap::new());
        assert!(
            matches!(
                same_input,
                Err(CliError::Invalid {
                    flag: "--output",
                    ..
                })
            ),
            "input and output must differ, got {same_input:?}"
        );

        let same_report = parse(
            ["-i", "a.log", "-o", "b.tsv", "-r", "b.tsv"],
            &HashMap::new(),
        );
        assert!(
            matches!(
                same_report,
                Err(CliError::Invalid {
                    flag: "--report",
                    ..
                })
            ),
            "output and report must differ, got {same_report:?}"
        );
    }

    #[test]
    fn a_bare_double_dash_stops_flag_parsing() {
        assert_eq!(
            parse(["--", "--input"], &HashMap::new()),
            Err(CliError::UnexpectedArgument("--input".to_owned()))
        );
        let error = parse(["-i", "a.log", "-o", "b.tsv", "stray"], &HashMap::new())
            .expect_err("no positionals");
        assert_eq!(error, CliError::UnexpectedArgument("stray".to_owned()));
    }

    #[test]
    fn a_value_may_start_with_a_dash_without_a_terminator() {
        let args = run(&["-i", "-draft.log", "-o", "-out.tsv"]);
        assert_eq!(args.input, PathBuf::from("-draft.log"));
        assert_eq!(args.output, PathBuf::from("-out.tsv"));
    }
}
