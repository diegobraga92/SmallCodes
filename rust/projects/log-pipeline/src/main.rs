//! The binary: parse a command line, run the pipeline, say what happened.
//!
//! The exit code is part of the interface:
//!
//! * `0` — the run finished (including `--help` and `--version`),
//! * `1` — the run failed; the message on stderr names the stage and the path,
//! * `2` — the command line was rejected, with the usage block on stderr.
//!
//! `main` is `async` only because [`run`] is: everything expensive happens on
//! blocking threads, and the reactor just awaits them.

use std::collections::HashMap;
use std::process::ExitCode;

use log_pipeline::cli::USAGE;
use log_pipeline::{Command, cli, run};

#[tokio::main]
async fn main() -> ExitCode {
    // The environment is read once and handed to the parser, which is what makes
    // the precedence rules testable without touching the process environment.
    let environment: HashMap<String, String> = std::env::vars().collect();

    match cli::parse(std::env::args().skip(1), &environment) {
        Ok(Command::Help) => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Ok(Command::Version) => {
            println!("log_pipeline {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Command::Run(args)) => match run(args).await {
            Ok(summary) => {
                let counters = summary
                    .counters()
                    .iter()
                    .map(|(name, value)| format!("{name} {value}"))
                    .collect::<Vec<_>>()
                    .join(", ");
                println!("log_pipeline: {counters}");
                println!("records: {}", summary.records_path.display());
                println!("report:  {}", summary.report_path.display());
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("log_pipeline: {error}");
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            eprintln!("log_pipeline: {error}");
            eprintln!();
            eprint!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
