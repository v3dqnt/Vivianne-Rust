//! One read of the repository: its newest commits, their totals, what each pull request brought in, the working
//! tree, and where it is on GitHub.

use std::collections::HashMap;

use vivianne_tools::git::commits::CommitStat;
use vivianne_tools::git::worktree::WorkFile;
use vivianne_tools::git::{self, Commit};

/// The most commits listed.
pub const SHOWN: u32 = 50;

/// Where the repository is on GitHub, once it has been looked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Github {
    #[default]
    Unread,
    /// The remote is not a GitHub one, or there is none.
    No,
    At(String),
}

impl Github {
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        match self {
            Self::At(url) => Some(url),
            _ => None,
        }
    }
}

/// What one read of the repository found.
pub struct Loaded {
    pub commits: Vec<Commit>,
    pub stats: HashMap<String, CommitStat>,
    pub branches: HashMap<String, Vec<String>>,
    pub work: Result<Vec<WorkFile>, String>,
    pub github: Github,
}

impl std::fmt::Debug for Loaded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Loaded").finish_non_exhaustive()
    }
}

/// Reads the commits (with the totals not known yet) and the working tree. Not-yet-known remote is looked for once.
pub async fn load(
    root: String,
    mut stats: HashMap<String, CommitStat>,
    mut branches: HashMap<String, Vec<String>>,
    github: Github,
) -> Loaded {
    let commits = git::log(&root, SHOWN).await;
    stats.retain(|hash, _| commits.iter().any(|c| c.hash == *hash));
    if commits.iter().any(|c| !stats.contains_key(&c.hash)) {
        stats.extend(git::commits::log_stats(&root, SHOWN).await);
    }
    branches.retain(|hash, _| commits.iter().any(|c| c.hash == *hash));
    for merge in commits
        .iter()
        .filter(|c| c.merge && git::commits::pr_number(&c.message).is_some())
    {
        if !branches.contains_key(&merge.hash) {
            let found = git::commits::merge_branch_commits(&root, &merge.hash).await;
            branches.insert(merge.hash.clone(), found);
        }
    }
    let github = match github {
        Github::Unread => git::remote(&root)
            .await
            .and_then(|r| r.github_url())
            .map_or(Github::No, Github::At),
        known => known,
    };
    Loaded {
        commits,
        stats,
        branches,
        work: git::worktree::work_files(&root).await,
        github,
    }
}
