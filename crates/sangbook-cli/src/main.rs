//! `sangbook` — command-line companion to the Sangbook desktop app.
//!
//! * `sangbook rules validate` checks state rules and form layouts (used by CI
//!   and by state coordinators preparing a correction).
//! * `sangbook id parse` and `sangbook scale parse` help test hardware.
//! * `sangbook bridge` serves the app's command API over HTTP on localhost so
//!   the interface can run in a browser for development and end-to-end tests.

mod bridge;

use clap::{Parser, Subcommand};
use sangbook_core::rules::{self, IssueLevel, RulesRegistry};
use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "sangbook", version = sangbook_core::version::VERSION, about = "Sangbook command-line tools", long_version = LONG_VERSION.as_str())]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

static LONG_VERSION: std::sync::LazyLock<String> = std::sync::LazyLock::new(sangbook_core::version::full);

#[derive(Subcommand)]
enum Command {
    /// Print version, build number and commit.
    Version,
    /// Work with state rules files.
    Rules {
        #[command(subcommand)]
        command: RulesCommand,
    },
    /// Parse the PDF417 text from a driver's license or ID card.
    Id {
        #[command(subcommand)]
        command: IdCommand,
    },
    /// Parse a line of scale output.
    Scale {
        #[command(subcommand)]
        command: ScaleCommand,
    },
    /// Serve the app's command API on localhost for browser development and tests.
    Bridge(bridge::BridgeArgs),
}

#[derive(Subcommand)]
enum RulesCommand {
    /// Validate every state and form file in a rules directory.
    Validate {
        #[arg(default_value = "rules")]
        dir: PathBuf,
    },
    /// List the rules built into this version.
    List,
    /// Print one state's built-in rules as JSON.
    Show { state: String },
}

#[derive(Subcommand)]
enum IdCommand {
    /// Parse a scan from FILE (or standard input).
    Parse { file: Option<PathBuf> },
}

#[derive(Subcommand)]
enum ScaleCommand {
    /// Parse LINE as scale output.
    Parse { line: String },
}

fn main() -> ExitCode {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode, Box<dyn std::error::Error>> {
    match cli.command {
        Command::Version => {
            let b = sangbook_core::version::info();
            println!(
                "Sangbook {} (build {}, commit {}, {} channel, built {})",
                b.version, b.build_number, b.commit, b.channel, b.build_date
            );
            Ok(ExitCode::SUCCESS)
        }
        Command::Rules { command: RulesCommand::Validate { dir } } => {
            let report = rules::validate_dir(&dir)?;
            let mut errors = 0;
            let mut warnings = 0;
            for (file, issues) in &report {
                if issues.is_empty() {
                    println!("ok      {file}");
                    continue;
                }
                for i in issues {
                    let tag = match i.level {
                        IssueLevel::Error => {
                            errors += 1;
                            "error  "
                        }
                        IssueLevel::Warning => {
                            warnings += 1;
                            "warning"
                        }
                    };
                    println!("{tag} {file}: {}: {}", if i.path.is_empty() { "(file)" } else { &i.path }, i.message);
                }
            }
            println!("\n{} file(s), {errors} error(s), {warnings} warning(s)", report.len());
            Ok(if errors > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS })
        }
        Command::Rules { command: RulesCommand::List } => {
            let reg = RulesRegistry::embedded()?;
            println!("STATE NAME            VERSION     STATUS    HARVEST                           RETENTION");
            for s in reg.summaries() {
                println!(
                    "{:<6}{:<16}{:<12}{:<10}{:<34}{} yr",
                    s.state,
                    s.name,
                    s.version,
                    format!("{:?}", s.verification).to_lowercase(),
                    s.harvest,
                    s.retention_years
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Rules { command: RulesCommand::Show { state } } => {
            let reg = RulesRegistry::embedded()?;
            println!("{}", serde_json::to_string_pretty(reg.require(&state)?)?);
            Ok(ExitCode::SUCCESS)
        }
        Command::Id { command: IdCommand::Parse { file } } => {
            let mut raw = String::new();
            match file {
                Some(f) => raw = std::fs::read_to_string(f)?,
                None => {
                    std::io::stdin().read_to_string(&mut raw)?;
                }
            }
            println!("{}", serde_json::to_string_pretty(&sangbook_core::aamva::parse(&raw)?)?);
            Ok(ExitCode::SUCCESS)
        }
        Command::Scale { command: ScaleCommand::Parse { line } } => match sangbook_core::scale::parse_line(&line) {
            Some(r) => {
                println!("{}", serde_json::to_string_pretty(&r)?);
                Ok(ExitCode::SUCCESS)
            }
            None => {
                eprintln!("no weight found in {line:?}");
                Ok(ExitCode::FAILURE)
            }
        },
        Command::Bridge(args) => {
            bridge::serve(args)?;
            Ok(ExitCode::SUCCESS)
        }
    }
}
