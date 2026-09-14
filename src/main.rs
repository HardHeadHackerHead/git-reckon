use std::process::ExitCode;

use clap::Parser;
use gitstats::cli::Cli;
use gitstats::config::load_settings;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let current_dir = match std::env::current_dir() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("error: cannot determine the current directory: {error}");
            return ExitCode::from(2);
        }
    };
    if let Err(error) = load_settings(&cli, &current_dir, chrono::Local::now().date_naive()) {
        eprintln!("error: {error}");
        return ExitCode::from(2);
    }
    ExitCode::SUCCESS
}
