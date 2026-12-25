//! What a typed search finds among the commits read: words in the subject, author, id and branch names, and the
//! filters `author:`, `branch:`, `after:` and `before:`. Every part must match.

use crate::log::Commit;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    words: Vec<String>,
    authors: Vec<String>,
    branches: Vec<String>,
    after: Option<String>,
    before: Option<String>,
}

impl Query {
    #[must_use]
    pub fn new(typed: &str) -> Self {
        let mut query = Self::default();
        for part in typed.to_lowercase().split_whitespace() {
            match part.split_once(':') {
                Some(("author", name)) => query.authors.push(name.to_owned()),
                Some(("branch", name)) => query.branches.push(name.to_owned()),
                Some(("after", day)) => query.after = Some(day.to_owned()),
                Some(("before", day)) => query.before = Some(day.to_owned()),
                _ => query.words.push(part.to_owned()),
            }
        }
        query
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Days compare as text (`2026-01-31`), and a part of one (`2026-01`) works too.
    #[must_use]
    pub fn finds(&self, commit: &Commit) -> bool {
        let author = commit.author.to_lowercase();
        let named = |part: &String| {
            commit
                .refs
                .iter()
                .any(|r| r.name.to_lowercase().contains(part.as_str()))
        };
        if self.after.as_ref().is_some_and(|day| commit.day < *day)
            || self.before.as_ref().is_some_and(|day| commit.day >= *day)
            || !self
                .authors
                .iter()
                .all(|part| author.contains(part.as_str()))
            || !self.branches.iter().all(named)
        {
            return false;
        }
        if self.words.is_empty() {
            return true;
        }
        let subject = commit.subject.to_lowercase();
        self.words.iter().all(|word| {
            subject.contains(word.as_str())
                || author.contains(word.as_str())
                || commit.oid.starts_with(word.as_str())
                || named(word)
        })
    }
}
