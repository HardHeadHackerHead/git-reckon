mod support;

use support::GitFixture;

#[test]
fn fixture_creates_commits_with_fixed_identity_and_time() {
    let fixture = GitFixture::new();
    fixture.commit_file(
        "nested/example.txt",
        b"hello\n",
        "2024-02-03T04:05:06+00:00",
        "Example Author",
        "author@example.com",
        "add example",
    );

    assert_eq!(
        fixture.git_stdout(["log", "-1", "--format=%aI|%an|%ae|%s"]),
        "2024-02-03T04:05:06Z|Example Author|author@example.com|add example\n"
    );
    assert!(fixture.path().join("nested/example.txt").is_file());
}
