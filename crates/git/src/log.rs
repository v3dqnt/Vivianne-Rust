//! Commits: which are asked for, and reading what git answers.
//!
//! The format and the choice of commits are ported from `GitHalo`'s `history.rs` (Apache-2.0, see `NOTICE`), changed: the
//! branches and tags on each commit come in the same answer, so a page of history is one process and not five.

use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::run::{GitError, Limits, is_oid, read};

/// A subject longer than this is cut: one line of a list never shows more.
const SUBJECT: usize = 400;
const FIELDS: usize = 7;
const FORMAT: &str = "--format=%H%x00%P%x00%an%x00%as%x00%at%x00%D%x00%s";

const LIMITS: Limits = Limits {
    time: Duration::from_secs(30),
    bytes: 64 * 1024 * 1024,
};

/// Which commits a history lists.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(tag = "of", content = "name", rename_all = "camelCase")]
pub enum Scope {
    /// Every branch, here and on the remotes, and what is checked out.
    #[default]
    All,
    /// What is checked out.
    Current,
    /// One branch or tag, by its whole name (`refs/heads/main`).
    Ref(String),
}

impl Scope {
    fn args(&self) -> Result<Vec<String>, GitError> {
        Ok(match self {
            Self::All => ["--branches", "--remotes", "HEAD"]
                .map(str::to_owned)
                .to_vec(),
            Self::Current => vec!["HEAD".to_owned()],
            Self::Ref(name) if is_ref(name) => vec![name.clone()],
            Self::Ref(_) => {
                return Err(GitError::Said("That is not a branch or a tag.".to_owned()));
            }
        })
    }
}

/// Whether `name` is a whole branch or tag name, and not an option, a range or another way of naming a commit.
fn is_ref(name: &str) -> bool {
    ["refs/heads/", "refs/remotes/", "refs/tags/"]
        .iter()
        .any(|kind| name.strip_prefix(kind).is_some_and(|rest| !rest.is_empty()))
        && !name.contains("..")
        && !name.contains("@{")
        && !name
            .chars()
            .any(|c| c.is_control() || " ~^:?*[\\".contains(c))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RefKind {
    /// What is checked out: a branch, or `HEAD` itself when it is on none.
    Head,
    Branch,
    Remote,
    Tag,
}

/// A branch or tag on a commit.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Ref {
    pub kind: RefKind,
    /// Without `refs/heads/` and the like.
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Commit {
    pub oid: String,
    pub parents: Vec<String>,
    pub author: String,
    /// The author's day, `2026-01-31`.
    pub day: String,
    /// Seconds since 1970.
    pub at: i64,
    pub refs: Vec<Ref>,
    pub subject: String,
}

/// The name a person reads for a whole ref name.
pub(crate) fn named(full: &str) -> Option<Ref> {
    let of = |kind, name: &str| {
        Some(Ref {
            kind,
            name: name.to_owned(),
        })
    };
    if let Some(name) = full.strip_prefix("refs/heads/") {
        of(RefKind::Branch, name)
    } else if let Some(name) = full.strip_prefix("refs/remotes/") {
        // `origin/HEAD` only repeats another branch.
        if name.ends_with("/HEAD") {
            None
        } else {
            of(RefKind::Remote, name)
        }
    } else {
        of(RefKind::Tag, full.strip_prefix("refs/tags/")?)
    }
}

fn refs(decoration: &str) -> Vec<Ref> {
    let mut found: Vec<Ref> = decoration
        .split(", ")
        .filter_map(|one| {
            if let Some(branch) = one.strip_prefix("HEAD -> ") {
                return named(branch).map(|r| Ref {
                    kind: RefKind::Head,
                    ..r
                });
            }
            if one == "HEAD" {
                return Some(Ref {
                    kind: RefKind::Head,
                    name: "HEAD".to_owned(),
                });
            }
            named(one.strip_prefix("tag: ").unwrap_or(one))
        })
        .collect();
    found.sort();
    found
}

/// Whether a character changes the direction of the ones after it, which can make words read as others.
pub(crate) fn turns(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// One line of someone else's words, with nothing in it that could move or hide what is around it.
pub(crate) fn plain(text: &str, most: usize) -> String {
    let mut out: String = text
        .chars()
        .filter(|c| !c.is_control() && !turns(*c))
        .take(most + 1)
        .collect();
    if out.chars().count() > most {
        out.pop();
        out.push('…');
    }
    out
}

/// Reads the log's records. An answer that ends inside a record is refused.
pub fn parse(bytes: &[u8]) -> Result<Vec<Commit>, GitError> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let broken = || GitError::Said("Git's answer was cut short.".to_owned());
    let fields: Vec<&[u8]> = bytes
        .strip_suffix(b"\0")
        .ok_or_else(broken)?
        .split(|b| *b == 0)
        .collect();
    if !fields.len().is_multiple_of(FIELDS) {
        return Err(broken());
    }
    fields
        .chunks_exact(FIELDS)
        .map(|record| {
            let text = |at: usize| String::from_utf8_lossy(record[at]);
            let oid = text(0).into_owned();
            if !is_oid(&oid) {
                return Err(broken());
            }
            Ok(Commit {
                oid,
                parents: text(1).split_whitespace().map(str::to_owned).collect(),
                author: plain(&text(2), 200),
                day: text(3).into_owned(),
                at: text(4).trim().parse().unwrap_or_default(),
                refs: refs(&text(5)),
                subject: plain(&text(6), SUBJECT),
            })
        })
        .collect()
}

/// `count` commits after the first `skip`, newest first, a parent never above its child.
pub async fn commits(
    root: &Path,
    scope: &Scope,
    skip: usize,
    count: usize,
    stop: &CancellationToken,
) -> Result<Vec<Commit>, GitError> {
    let mut args: Vec<String> = [
        "log",
        "--topo-order",
        "--no-show-signature",
        "--no-color",
        "--decorate=full",
        // A repository with no commit yet has no HEAD to list, which is an empty history and not a mistake.
        "--ignore-missing",
        "-z",
        FORMAT,
    ]
    .map(str::to_owned)
    .to_vec();
    args.push(format!("--max-count={count}"));
    args.push(format!("--skip={skip}"));
    args.extend(scope.args()?);
    args.push("--".to_owned());
    let answer = read(root, args, LIMITS, stop).await?;
    if answer.cut {
        return Err(GitError::TooLarge);
    }
    parse(&answer.bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_cut_anywhere_is_refused_and_never_half_read() {
        let oid = "a".repeat(40);
        let whole = format!(
            "{oid}\0\0Ann\x002026-01-31\x001769817600\0HEAD -> refs/heads/main, tag: refs/tags/v1, refs/remotes/origin/HEAD\0One\0"
        );
        let read = parse(whole.as_bytes()).expect("whole");
        let names: Vec<_> = read[0]
            .refs
            .iter()
            .map(|r| (r.kind, r.name.as_str()))
            .collect();
        assert_eq!(names, [(RefKind::Head, "main"), (RefKind::Tag, "v1")]);
        for end in 1..whole.len() {
            assert!(parse(&whole.as_bytes()[..end]).is_err(), "cut at {end}");
        }
    }

    #[test]
    fn a_subject_cannot_carry_control_or_direction_marks() {
        assert_eq!(plain("a\u{1b}[31m\u{202e}b", 40), "a[31mb");
        assert_eq!(plain("abcdef", 3), "abc…");
    }

    #[test]
    fn only_whole_branch_and_tag_names_are_asked_for() {
        for good in [
            "refs/heads/main",
            "refs/remotes/origin/a-b",
            "refs/tags/v1.0",
        ] {
            assert!(is_ref(good), "{good}");
        }
        for bad in [
            "--all",
            "main",
            "refs/heads/",
            "refs/heads/a..b",
            "refs/heads/a^",
            "refs/heads/a b",
            "refs/stash",
            "refs/heads/a@{1}",
        ] {
            assert!(!is_ref(bad), "{bad}");
        }
    }
}
