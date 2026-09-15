use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use clap::Parser;
use git_reckon::cli::{Cli, DateRange, OutputFormat, normalize_extension, resolve_date_range};
use git_reckon::model::AuthorMode;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2024, 2, 15).unwrap()
}

#[test]
fn parses_the_complete_cli_surface() {
    let cli = Cli::try_parse_from([
        "git-reckon",
        "--root",
        "work",
        "--config",
        "settings.toml",
        "--include",
        "nested/*",
        "--exclude",
        "archive/*",
        "--exclude-extension",
        ".JSON",
        "--start",
        "2024-02-02",
        "--end",
        "2024-02-20",
        "--author",
        "person@example.com",
        "--show-all",
        "--json",
        "--jobs",
        "3",
        "repo-one",
    ])
    .unwrap();

    assert_eq!(cli.repos, [PathBuf::from("repo-one")]);
    assert_eq!(cli.includes, ["nested/*"]);
    assert_eq!(cli.excluded_repos, ["archive/*"]);
    assert_eq!(cli.jobs, NonZeroUsize::new(3));
    let validated = cli.validate(Path::new("/tmp/base"), today()).unwrap();
    assert_eq!(validated.root, PathBuf::from("/tmp/base/work"));
    assert_eq!(validated.excluded_extensions, [".json"]);
    assert_eq!(validated.output_format, OutputFormat::Json);
    assert_eq!(
        validated.author_mode,
        AuthorMode::Pattern("person@example.com".to_owned())
    );
}

#[test]
fn defaults_to_the_current_directory_and_current_month() {
    let cli = Cli::try_parse_from(["git-reckon"]).unwrap();
    let validated = cli.validate(Path::new("/tmp/project"), today()).unwrap();

    assert_eq!(validated.root, PathBuf::from("/tmp/project"));
    assert_eq!(
        validated.range,
        DateRange {
            start: "2024-02-01".to_owned(),
            end: "2024-03-01".to_owned(),
        }
    );
    assert_eq!(validated.author_mode, AuthorMode::PerRepository);
    assert_eq!(validated.output_format, OutputFormat::Auto);
}

#[test]
fn handles_december_and_independent_range_overrides() {
    assert_eq!(
        resolve_date_range(Some("2024-12"), Some("last Friday"), None, today()).unwrap(),
        DateRange {
            start: "last Friday".to_owned(),
            end: "2025-01-01".to_owned(),
        }
    );
    assert_eq!(
        resolve_date_range(Some("2024-12"), None, Some("tomorrow"), today()).unwrap(),
        DateRange {
            start: "2024-12-01".to_owned(),
            end: "tomorrow".to_owned(),
        }
    );
}

#[test]
fn rejects_invalid_months_extensions_and_conflicts() {
    assert!(resolve_date_range(Some("2024-13"), None, None, today()).is_err());
    assert!(resolve_date_range(Some("24-02"), None, None, today()).is_err());
    assert!(normalize_extension(".").is_err());
    assert!(normalize_extension("../json").is_err());
    assert_eq!(normalize_extension(".tar.GZ").unwrap(), ".tar.gz");
    let empty_author = Cli::try_parse_from(["git-reckon", "--author", "   "]).unwrap();
    assert!(empty_author.validate(Path::new("."), today()).is_err());
    assert!(Cli::try_parse_from(["git-reckon", "--author", "a", "--all-authors"]).is_err());
    assert!(Cli::try_parse_from(["git-reckon", "--config", "a", "--no-config"]).is_err());
    assert!(Cli::try_parse_from(["git-reckon", "--cutoff", "2024-01-01"]).is_err());
    assert!(Cli::try_parse_from(["git-reckon", "--jobs", "0"]).is_err());
}

#[test]
fn csv_json_and_explicit_formats_do_not_conflict_silently() {
    assert!(Cli::try_parse_from(["git-reckon", "--csv", "--json"]).is_err());
    assert!(Cli::try_parse_from(["git-reckon", "--csv", "--format", "text"]).is_err());
    assert!(Cli::try_parse_from(["git-reckon", "--json", "--format", "text"]).is_err());
    assert!(Cli::try_parse_from(["git-reckon", "--tsv", "--csv"]).is_err());
    assert!(Cli::try_parse_from(["git-reckon", "--tsv", "--json"]).is_err());
    assert!(Cli::try_parse_from(["git-reckon", "--tsv", "--format", "text"]).is_err());
    let csv = Cli::try_parse_from(["git-reckon", "--csv"]).unwrap();
    assert_eq!(
        csv.validate(Path::new("."), today()).unwrap().output_format,
        OutputFormat::Csv
    );
    let tsv = Cli::try_parse_from(["git-reckon", "--tsv"]).unwrap();
    assert_eq!(
        tsv.validate(Path::new("."), today()).unwrap().output_format,
        OutputFormat::Tsv
    );
}
