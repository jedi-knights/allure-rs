use allure_adapt::{cargo, go, writer};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Parser)]
#[command(
    name = "allure-adapt",
    version,
    about = "Convert test-runner output into Allure result JSON files"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Convert nextest `libtest-json` output.
    Cargo {
        /// Path to the JSONL input file
        input: PathBuf,
        /// Directory where `<uuid>-result.json` files are written
        output: PathBuf,
    },
    /// Convert `go test -json` output.
    Go {
        /// Path to the JSONL input file
        input: PathBuf,
        /// Directory where `<uuid>-result.json` files are written
        output: PathBuf,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Cargo { input, output } => {
            run(&input, &output, "cargo-test", "rust", cargo::parse)
        }
        Command::Go { input, output } => run(&input, &output, "go-test", "go", go::parse),
    }
}

fn run(
    input: &std::path::Path,
    output: &std::path::Path,
    framework: &str,
    language: &str,
    parse: fn(&str, u64) -> Vec<allure_adapt::model::TestResult>,
) -> ExitCode {
    let jsonl = match std::fs::read_to_string(input) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("failed to read {}: {err}", input.display());
            return ExitCode::from(1);
        }
    };

    let base_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    let results = parse(&jsonl, base_ms);
    let count = match writer::write_all(&results, output) {
        Ok(n) => n,
        Err(err) => {
            eprintln!("failed to write to {}: {err}", output.display());
            return ExitCode::from(1);
        }
    };
    eprintln!("wrote {count} allure result(s) to {}", output.display());

    if count == 0 {
        if let Err(err) = writer::write_empty_marker(output, framework, language) {
            eprintln!("failed to write empty marker: {err}");
            return ExitCode::from(1);
        }
    }

    ExitCode::SUCCESS
}
