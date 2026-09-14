use std::path::{Path, PathBuf};

use gitstats::cli::DateRange;
use gitstats::model::{AuthorMode, RepositoryStats};
use gitstats::output::{Report, humanize, render_csv, render_pretty};

fn results() -> Vec<RepositoryStats> {
    vec![
        RepositoryStats {
            repo: PathBuf::from("/work/alpha"),
            author: Some("person@example.com".to_owned()),
            commits: 2,
            files: 3,
            insertions: 12_345,
            deletions: 5,
        },
        RepositoryStats {
            repo: PathBuf::from("/work/zero"),
            author: None,
            commits: 0,
            files: 0,
            insertions: 0,
            deletions: 0,
        },
    ]
}

fn report<'a>(
    range: &'a DateRange,
    author: &'a AuthorMode,
    results: &'a [RepositoryStats],
) -> Report<'a> {
    Report {
        range,
        author_mode: author,
        excluded_repos: &[],
        excluded_extensions: &[],
        results,
        show_all: false,
    }
}

#[test]
fn pretty_output_hides_zero_commits_but_totals_include_every_result() {
    let range = DateRange {
        start: "2024-01-01".to_owned(),
        end: "2024-02-01".to_owned(),
    };
    let results = results();
    let excluded_repos = vec!["archive/*".to_owned()];
    let excluded_extensions = vec![".json".to_owned()];
    let mut report = report(&range, &AuthorMode::PerRepository, &results);
    report.excluded_repos = &excluded_repos;
    report.excluded_extensions = &excluded_extensions;
    let output = render_pretty(&report, Path::new("/work"));

    assert_eq!(
        output,
        "Repository Stats\n\
Project | Commits | Files | Insertions | Deletions | Changed lines\n\
--------+---------+-------+------------+-----------+--------------\n\
alpha   |       2 |     3 |    +12.35k |        -5 |        12.35k\n\
Range: 2024-01-01 to 2024-02-01; author=per-repo user.email; excluded=archive/*; excluded extensions=.json\n\
\n\
Total\n\
1 project. 2 commits. 12.35k changed lines.\n\
+12.35k / -5 in 3 files\n"
    );
    assert!(!output.contains("zero"));
}

#[test]
fn pretty_show_all_and_author_modes_are_explicit() {
    let range = DateRange {
        start: "yesterday".to_owned(),
        end: "today".to_owned(),
    };
    let results = results();
    let mut all_report = report(&range, &AuthorMode::All, &results);
    all_report.show_all = true;
    let output = render_pretty(&all_report, Path::new("/work"));
    assert!(output.contains("zero"));
    assert!(output.contains("; all authors"));

    let output = render_pretty(
        &report(&range, &AuthorMode::Pattern("a@b".to_owned()), &results),
        Path::new("/work"),
    );
    assert!(output.contains("; author=a@b"));
}

#[test]
fn csv_uses_absolute_paths_escaping_and_a_synthetic_total() {
    let range = DateRange {
        start: "2024-01-01".to_owned(),
        end: "2024-02-01".to_owned(),
    };
    let mut results = results();
    results[0].repo = PathBuf::from("name,with\"quote");
    let excluded_repos = vec!["archive/*".to_owned()];
    let excluded_extensions = vec![".json".to_owned()];
    let mut report = report(&range, &AuthorMode::All, &results);
    report.excluded_repos = &excluded_repos;
    report.excluded_extensions = &excluded_extensions;
    let output = render_csv(&report, Path::new("/work"));

    assert_eq!(
        output,
        "# range: 2024-01-01 to 2024-02-01; excluded=archive/*; excluded extensions=.json\n\
repo,commits,files,insertions,deletions,changed_lines\n\
\"/work/name,with\"\"quote\",2,3,12345,5,12350\n\
TOTAL (1 project with changes),2,3,12345,5,12350\n"
    );
}

#[test]
fn empty_results_have_headers_without_a_total() {
    let range = DateRange {
        start: "start".to_owned(),
        end: "end".to_owned(),
    };
    let report = report(&range, &AuthorMode::All, &[]);
    assert!(!render_pretty(&report, Path::new("/")).contains("Total"));
    assert!(!render_csv(&report, Path::new("/")).contains("TOTAL"));
}

#[test]
fn humanization_matches_python_thresholds_and_pluralization_inputs() {
    assert_eq!(humanize(999), "999");
    assert_eq!(humanize(9_999), "9,999");
    assert_eq!(humanize(10_000), "10k");
    assert_eq!(humanize(12_345), "12.35k");
    assert_eq!(humanize(1_000_000), "1M");
    assert_eq!(humanize(1_250_000), "1.25M");
}
