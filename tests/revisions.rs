mod support;

use git_reckon::git::{
    configured_author_email, has_head, resolve_date_range, select_revisions,
    select_revisions_resolved,
};
use support::GitFixture;

#[test]
fn empty_repository_has_no_head_or_revisions() {
    let fixture = GitFixture::new();

    assert!(!has_head(fixture.path()).unwrap());
    assert!(
        select_revisions(fixture.path(), "2024-01-01", "2024-02-01", None)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn selects_only_revisions_inside_the_requested_range() {
    let fixture = GitFixture::new();
    fixture.commit_file(
        "old.txt",
        b"old\n",
        "2024-01-15T12:00:00+00:00",
        "First Author",
        "first@example.com",
        "old",
    );
    fixture.commit_file(
        "start.txt",
        b"start\n",
        "2024-02-01T00:00:00+00:00",
        "First Author",
        "first@example.com",
        "start",
    );
    fixture.commit_file(
        "inside.txt",
        b"inside\n",
        "2024-02-15T12:00:00+00:00",
        "Second Author",
        "second@example.com",
        "inside",
    );
    fixture.commit_file(
        "end.txt",
        b"end\n",
        "2024-03-01T00:00:00+00:00",
        "Second Author",
        "second@example.com",
        "end",
    );

    let revisions = select_revisions(
        fixture.path(),
        "2024-02-01T00:00:00+00:00",
        "2024-03-01T00:00:00+00:00",
        None,
    )
    .unwrap();
    let subjects: Vec<_> = revisions
        .iter()
        .map(|revision| {
            fixture
                .git_stdout(["show", "-s", "--format=%s", revision])
                .trim()
                .to_owned()
        })
        .collect();
    assert_eq!(subjects, ["inside", "start"]);
}

#[test]
fn a_resolved_range_can_be_reused_without_changing_selection() {
    let fixture = GitFixture::new();
    fixture.commit_file(
        "one.txt",
        b"one\n",
        "2024-01-10T12:00:00+00:00",
        "Fixture User",
        "fixture@example.com",
        "one",
    );
    let range = resolve_date_range(fixture.path(), "2024-01-01", "2024-02-01").unwrap();

    assert_eq!(
        select_revisions_resolved(fixture.path(), &range, None).unwrap(),
        select_revisions(fixture.path(), "2024-01-01", "2024-02-01", None).unwrap()
    );
}

#[test]
fn accepts_flexible_git_date_expressions() {
    let fixture = GitFixture::new();
    fixture.commit_file(
        "dated.txt",
        b"dated\n",
        "2024-02-10T12:00:00+00:00",
        "Author",
        "author@example.com",
        "dated",
    );

    assert!(select_revisions(fixture.path(), "never", "tomorrow 23:59:59", None).is_ok());
}

#[test]
fn filters_revisions_with_git_author_patterns() {
    let fixture = GitFixture::new();
    fixture.commit_file(
        "one.txt",
        b"one\n",
        "2024-02-10T12:00:00+00:00",
        "First Author",
        "first@example.com",
        "first",
    );
    fixture.commit_file(
        "two.txt",
        b"two\n",
        "2024-02-11T12:00:00+00:00",
        "Second Author",
        "second@example.com",
        "second",
    );

    let revisions = select_revisions(
        fixture.path(),
        "2024-02-01",
        "2024-03-01",
        Some("first@example.com"),
    )
    .unwrap();
    assert_eq!(revisions.len(), 1);
    assert_eq!(
        fixture.git_stdout(["show", "-s", "--format=%ae", &revisions[0]]),
        "first@example.com\n"
    );
}

#[test]
fn reads_effective_repository_email_and_handles_blank_values() {
    let fixture = GitFixture::new();
    assert_eq!(
        configured_author_email(fixture.path()).unwrap().as_deref(),
        Some("fixture@example.com")
    );

    fixture.git_stdout(["config", "user.email", ""]);
    assert_eq!(configured_author_email(fixture.path()).unwrap(), None);
}

#[test]
fn reports_repository_context_for_invalid_paths() {
    let fixture = GitFixture::new();
    let missing = fixture.path().join("missing");
    let error = select_revisions(&missing, "2024-02-01", "2024-03-01", None).unwrap_err();
    let message = error.to_string();
    assert!(message.contains(&missing.display().to_string()));
    assert!(message.contains("could not execute git"));
}

#[test]
fn rejects_empty_dates_and_reversed_ranges() {
    let fixture = GitFixture::new();
    fixture.commit_file(
        "dated.txt",
        b"dated\n",
        "2024-02-10T12:00:00+00:00",
        "Author",
        "author@example.com",
        "dated",
    );

    let invalid = select_revisions(fixture.path(), "", "2024-03-01", None).unwrap_err();
    assert!(invalid.to_string().contains("cannot be empty"));

    let reversed = select_revisions(fixture.path(), "2024-03-01", "2024-02-01", None).unwrap_err();
    assert!(reversed.to_string().contains("start must be earlier"));
}
