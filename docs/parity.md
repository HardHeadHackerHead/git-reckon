# Parity evidence

This report records the final replacement checks on 2026-09-14.
Live repository history can change after this snapshot.

## Fixed fixtures

`just check` executed the deterministic fixtures in `tests/`.
The fixtures use fixed author identities and timestamps.

The numstat fixture selected three commits. Rust reported three file occurrences, two insertions, and zero deletions.
One binary row counted as a file and added zero lines.

The filter fixture used nested upper-case `.JSON` and `.TXT` paths.
Two exclusions preserved all four commits. They retained two Rust file occurrences and one insertion.

The empty-commit fixture reported one commit and zero files. It reported zero active projects.
The merge fixture followed the baseline `git show --numstat --stdin` behavior exactly.

Other fixtures verified adjacent half-open ranges, author patterns, totals, visibility, errors, and output escaping.

## Selected live repositories

The comparison used the normal range from 2026-09-01 through 2026-10-01.
It selected `gitstats`, `maw`, and `rite`, with all authors.

The Python baseline command was:

```console
uv run combined_range_stats.py --csv --all-authors \
  --start 2026-09-01 --end 2026-10-01 gitstats maw rite
```

The Rust command was:

```console
git reckon --no-config --root /home/bob/src --format csv --all-authors \
  --start 2026-09-01 --end 2026-10-01 gitstats maw rite
```

At that snapshot, before the clean CSV change, `diff -u` produced no output.
Both tools reported these exact data rows:

```csv
repo,commits,files,insertions,deletions,changed_lines
/home/bob/src/gitstats,13,91,6855,69,6924
/home/bob/src/maw,5,33,997,564,1561
/home/bob/src/rite,2,13,291,474,765
TOTAL (3 projects with changes),20,137,8143,1107,9250
```

The same comparison passed with `--exclude-extension json`.
That live selection contained no matching JSON changes, so its totals stayed unchanged.

## Initial parallel parity and benchmark

Serial and eight-worker release runs scanned the direct repositories below `/home/bob/src`.
Both runs used all authors and the same September 2026 range.

Their JSON files matched byte-for-byte. The first snapshot had 29 visible repositories and zero errors.
It reported 1,052 commits and 718,520 changed lines.

The serial run took 5.31 seconds. The eight-worker run took 3.18 seconds.
A separate reviewer reproduced parity after live history changed.
That run took 4.029 seconds serially and 2.864 seconds with eight workers.

These timings measure one mutable workstation snapshot. They are evidence, not a permanent performance guarantee.

## Accelerated benchmark

The follow-up profile used ten stable repositories and the same September range.
It selected all authors and included hidden zero-commit rows.
Five release runs followed one warm-up run for each job count.

Before revision-level parallelism, the mean was 3.545 seconds with one job.
The mean was 3.312 seconds with eight jobs.
After the change, the means were 3.491 seconds and 0.723 seconds.
The default eight-job run used 78.2 percent less wall time, which is a 4.58 times speedup.

The before and after JSON reports matched byte-for-byte.
Independent review also matched serial and parallel results on a 1,100-commit repository.
That probe improved from 0.627 seconds to 0.135 seconds.

## Intentional differences

The default root is now the process working directory. The executable has no built-in repository rules.
CLI arguments and `.git-reckon.toml` provide repository policy.

The Rust range end is strictly exclusive. This prevents adjacent reports from sharing a boundary commit.
The Python baseline passed `--before` directly and could include an exact boundary timestamp.

The Rust CLI has no `--cutoff`. The option only compensated for repaired Maw timestamp behavior.
