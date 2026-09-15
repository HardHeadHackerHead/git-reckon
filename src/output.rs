use std::fmt::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::cli::DateRange;
use crate::model::{AuthorMode, RepositoryStats, Totals};
use crate::runner::{Diagnostic, RunOutcome};

#[derive(Debug, Clone)]
pub struct Report<'a> {
    pub range: &'a DateRange,
    pub author_mode: &'a AuthorMode,
    pub excluded_repos: &'a [String],
    pub excluded_extensions: &'a [String],
    pub results: &'a [RepositoryStats],
    pub show_all: bool,
}

pub fn render_pretty(report: &Report<'_>, current_dir: &Path) -> String {
    let visible = report
        .results
        .iter()
        .filter(|result| report.show_all || result.commits > 0)
        .collect::<Vec<_>>();
    let mut rows = vec![vec![
        "Project".to_owned(),
        "Commits".to_owned(),
        "Files".to_owned(),
        "Insertions".to_owned(),
        "Deletions".to_owned(),
        "Changed lines".to_owned(),
    ]];
    rows.extend(visible.into_iter().map(|result| {
        vec![
            display_repo(&result.repo, current_dir),
            humanize(result.commits),
            humanize(result.files),
            format!("+{}", humanize(result.insertions)),
            format!("-{}", humanize(result.deletions)),
            humanize(result.changed_lines()),
        ]
    }));

    let mut output = String::from("Repository Stats\n");
    output.push_str(&render_table(&rows));
    writeln!(output, "Range: {}", filter_summary(report)).expect("writing to a String cannot fail");

    if !report.results.is_empty() {
        let totals = Totals::from_results(report.results);
        writeln!(output, "\nTotal").expect("writing to a String cannot fail");
        writeln!(
            output,
            "{} {}. {} {}. {} changed lines.",
            totals.active_projects,
            pluralize(totals.active_projects, "project"),
            humanize(totals.commits),
            pluralize(totals.commits, "commit"),
            humanize(totals.changed_lines()),
        )
        .expect("writing to a String cannot fail");
        writeln!(
            output,
            "+{} / -{} in {} {}",
            humanize(totals.insertions),
            humanize(totals.deletions),
            humanize(totals.files),
            pluralize(totals.files, "file"),
        )
        .expect("writing to a String cannot fail");
    }
    output
}

pub fn render_csv(report: &Report<'_>, current_dir: &Path) -> String {
    render_delimited(report, current_dir, ',')
}

pub fn render_tsv(report: &Report<'_>, current_dir: &Path) -> String {
    render_delimited(report, current_dir, '\t')
}

fn render_delimited(report: &Report<'_>, current_dir: &Path, delimiter: char) -> String {
    let mut output = String::new();
    push_delimited_row(
        &mut output,
        &[
            "repo",
            "commits",
            "files",
            "insertions",
            "deletions",
            "changed_lines",
        ],
        delimiter,
    );

    for result in report
        .results
        .iter()
        .filter(|result| report.show_all || result.commits > 0)
    {
        let path = absolute_repo(&result.repo, current_dir);
        push_delimited_row(
            &mut output,
            &[
                path.to_string_lossy().as_ref(),
                &result.commits.to_string(),
                &result.files.to_string(),
                &result.insertions.to_string(),
                &result.deletions.to_string(),
                &result.changed_lines().to_string(),
            ],
            delimiter,
        );
    }

    if !report.results.is_empty() {
        let totals = Totals::from_results(report.results);
        push_delimited_row(
            &mut output,
            &[
                &format!(
                    "TOTAL ({} {} with changes)",
                    totals.active_projects,
                    pluralize(totals.active_projects, "project")
                ),
                &totals.commits.to_string(),
                &totals.files.to_string(),
                &totals.insertions.to_string(),
                &totals.deletions.to_string(),
                &totals.changed_lines().to_string(),
            ],
            delimiter,
        );
    }
    output
}

pub fn render_text(report: &Report<'_>) -> String {
    let mut output = format!(
        "RANGE\t{}\t{}\n",
        escape_text(&report.range.start),
        escape_text(&report.range.end)
    );
    for result in report
        .results
        .iter()
        .filter(|result| report.show_all || result.commits > 0)
    {
        writeln!(
            output,
            "RESULT\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            escape_text(&result.repo.to_string_lossy()),
            escape_text(result.author.as_deref().unwrap_or("")),
            result.commits,
            result.files,
            result.insertions,
            result.deletions,
            result.changed_lines(),
        )
        .expect("writing to a String cannot fail");
    }
    let totals = Totals::from_results(report.results);
    writeln!(
        output,
        "TOTAL\t{}\t{}\t{}\t{}\t{}\t{}",
        totals.active_projects,
        totals.commits,
        totals.files,
        totals.insertions,
        totals.deletions,
        totals.changed_lines(),
    )
    .expect("writing to a String cannot fail");
    output
}

pub fn render_json(
    settings_range: &DateRange,
    author_mode: &AuthorMode,
    excluded_repos: &[String],
    excluded_extensions: &[String],
    show_all: bool,
    outcome: &RunOutcome,
) -> Result<String, serde_json::Error> {
    let envelope = JsonEnvelope {
        schema_version: 1,
        range: settings_range,
        author_mode,
        filters: JsonFilters {
            excluded_repositories: excluded_repos,
            excluded_extensions,
        },
        results: outcome
            .results
            .iter()
            .filter(|result| show_all || result.commits > 0)
            .map(JsonResult::from)
            .collect(),
        totals: JsonTotals::from(outcome.totals),
        errors: &outcome.errors,
        advice: &outcome.advice,
    };
    serde_json::to_string(&envelope).map(|mut output| {
        output.push('\n');
        output
    })
}

#[derive(Serialize)]
struct JsonEnvelope<'a> {
    schema_version: u32,
    range: &'a DateRange,
    author_mode: &'a AuthorMode,
    filters: JsonFilters<'a>,
    results: Vec<JsonResult<'a>>,
    totals: JsonTotals,
    errors: &'a [Diagnostic],
    advice: &'a [Diagnostic],
}

#[derive(Serialize)]
struct JsonFilters<'a> {
    excluded_repositories: &'a [String],
    excluded_extensions: &'a [String],
}

#[derive(Serialize)]
struct JsonResult<'a> {
    repo: &'a Path,
    author: &'a Option<String>,
    commits: u64,
    files: u64,
    insertions: u64,
    deletions: u64,
    changed_lines: u64,
}

impl<'a> From<&'a RepositoryStats> for JsonResult<'a> {
    fn from(result: &'a RepositoryStats) -> Self {
        Self {
            repo: &result.repo,
            author: &result.author,
            commits: result.commits,
            files: result.files,
            insertions: result.insertions,
            deletions: result.deletions,
            changed_lines: result.changed_lines(),
        }
    }
}

#[derive(Serialize)]
struct JsonTotals {
    active_projects: u64,
    commits: u64,
    files: u64,
    insertions: u64,
    deletions: u64,
    changed_lines: u64,
}

impl From<Totals> for JsonTotals {
    fn from(totals: Totals) -> Self {
        Self {
            active_projects: totals.active_projects,
            commits: totals.commits,
            files: totals.files,
            insertions: totals.insertions,
            deletions: totals.deletions,
            changed_lines: totals.changed_lines(),
        }
    }
}

pub fn humanize(value: u64) -> String {
    if value >= 1_000_000 {
        trim_decimal(format!("{:.2}", value as f64 / 1_000_000.0)) + "M"
    } else if value >= 10_000 {
        trim_decimal(format!("{:.2}", value as f64 / 1_000.0)) + "k"
    } else {
        with_thousands_separators(value)
    }
}

fn filter_summary(report: &Report<'_>) -> String {
    let mut summary = format!("{} to {}", report.range.start, report.range.end);
    match report.author_mode {
        AuthorMode::All => summary.push_str("; all authors"),
        AuthorMode::Pattern(author) => {
            write!(summary, "; author={author}").expect("writing to a String cannot fail");
        }
        AuthorMode::PerRepository => summary.push_str("; author=per-repo user.email"),
    }
    if !report.excluded_repos.is_empty() {
        write!(summary, "; excluded={}", report.excluded_repos.join(","))
            .expect("writing to a String cannot fail");
    }
    if !report.excluded_extensions.is_empty() {
        write!(
            summary,
            "; excluded extensions={}",
            report.excluded_extensions.join(",")
        )
        .expect("writing to a String cannot fail");
    }
    summary
}

fn render_table(rows: &[Vec<String>]) -> String {
    let widths = (0..rows[0].len())
        .map(|column| {
            rows.iter()
                .map(|row| row[column].chars().count())
                .max()
                .unwrap()
        })
        .collect::<Vec<_>>();
    let mut output = String::new();
    for (index, row) in rows.iter().enumerate() {
        for (column, value) in row.iter().enumerate() {
            if column > 0 {
                output.push_str(" | ");
            }
            if column == 0 {
                write!(output, "{value:<width$}", width = widths[column])
                    .expect("writing to a String cannot fail");
            } else {
                write!(output, "{value:>width$}", width = widths[column])
                    .expect("writing to a String cannot fail");
            }
        }
        output.push('\n');
        if index == 0 {
            let separator = widths
                .iter()
                .map(|width| "-".repeat(*width))
                .collect::<Vec<_>>()
                .join("-+-");
            writeln!(output, "{separator}").expect("writing to a String cannot fail");
        }
    }
    output
}

fn display_repo(repo: &Path, current_dir: &Path) -> String {
    repo.strip_prefix(current_dir).map_or_else(
        |_| repo.to_string_lossy().into_owned(),
        |path| {
            if path.as_os_str().is_empty() {
                ".".to_owned()
            } else {
                path.to_string_lossy().into_owned()
            }
        },
    )
}

fn absolute_repo(repo: &Path, current_dir: &Path) -> PathBuf {
    if repo.is_absolute() {
        repo.to_path_buf()
    } else {
        current_dir.join(repo)
    }
}

fn push_delimited_row(output: &mut String, fields: &[&str], delimiter: char) {
    for (index, field) in fields.iter().enumerate() {
        if index > 0 {
            output.push(delimiter);
        }
        if field.contains([delimiter, '"', '\n', '\r']) {
            output.push('"');
            output.push_str(&field.replace('"', "\"\""));
            output.push('"');
        } else {
            output.push_str(field);
        }
    }
    output.push('\n');
}

fn pluralize(value: u64, singular: &str) -> String {
    if value == 1 {
        singular.to_owned()
    } else {
        format!("{singular}s")
    }
}

fn trim_decimal(mut value: String) -> String {
    while value.ends_with('0') {
        value.pop();
    }
    if value.ends_with('.') {
        value.pop();
    }
    value
}

fn with_thousands_separators(value: u64) -> String {
    let digits = value.to_string();
    let mut output = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, character) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            output.push(',');
        }
        output.push(character);
    }
    output
}

fn escape_text(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\r', "\\r")
        .replace('\n', "\\n")
}
