use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitError {
    repo: PathBuf,
    detail: String,
}

impl GitError {
    fn new(repo: &Path, detail: impl Into<String>) -> Self {
        Self {
            repo: repo.to_path_buf(),
            detail: detail.into(),
        }
    }

    pub fn repo(&self) -> &Path {
        &self.repo
    }
}

impl fmt::Display for GitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Git command failed in {}: {}",
            self.repo.display(),
            self.detail
        )
    }
}

impl std::error::Error for GitError {}

pub fn configured_author_email(repo: &Path) -> Result<Option<String>, GitError> {
    let output = git_output(repo, ["config", "--get", "user.email"])?;
    if output.status.success() {
        let email = decode_stdout(repo, output)?.trim().to_owned();
        return Ok((!email.is_empty()).then_some(email));
    }

    if output.status.code() == Some(1) && output.stdout.is_empty() {
        return Ok(None);
    }

    Err(command_failure(
        repo,
        "git config --get user.email",
        &output,
    ))
}

pub fn has_head(repo: &Path) -> Result<bool, GitError> {
    let output = git_output(repo, ["rev-parse", "--verify", "--quiet", "HEAD"])?;
    if output.status.success() {
        return Ok(true);
    }
    if output.status.code() == Some(1) {
        return Ok(false);
    }
    Err(command_failure(
        repo,
        "git rev-parse --verify --quiet HEAD",
        &output,
    ))
}

pub fn select_revisions(
    repo: &Path,
    start: &str,
    end: &str,
    author: Option<&str>,
) -> Result<Vec<String>, GitError> {
    if !has_head(repo)? {
        return Ok(Vec::new());
    }

    let start_expression = at_midnight(start);
    let start_timestamp = parse_git_date(repo, start)?;
    let end_timestamp = parse_git_date(repo, end)?;
    if start_timestamp >= end_timestamp {
        return Err(GitError::new(
            repo,
            "range start must be earlier than range end",
        ));
    }
    let inclusive_end = end_timestamp
        .checked_sub(1)
        .ok_or_else(|| GitError::new(repo, "range end is outside the supported timestamp range"))?;
    let mut command = Command::new("git");
    command.arg("rev-list");
    if let Some(author) = author {
        command.arg(format!("--author={author}"));
    }
    command
        .arg(format!("--since-as-filter={start_expression}"))
        .arg(format!("--before=@{inclusive_end}"))
        .arg("HEAD")
        .current_dir(repo);

    let output = command
        .output()
        .map_err(|error| GitError::new(repo, format!("could not execute git rev-list: {error}")))?;
    if !output.status.success() {
        return Err(command_failure(repo, "git rev-list", &output));
    }

    let stdout = decode_stdout(repo, output)?;
    Ok(stdout.lines().map(str::to_owned).collect())
}

fn parse_git_date(repo: &Path, value: &str) -> Result<i64, GitError> {
    if value.trim().is_empty() {
        return Err(GitError::new(repo, "date expression cannot be empty"));
    }
    let value = at_midnight(value);
    let argument = format!("--since={value}");
    let output = Command::new("git")
        .args(["rev-parse", &argument])
        .current_dir(repo)
        .output()
        .map_err(|error| GitError::new(repo, format!("could not parse date {value:?}: {error}")))?;
    if !output.status.success() {
        return Err(command_failure(repo, "git rev-parse --since", &output));
    }
    let parsed = decode_stdout(repo, output)?;
    let timestamp = parsed
        .trim()
        .strip_prefix("--max-age=")
        .ok_or_else(|| GitError::new(repo, format!("Git could not parse date {value:?}")))?;
    timestamp
        .parse::<u64>()
        .map(|timestamp| timestamp as i64)
        .map_err(|error| {
            GitError::new(
                repo,
                format!("invalid Git timestamp for {value:?}: {error}"),
            )
        })
}

pub fn at_midnight(value: &str) -> String {
    if has_clock(value) {
        value.to_owned()
    } else {
        format!("{value} 00:00:00")
    }
}

fn has_clock(value: &str) -> bool {
    value
        .as_bytes()
        .windows(3)
        .any(|window| window[0].is_ascii_digit() && window[1] == b':' && window[2].is_ascii_digit())
}

fn git_output<const N: usize>(repo: &Path, args: [&str; N]) -> Result<Output, GitError> {
    Command::new("git")
        .args(args)
        .current_dir(repo)
        .output()
        .map_err(|error| GitError::new(repo, format!("could not execute git: {error}")))
}

fn decode_stdout(repo: &Path, output: Output) -> Result<String, GitError> {
    String::from_utf8(output.stdout)
        .map_err(|error| GitError::new(repo, format!("git returned non-UTF-8 output: {error}")))
}

fn command_failure(repo: &Path, command: &str, output: &Output) -> GitError {
    let stderr = String::from_utf8_lossy(&output.stderr);
    let status = output
        .status
        .code()
        .map_or_else(|| "signal".to_owned(), |code| format!("exit {code}"));
    let stderr = stderr.trim();
    if stderr.is_empty() {
        GitError::new(repo, format!("{command} returned {status}"))
    } else {
        GitError::new(repo, format!("{command} returned {status}: {stderr}"))
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{at_midnight, parse_git_date};

    #[test]
    fn completes_dates_without_a_clock() {
        assert_eq!(at_midnight("2024-02-03"), "2024-02-03 00:00:00");
        assert_eq!(at_midnight("2024-02-03 04:05:06"), "2024-02-03 04:05:06");
        assert_eq!(at_midnight("yesterday 4:30"), "yesterday 4:30");
    }

    #[test]
    fn accepts_git_native_named_dates() {
        assert!(parse_git_date(Path::new("."), "Friday").is_ok());
        assert!(parse_git_date(Path::new("."), "never").is_ok());
    }
}
