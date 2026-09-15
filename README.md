# gitstats

`gitstats` reports commit and changed-line statistics across Git repositories.
It is a standalone Rust CLI. It does not require Python.

The current directory is the default root. The binary contains no repository policy.
Paths, include rules, and exclusions come from CLI options or `.gitstats.toml`.

## Install

Install the current checkout:

```console
just install
gitstats --help
```

Run inside one repository:

```console
cd /path/to/project
gitstats
```

Run inside a directory of repositories:

```console
cd /path/to/projects
gitstats --all-authors
```

If the root is a repository, `gitstats` selects that repository. Otherwise, it scans direct child directories.
Both `.git` files and `.git` directories identify repositories.

## Repository selection

Positional repository paths replace automatic discovery. Relative paths resolve below the selected root.

```console
gitstats --root /path/to/projects api web
gitstats --root /path/to/projects ~/work/external-repo
```

Nested repositories require explicit include globs. Include and exclusion options can repeat.

```console
gitstats --include 'teams/*' --include 'plugins/*' --exclude-repo 'archive/*'
```

Selection is sorted and deduplicated before Git runs. Exclusions match normalized paths and glob patterns.

## Configuration

`gitstats` loads `.gitstats.toml` only from the process working directory by default.
Use `--config PATH` for another file. Use `--no-config` to disable configuration.

```toml
root = "."
repositories = []
include = ["teams/*", "plugins/*"]
exclude = ["archive/*"]
exclude_extensions = ["json", ".lock"]

month = "2026-09"
all_authors = true
show_all = false
format = "pretty"
jobs = 8
```

A configured relative root resolves from the configuration file directory.
CLI scalar values override configured scalar values. Repeatable CLI lists extend configured lists.
Unknown fields, invalid types, and conflicting author settings are errors.

Available scalar fields also include `start`, `end`, and `author`.
`author` and `all_authors` cannot both be active in one source.

## Dates and authors

`--month YYYY-MM` defaults to the current local month. It selects a half-open calendar range.
The range starts at the first day. It ends before the first day of the next month.

```console
gitstats --month 2026-09
gitstats --start '2 weeks ago' --end today
```

`--start` and `--end` independently replace month boundaries. Nonempty values use Git's date parser.

`--author PATTERN` applies one Git author pattern. `--all-authors` disables author filtering.
The default reads each repository's effective `user.email` value.
A missing email emits a warning and includes all authors for that repository.

## File filters and visibility

Extension exclusions remove matching file and line counts. They do not remove commits.
Matching is case-insensitive and supports compound suffixes.

```console
gitstats --exclude-extension json --exclude-extension generated.rs
```

Output hides repositories with zero selected commits by default. `--show-all` displays them.
Totals always include every successful repository. An active project has at least one file occurrence.

## Output

`auto` selects a table on a terminal and concise text through a pipe.
Explicit formats are `pretty`, `text`, `json`, `csv`, and `tsv`.

```console
gitstats --format pretty
gitstats --format text | sed -n '1,5p'
gitstats --format json | jq '.totals'
gitstats --format csv > monthly-stats.csv
gitstats --format tsv > monthly-stats.tsv
```

Text output uses escaped, tab-separated records named `RANGE`, `RESULT`, and `TOTAL`.
JSON uses a versioned object envelope. It includes results, totals, filters, errors, and advice.
CSV and TSV start with a standard header row.
They end with a synthetic `TOTAL` row when at least one repository succeeds.
This makes their output ready for parsers without removing a metadata comment first.

`--csv`, `--tsv`, and `--json` are visible aliases for their matching formats.

Repository failures go to stderr. Successful results still go to stdout.
Any repository failure returns status 1. Configuration and discovery errors return status 2.
Empty discovery is a successful report with zero totals.

## Parallel collection

Git work runs concurrently across repositories and large revision sets.
The default uses available parallelism, capped at eight workers.
Use `--jobs 1` for serial execution. Output order and totals remain deterministic for every job count.

## Monthly report workflow

Run the command from the repository collection root:

```console
gitstats --month 2026-09 --all-authors --format csv > stats-2026-09.csv
```

Put local nested paths and exclusions in that root's `.gitstats.toml`.
The executable needs no machine-specific source directory.

## Migration from `combined_range_stats.py`

The Rust tool retains revision, author, numstat, visibility, and total behavior.
CSV no longer includes the Python script's leading metadata comment.
It removes the fixed `/home/bob/src` root and the built-in nested repository list.
Configure those choices locally when they are still useful.

The Rust tool intentionally rejects `--cutoff`. That option worked around an old Maw timestamp bug.
Normal requested ranges now contain all valid commits, so the workaround must not alter totals.

See [the compatibility contract](docs/compatibility.md) and [parity evidence](docs/parity.md) for details.
