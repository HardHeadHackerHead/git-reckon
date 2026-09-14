use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::{panic, thread};

use serde::Serialize;

use crate::config::Settings;
use crate::discovery::{DiscoveryError, Repository, discover_repositories};
use crate::git::{collect_repository_stats, configured_author_email};
use crate::model::{AuthorMode, RepositoryStats, Totals};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub repo: PathBuf,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutcome {
    pub results: Vec<RepositoryStats>,
    pub totals: Totals,
    pub errors: Vec<Diagnostic>,
    pub advice: Vec<Diagnostic>,
}

impl RunOutcome {
    pub fn failed(&self) -> bool {
        !self.errors.is_empty()
    }
}

pub fn collect(settings: &Settings) -> Result<RunOutcome, DiscoveryError> {
    let repositories = discover_repositories(
        &settings.root,
        &settings.repositories,
        &settings.includes,
        &settings.excluded_repos,
    )?;
    let jobs = settings.jobs.map_or_else(default_jobs, |jobs| jobs.get());
    let repository_outcomes = map_bounded_ordered(&repositories, jobs, |repository| {
        panic::catch_unwind(panic::AssertUnwindSafe(|| {
            collect_one(repository, settings)
        }))
        .unwrap_or_else(|_| RepositoryOutcome {
            result: Err(Diagnostic {
                repo: repository.path.clone(),
                message: "repository worker panicked".to_owned(),
            }),
            advice: None,
        })
    });

    let mut results = Vec::with_capacity(repository_outcomes.len());
    let mut errors = Vec::new();
    let mut advice = Vec::new();
    for outcome in repository_outcomes {
        if let Some(item) = outcome.advice {
            advice.push(item);
        }
        match outcome.result {
            Ok(stats) => results.push(stats),
            Err(error) => errors.push(error),
        }
    }

    let totals = Totals::from_results(&results);
    Ok(RunOutcome {
        results,
        totals,
        errors,
        advice,
    })
}

#[derive(Debug)]
struct RepositoryOutcome {
    result: Result<RepositoryStats, Diagnostic>,
    advice: Option<Diagnostic>,
}

fn collect_one(repository: &Repository, settings: &Settings) -> RepositoryOutcome {
    let (author, advice) = match &settings.author_mode {
        AuthorMode::All => (None, None),
        AuthorMode::Pattern(author) => (Some(author.clone()), None),
        AuthorMode::PerRepository => match configured_author_email(&repository.path) {
            Ok(Some(author)) => (Some(author), None),
            Ok(None) => (
                None,
                Some(Diagnostic {
                    repo: repository.path.clone(),
                    message: "no user.email configured; including all authors".to_owned(),
                }),
            ),
            Err(error) => {
                return RepositoryOutcome {
                    result: Err(Diagnostic {
                        repo: repository.path.clone(),
                        message: error.to_string(),
                    }),
                    advice: None,
                };
            }
        },
    };
    let result = collect_repository_stats(
        &repository.path,
        repository.path.clone(),
        &settings.range.start,
        &settings.range.end,
        author.as_deref(),
        &settings.excluded_extensions,
    )
    .map_err(|error| Diagnostic {
        repo: repository.path.clone(),
        message: error.to_string(),
    });
    RepositoryOutcome { result, advice }
}

fn default_jobs() -> usize {
    thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(1)
        .min(8)
}

fn map_bounded_ordered<T, R, F>(items: &[T], jobs: usize, operation: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync,
{
    if items.is_empty() {
        return Vec::new();
    }
    let worker_count = jobs.max(1).min(items.len());
    if worker_count == 1 {
        return items.iter().map(operation).collect();
    }

    let next = AtomicUsize::new(0);
    let (sender, receiver) = mpsc::sync_channel(worker_count);
    thread::scope(|scope| {
        for _ in 0..worker_count {
            let sender = sender.clone();
            let operation = &operation;
            let next = &next;
            scope.spawn(move || {
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = items.get(index) else {
                        break;
                    };
                    if sender.send((index, operation(item))).is_err() {
                        break;
                    }
                }
            });
        }
        drop(sender);
        let mut ordered = (0..items.len()).map(|_| None).collect::<Vec<_>>();
        for (index, result) in receiver {
            ordered[index] = Some(result);
        }
        ordered
            .into_iter()
            .map(|result| result.expect("every worker sends one result"))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::map_bounded_ordered;

    #[test]
    fn bounded_map_preserves_order_and_never_exceeds_its_limit() {
        let active = AtomicUsize::new(0);
        let maximum = AtomicUsize::new(0);
        let barrier = Barrier::new(2);
        let results = map_bounded_ordered(&[4, 3, 2, 1], 2, |value| {
            let now = active.fetch_add(1, Ordering::SeqCst) + 1;
            maximum.fetch_max(now, Ordering::SeqCst);
            barrier.wait();
            active.fetch_sub(1, Ordering::SeqCst);
            value * 2
        });
        assert_eq!(results, [8, 6, 4, 2]);
        assert_eq!(maximum.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn bounded_map_supports_serial_and_empty_work() {
        assert_eq!(
            map_bounded_ordered(&[1, 2, 3], 1, |value| value + 1),
            [2, 3, 4]
        );
        assert!(map_bounded_ordered::<i32, i32, _>(&[], 4, |value| *value).is_empty());
    }
}
