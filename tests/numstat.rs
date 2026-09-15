mod support;

use std::path::PathBuf;

use git_reckon::git::{collect_repository_stats, numstat_for_revisions, select_revisions};
use git_reckon::model::{RepositoryStats, Totals};
use support::GitFixture;

#[test]
fn counts_each_changed_file_occurrence_and_binary_rows() {
    let fixture = GitFixture::new();
    fixture.commit_file(
        "repeat.txt",
        b"one\n",
        "2024-01-02T12:00:00+00:00",
        "Fixture User",
        "fixture@example.com",
        "first",
    );
    fixture.commit_file(
        "repeat.txt",
        b"one\ntwo\n",
        "2024-01-03T12:00:00+00:00",
        "Fixture User",
        "fixture@example.com",
        "second",
    );
    fixture.commit_file(
        "asset.bin",
        b"\0\x01\x02",
        "2024-01-04T12:00:00+00:00",
        "Fixture User",
        "fixture@example.com",
        "binary",
    );
    let revisions = select_revisions(
        fixture.path(),
        "2024-01-01",
        "2024-02-01",
        Some("fixture@example.com"),
    )
    .unwrap();

    let stats = numstat_for_revisions(fixture.path(), &revisions, &[]).unwrap();
    assert_eq!(stats.files, 3);
    assert_eq!(stats.insertions, 2);
    assert_eq!(stats.deletions, 0);
}

#[test]
fn handles_renames_nested_paths_and_case_insensitive_extension_exclusions() {
    let fixture = GitFixture::new();
    fixture.commit_file(
        "nested/data.JSON",
        b"one\ntwo\n",
        "2024-01-02T12:00:00+00:00",
        "Fixture User",
        "fixture@example.com",
        "json",
    );
    fixture.commit_file(
        "keep.rs",
        b"fn main() {}\n",
        "2024-01-03T12:00:00+00:00",
        "Fixture User",
        "fixture@example.com",
        "rust",
    );
    fixture.rename_and_commit("keep.rs", "src/keep.rs", "2024-01-04T12:00:00+00:00");
    fixture.commit_file(
        "notes.TXT",
        b"note\n",
        "2024-01-05T12:00:00+00:00",
        "Fixture User",
        "fixture@example.com",
        "text",
    );
    let revisions = select_revisions(fixture.path(), "2024-01-01", "2024-02-01", None).unwrap();
    let stats = numstat_for_revisions(
        fixture.path(),
        &revisions,
        &[".json".to_owned(), ".txt".to_owned()],
    )
    .unwrap();

    assert_eq!(stats.files, 2);
    assert_eq!(stats.insertions, 1);
    assert_eq!(stats.deletions, 0);
}

#[test]
fn empty_commits_keep_commit_counts_without_file_occurrences() {
    let fixture = GitFixture::new();
    fixture.commit_empty("2024-01-02T12:00:00+00:00");
    let stats = collect_repository_stats(
        fixture.path(),
        PathBuf::from("fixture"),
        "2024-01-01",
        "2024-02-01",
        None,
        &[],
    )
    .unwrap();

    assert_eq!(stats.commits, 1);
    assert_eq!(stats.files, 0);
    assert_eq!(Totals::from_results(&[stats]).active_projects, 0);
}

#[test]
fn merge_commits_follow_git_show_numstat_semantics() {
    let fixture = GitFixture::new();
    fixture.commit_file(
        "base.txt",
        b"base\n",
        "2024-01-02T12:00:00+00:00",
        "Fixture User",
        "fixture@example.com",
        "base",
    );
    let main_branch = fixture.git_stdout(["branch", "--show-current"]);
    fixture.git_ok(["checkout", "--quiet", "-b", "feature"]);
    fixture.commit_file(
        "feature.txt",
        b"feature\n",
        "2024-01-03T12:00:00+00:00",
        "Fixture User",
        "fixture@example.com",
        "feature",
    );
    fixture.git_ok(["checkout", "--quiet", main_branch.trim()]);
    fixture.commit_file(
        "main.txt",
        b"main\n",
        "2024-01-04T12:00:00+00:00",
        "Fixture User",
        "fixture@example.com",
        "main",
    );
    fixture.git_ok([
        "-c",
        "commit.gpgsign=false",
        "-c",
        "core.hooksPath=/dev/null",
        "merge",
        "--quiet",
        "--no-edit",
        "--no-ff",
        "feature",
    ]);
    let revisions = fixture
        .git_stdout(["rev-list", "HEAD"])
        .lines()
        .map(str::to_owned)
        .collect::<Vec<_>>();

    let stats = numstat_for_revisions(fixture.path(), &revisions, &[]).unwrap();
    assert_eq!(revisions.len(), 4);
    assert_eq!(stats.files, 4);
    assert_eq!(stats.insertions, 4);
}

#[test]
fn combined_totals_sum_repository_results() {
    let results = [
        RepositoryStats {
            repo: PathBuf::from("one"),
            author: None,
            commits: 2,
            files: 3,
            insertions: 5,
            deletions: 2,
        },
        RepositoryStats {
            repo: PathBuf::from("two"),
            author: Some("person@example.com".to_owned()),
            commits: 1,
            files: 1,
            insertions: 0,
            deletions: 4,
        },
    ];

    let totals = Totals::from_results(&results);
    assert_eq!(totals.active_projects, 2);
    assert_eq!(totals.commits, 3);
    assert_eq!(totals.files, 4);
    assert_eq!(totals.insertions, 5);
    assert_eq!(totals.deletions, 6);
    assert_eq!(totals.changed_lines(), 11);
}
