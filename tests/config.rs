use std::fs;
use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use clap::Parser;
use git_reckon::cli::{Cli, OutputFormat};
use git_reckon::config::load_settings;
use git_reckon::model::AuthorMode;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2024, 2, 15).unwrap()
}

fn parse(args: &[&str]) -> Cli {
    Cli::try_parse_from(std::iter::once("git-reckon").chain(args.iter().copied())).unwrap()
}

#[test]
fn missing_default_configuration_uses_working_directory_defaults() {
    let temp = tempfile::tempdir().unwrap();
    let settings = load_settings(&parse(&[]), temp.path(), today()).unwrap();

    assert_eq!(settings.config_path, None);
    assert_eq!(settings.root, temp.path());
    assert!(settings.includes.is_empty());
    assert_eq!(settings.author_mode, AuthorMode::PerRepository);
}

#[test]
fn loads_legacy_config_but_prefers_the_renamed_file() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join(".gitstats.toml"), "format = 'csv'\n").unwrap();

    let legacy = load_settings(&parse(&[]), temp.path(), today()).unwrap();
    assert_eq!(legacy.output_format, OutputFormat::Csv);
    assert_eq!(
        legacy.config_path.as_deref(),
        Some(temp.path().join(".gitstats.toml").as_path())
    );

    fs::write(temp.path().join(".git-reckon.toml"), "format = 'tsv'\n").unwrap();
    let renamed = load_settings(&parse(&[]), temp.path(), today()).unwrap();
    assert_eq!(renamed.output_format, OutputFormat::Tsv);
    assert_eq!(
        renamed.config_path.as_deref(),
        Some(temp.path().join(".git-reckon.toml").as_path())
    );
}

#[test]
fn tsv_is_valid_in_configuration_and_the_cli_alias_overrides_it() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join(".git-reckon.toml"), "format = 'tsv'\n").unwrap();

    let configured = load_settings(&parse(&[]), temp.path(), today()).unwrap();
    assert_eq!(configured.output_format, OutputFormat::Tsv);
    let overridden = load_settings(&parse(&["--json"]), temp.path(), today()).unwrap();
    assert_eq!(overridden.output_format, OutputFormat::Json);
}

#[test]
fn loads_relative_root_and_typed_values_from_default_file() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(
        temp.path().join(".git-reckon.toml"),
        r#"
root = "repos"
repositories = ["one"]
include = ["nested/*"]
exclude = ["archive/*"]
exclude_extensions = ["JSON"]
month = "2024-01"
author = "person@example.com"
show_all = true
format = "json"
jobs = 3
"#,
    )
    .unwrap();

    let settings = load_settings(&parse(&[]), temp.path(), today()).unwrap();
    assert_eq!(settings.root, temp.path().join("repos"));
    assert_eq!(settings.repositories, [PathBuf::from("one")]);
    assert_eq!(settings.includes, ["nested/*"]);
    assert_eq!(settings.excluded_repos, ["archive/*"]);
    assert_eq!(settings.excluded_extensions, [".json"]);
    assert_eq!(settings.range.start, "2024-01-01");
    assert_eq!(
        settings.author_mode,
        AuthorMode::Pattern("person@example.com".into())
    );
    assert!(settings.show_all);
    assert_eq!(settings.output_format, OutputFormat::Json);
    assert_eq!(settings.jobs.unwrap().get(), 3);
}

#[test]
fn cli_scalars_override_and_lists_extend_configuration() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(
        temp.path().join(".git-reckon.toml"),
        r#"
root = "configured"
repositories = ["configured-repo"]
include = ["configured/*"]
exclude = ["old/*"]
author = "configured@example.com"
format = "pretty"
jobs = 2
"#,
    )
    .unwrap();
    let cli = parse(&[
        "--root",
        "cli-root",
        "--include",
        "cli/*",
        "--exclude",
        "tmp/*",
        "--all-authors",
        "--format",
        "text",
        "--jobs",
        "4",
        "cli-repo",
    ]);

    let settings = load_settings(&cli, temp.path(), today()).unwrap();
    assert_eq!(settings.root, temp.path().join("cli-root"));
    assert_eq!(settings.repositories, [PathBuf::from("cli-repo")]);
    assert_eq!(settings.includes, ["configured/*", "cli/*"]);
    assert_eq!(settings.excluded_repos, ["old/*", "tmp/*"]);
    assert_eq!(settings.author_mode, AuthorMode::All);
    assert_eq!(settings.output_format, OutputFormat::Text);
    assert_eq!(settings.jobs.unwrap().get(), 4);
}

#[test]
fn explicit_config_may_live_outside_the_working_directory() {
    let cwd = tempfile::tempdir().unwrap();
    let config_dir = tempfile::tempdir().unwrap();
    let config_path = config_dir.path().join("settings.toml");
    fs::write(&config_path, "root = 'repos'\n").unwrap();
    let cli = parse(&["--config", config_path.to_str().unwrap()]);

    let settings = load_settings(&cli, cwd.path(), today()).unwrap();
    assert_eq!(settings.root, config_dir.path().join("repos"));
}

#[test]
fn no_config_ignores_even_a_malformed_default_file() {
    let temp = tempfile::tempdir().unwrap();
    fs::write(temp.path().join(".git-reckon.toml"), "not = [valid").unwrap();

    let settings = load_settings(&parse(&["--no-config"]), temp.path(), today()).unwrap();
    assert_eq!(settings.config_path, None);
}

#[test]
fn reports_file_and_field_context_for_invalid_configuration() {
    let cases = [
        ("unknown = true\n", "unknown field"),
        ("jobs = 0\n", "field jobs must be greater"),
        (
            "author = 'a'\nall_authors = true\n",
            "fields author and all_authors cannot be used together",
        ),
        ("include = ['[']\n", "invalid field include pattern"),
    ];
    for (contents, expected) in cases {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(".git-reckon.toml");
        fs::write(&path, contents).unwrap();
        let error = load_settings(&parse(&[]), temp.path(), today()).unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
        assert!(
            error.to_string().contains(path.to_str().unwrap()),
            "{error}"
        );
    }

    let semantic_cases = [
        ("exclude_extensions = ['../json']\n", "exclude_extensions"),
        ("month = '2024-13'\n", "field month"),
    ];
    for (contents, expected) in semantic_cases {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(".git-reckon.toml");
        fs::write(&path, contents).unwrap();
        let error = load_settings(&parse(&[]), temp.path(), today()).unwrap_err();
        assert!(error.to_string().contains(expected), "{error}");
        assert!(
            error.to_string().contains(path.to_str().unwrap()),
            "{error}"
        );
    }

    let temp = tempfile::tempdir().unwrap();
    let missing = temp.path().join("missing.toml");
    let error = load_settings(
        &parse(&["--config", missing.to_str().unwrap()]),
        Path::new("/"),
        today(),
    )
    .unwrap_err();
    assert!(error.to_string().contains(missing.to_str().unwrap()));
}

#[test]
fn cli_semantic_errors_do_not_blame_a_valid_config_file() {
    let cases: &[&[&str]] = &[
        &["--include", "["],
        &["--exclude-extension", "../json"],
        &["--author", "   "],
        &["--month", "2024-13"],
    ];
    for args in cases {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(".git-reckon.toml");
        fs::write(&path, "jobs = 2\n").unwrap();
        let error = load_settings(&parse(args), temp.path(), today()).unwrap_err();
        assert!(
            !error.to_string().contains(path.to_str().unwrap()),
            "{error}"
        );
        assert!(
            error.to_string().contains("CLI") || error.to_string().contains("CLI --"),
            "{error}"
        );
    }
}
