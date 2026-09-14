use std::process::ExitCode;

use clap::Parser;
use gitstats::cli::Cli;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let current_dir = match std::env::current_dir() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("error: cannot determine the current directory: {error}");
            return ExitCode::from(2);
        }
    };
    if let Err(error) = cli.validate_now(&current_dir) {
        eprintln!("error: {error}");
        return ExitCode::from(2);
    }
    ExitCode::SUCCESS
}
