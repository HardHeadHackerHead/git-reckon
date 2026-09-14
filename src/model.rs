use std::path::PathBuf;

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "mode", content = "pattern", rename_all = "snake_case")]
pub enum AuthorMode {
    PerRepository,
    Pattern(String),
    All,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepositoryStats {
    pub repo: PathBuf,
    pub author: Option<String>,
    pub commits: u64,
    pub files: u64,
    pub insertions: u64,
    pub deletions: u64,
}

impl RepositoryStats {
    pub fn changed_lines(&self) -> u64 {
        self.insertions + self.deletions
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Totals {
    pub active_projects: u64,
    pub commits: u64,
    pub files: u64,
    pub insertions: u64,
    pub deletions: u64,
}

impl Totals {
    pub fn from_results(results: &[RepositoryStats]) -> Self {
        results.iter().fold(Self::default(), |mut totals, result| {
            totals.active_projects += u64::from(result.files > 0);
            totals.commits += result.commits;
            totals.files += result.files;
            totals.insertions += result.insertions;
            totals.deletions += result.deletions;
            totals
        })
    }

    pub fn changed_lines(&self) -> u64 {
        self.insertions + self.deletions
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{RepositoryStats, Totals};

    #[test]
    fn totals_count_only_projects_with_file_occurrences_as_active() {
        let results = [
            RepositoryStats {
                repo: PathBuf::from("one"),
                author: None,
                commits: 2,
                files: 0,
                insertions: 0,
                deletions: 0,
            },
            RepositoryStats {
                repo: PathBuf::from("two"),
                author: None,
                commits: 1,
                files: 3,
                insertions: 5,
                deletions: 2,
            },
        ];

        assert_eq!(
            Totals::from_results(&results),
            Totals {
                active_projects: 1,
                commits: 3,
                files: 3,
                insertions: 5,
                deletions: 2,
            }
        );
        assert_eq!(results[1].changed_lines(), 7);
    }
}
