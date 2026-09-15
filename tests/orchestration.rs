use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn git(repo: &Path, args: &[&str]) -> Output {
    Command::new("git")
        .args(args)
        .current_dir(repo)
        .output()
        .unwrap()
}

fn repository(root: &Path, name: &str, configure_email: bool) {
    let repo = root.join(name);
    fs::create_dir(&repo).unwrap();
    assert!(git(&repo, &["init", "--quiet"]).status.success());
    let email = if configure_email {
        "fixture@example.com"
    } else {
        ""
    };
    assert!(
        git(&repo, &["config", "user.email", email])
            .status
            .success()
    );
    fs::write(repo.join("file.txt"), "one\n").unwrap();
    assert!(git(&repo, &["add", "file.txt"]).status.success());
    let output = Command::new("git")
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "--quiet",
            "-m",
            "fixture",
        ])
        .current_dir(&repo)
        .env("GIT_AUTHOR_NAME", "Fixture User")
        .env("GIT_AUTHOR_EMAIL", "fixture@example.com")
        .env("GIT_AUTHOR_DATE", "2024-01-10T12:00:00+00:00")
        .env("GIT_COMMITTER_NAME", "Fixture User")
        .env("GIT_COMMITTER_EMAIL", "fixture@example.com")
        .env("GIT_COMMITTER_DATE", "2024-01-10T12:00:00+00:00")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn run(root: &Path, extra: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_git-reckon"));
    command.args([
        "--no-config",
        "--root",
        root.to_str().unwrap(),
        "--start",
        "2024-01-01",
        "--end",
        "2024-02-01",
    ]);
    command.args(extra).output().unwrap()
}

#[test]
fn git_discovers_the_renamed_binary_as_a_subcommand() {
    let binary = Path::new(env!("CARGO_BIN_EXE_git-reckon"));
    let binary_dir = binary.parent().unwrap();
    let path = std::env::join_paths(std::iter::once(binary_dir.to_path_buf()).chain(
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
    ))
    .unwrap();
    let output = Command::new("git")
        .args(["reckon", "--version"])
        .env("PATH", path)
        .output()
        .unwrap();

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "git-reckon 0.1.0\n"
    );
}

#[test]
fn one_repository_failure_keeps_successful_json_and_returns_one() {
    let temp = tempfile::tempdir().unwrap();
    repository(temp.path(), "good", true);
    let output = run(
        temp.path(),
        &["--all-authors", "--format", "json", "good", "missing"],
    );
    assert_eq!(output.status.code(), Some(1));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["results"].as_array().unwrap().len(), 1);
    assert_eq!(value["results"][0]["commits"], 1);
    assert_eq!(value["errors"].as_array().unwrap().len(), 1);
    assert!(String::from_utf8_lossy(&output.stderr).contains("ERROR|"));
}

#[test]
fn many_failures_stay_on_stderr_while_text_keeps_successful_rows() {
    let temp = tempfile::tempdir().unwrap();
    repository(temp.path(), "good", true);
    let output = run(
        temp.path(),
        &[
            "--all-authors",
            "--format",
            "text",
            "good",
            "missing-a",
            "missing-b",
        ],
    );
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stdout.contains("RESULT\t"));
    assert!(stdout.contains("TOTAL\t"));
    assert!(!stdout.contains("ERROR|"));
    assert_eq!(stderr.matches("ERROR|").count(), 2);
}

#[test]
fn missing_email_warns_but_uses_all_authors_successfully() {
    let temp = tempfile::tempdir().unwrap();
    repository(temp.path(), "repo", false);
    let output = run(temp.path(), &["--format", "json"]);
    assert!(output.status.success());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["results"][0]["commits"], 1);
    assert_eq!(value["advice"].as_array().unwrap().len(), 1);
    assert!(String::from_utf8_lossy(&output.stderr).contains("WARN|"));
}

#[test]
fn empty_discovery_is_distinct_from_total_failure() {
    let temp = tempfile::tempdir().unwrap();
    let empty = run(temp.path(), &["--all-authors", "--format", "json"]);
    assert!(empty.status.success());
    let empty_json: serde_json::Value = serde_json::from_slice(&empty.stdout).unwrap();
    assert!(empty_json["results"].as_array().unwrap().is_empty());
    assert!(empty_json["errors"].as_array().unwrap().is_empty());
    assert_eq!(empty_json["totals"]["commits"], 0);

    let failed = run(
        temp.path(),
        &["--all-authors", "--format", "json", "missing"],
    );
    assert_eq!(failed.status.code(), Some(1));
    let failed_json: serde_json::Value = serde_json::from_slice(&failed.stdout).unwrap();
    assert!(failed_json["results"].as_array().unwrap().is_empty());
    assert_eq!(failed_json["errors"].as_array().unwrap().len(), 1);
}

#[test]
fn json_alias_matches_explicit_json_format() {
    let temp = tempfile::tempdir().unwrap();
    repository(temp.path(), "repo", true);
    let explicit = run(temp.path(), &["--all-authors", "--format", "json"]);
    let alias = run(temp.path(), &["--all-authors", "--json"]);
    assert_eq!(explicit.stdout, alias.stdout);
    assert_eq!(explicit.stderr, alias.stderr);
    assert_eq!(explicit.status.code(), alias.status.code());
}

#[test]
fn serial_and_parallel_collection_have_identical_order_totals_and_failures() {
    let temp = tempfile::tempdir().unwrap();
    for name in ["zeta", "alpha", "middle"] {
        repository(temp.path(), name, true);
    }
    let serial = run(
        temp.path(),
        &[
            "--all-authors",
            "--show-all",
            "--format",
            "json",
            "--jobs",
            "1",
            "zeta",
            "missing",
            "alpha",
            "middle",
        ],
    );
    let parallel = run(
        temp.path(),
        &[
            "--all-authors",
            "--show-all",
            "--format",
            "json",
            "--jobs",
            "4",
            "zeta",
            "missing",
            "alpha",
            "middle",
        ],
    );

    assert_eq!(serial.status.code(), Some(1));
    assert_eq!(parallel.status.code(), Some(1));
    assert_eq!(serial.stdout, parallel.stdout);
    assert_eq!(serial.stderr, parallel.stderr);
    let value: serde_json::Value = serde_json::from_slice(&parallel.stdout).unwrap();
    let names = value["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|result| {
            Path::new(result["repo"].as_str().unwrap())
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect::<Vec<_>>();
    assert_eq!(names, ["alpha", "middle", "zeta"]);
    assert_eq!(value["totals"]["commits"], 3);
}

#[test]
fn a_first_sorted_missing_path_does_not_hide_valid_results() {
    let temp = tempfile::tempdir().unwrap();
    repository(temp.path(), "z-valid", true);
    let output = run(
        temp.path(),
        &["--all-authors", "--format", "json", "a-missing", "z-valid"],
    );

    assert_eq!(output.status.code(), Some(1));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["results"].as_array().unwrap().len(), 1);
    assert_eq!(value["results"][0]["commits"], 1);
    assert_eq!(value["errors"].as_array().unwrap().len(), 1);
}
