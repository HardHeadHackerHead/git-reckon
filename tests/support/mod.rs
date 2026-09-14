#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

pub struct GitFixture {
    _temp: TempDir,
    repo: PathBuf,
}

impl GitFixture {
    pub fn new() -> Self {
        let temp = tempfile::tempdir().expect("create fixture directory");
        let repo = temp.path().join("repo");
        fs::create_dir(&repo).expect("create fixture repository");
        let fixture = Self { _temp: temp, repo };
        fixture.git_ok(["init", "--quiet"]);
        fixture.git_ok(["config", "user.name", "Fixture User"]);
        fixture.git_ok(["config", "user.email", "fixture@example.com"]);
        fixture
    }

    pub fn path(&self) -> &Path {
        &self.repo
    }

    pub fn commit_file(
        &self,
        path: &str,
        contents: &[u8],
        timestamp: &str,
        author_name: &str,
        author_email: &str,
        message: &str,
    ) {
        let target = self.repo.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).expect("create fixture file parent");
        }
        fs::write(&target, contents).expect("write fixture file");
        self.git_ok(["add", "--", path]);

        let output = Command::new("git")
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "core.hooksPath=/dev/null",
                "commit",
                "--quiet",
                "-m",
                message,
            ])
            .current_dir(&self.repo)
            .env("GIT_AUTHOR_NAME", author_name)
            .env("GIT_AUTHOR_EMAIL", author_email)
            .env("GIT_AUTHOR_DATE", timestamp)
            .env("GIT_COMMITTER_NAME", author_name)
            .env("GIT_COMMITTER_EMAIL", author_email)
            .env("GIT_COMMITTER_DATE", timestamp)
            .output()
            .expect("run git commit");
        assert_command_ok(&output, "git commit");
    }

    pub fn rename_and_commit(&self, from: &str, to: &str, timestamp: &str) {
        if let Some(parent) = self.repo.join(to).parent() {
            fs::create_dir_all(parent).expect("create rename parent");
        }
        self.git_ok(["mv", from, to]);
        self.commit(timestamp, "rename fixture file", false);
    }

    pub fn commit_empty(&self, timestamp: &str) {
        self.commit(timestamp, "empty fixture commit", true);
    }

    fn commit(&self, timestamp: &str, message: &str, allow_empty: bool) {
        let mut command = Command::new("git");
        command.args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "--quiet",
            "-m",
            message,
        ]);
        if allow_empty {
            command.arg("--allow-empty");
        }
        let output = command
            .current_dir(&self.repo)
            .env("GIT_AUTHOR_NAME", "Fixture User")
            .env("GIT_AUTHOR_EMAIL", "fixture@example.com")
            .env("GIT_AUTHOR_DATE", timestamp)
            .env("GIT_COMMITTER_NAME", "Fixture User")
            .env("GIT_COMMITTER_EMAIL", "fixture@example.com")
            .env("GIT_COMMITTER_DATE", timestamp)
            .output()
            .expect("run git commit");
        assert_command_ok(&output, "git commit");
    }

    pub fn git_stdout<const N: usize>(&self, args: [&str; N]) -> String {
        let output = self.git(args);
        assert_command_ok(&output, "git command");
        String::from_utf8(output.stdout).expect("git output is UTF-8")
    }

    pub fn git_ok<const N: usize>(&self, args: [&str; N]) {
        let output = self.git(args);
        assert_command_ok(&output, "git command");
    }

    fn git<const N: usize>(&self, args: [&str; N]) -> Output {
        Command::new("git")
            .args(args)
            .current_dir(&self.repo)
            .output()
            .expect("run git")
    }
}

fn assert_command_ok(output: &Output, context: &str) {
    assert!(
        output.status.success(),
        "{context} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}
