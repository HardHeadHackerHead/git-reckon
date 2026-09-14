use std::path::PathBuf;

use serde::Serialize;

use crate::config::Settings;
use crate::discovery::{DiscoveryError, discover_repositories};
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
    let mut results = Vec::with_capacity(repositories.len());
    let mut errors = Vec::new();
    let mut advice = Vec::new();

    for repository in repositories {
        let author = match &settings.author_mode {
            AuthorMode::All => None,
            AuthorMode::Pattern(author) => Some(author.clone()),
            AuthorMode::PerRepository => match configured_author_email(&repository.path) {
                Ok(Some(author)) => Some(author),
                Ok(None) => {
                    advice.push(Diagnostic {
                        repo: repository.path.clone(),
                        message: "no user.email configured; including all authors".to_owned(),
                    });
                    None
                }
                Err(error) => {
                    errors.push(Diagnostic {
                        repo: repository.path,
                        message: error.to_string(),
                    });
                    continue;
                }
            },
        };
        match collect_repository_stats(
            &repository.path,
            repository.path.clone(),
            &settings.range.start,
            &settings.range.end,
            author.as_deref(),
            &settings.excluded_extensions,
        ) {
            Ok(stats) => results.push(stats),
            Err(error) => errors.push(Diagnostic {
                repo: repository.path,
                message: error.to_string(),
            }),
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
