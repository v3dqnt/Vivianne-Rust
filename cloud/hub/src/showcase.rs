//! A person's profile address (a handle) and the projects from their own computer that the app keeps there.
//!
//! The app sends each project it knows: a random id, a name, a language and a GitHub link. The description is the
//! person's own words, written on their profile; a sync never changes it. Never a folder path. Every project arrives private; the person switches on the ones visitors may see, and a
//! later sync never switches one back off. A sync only adds and updates, so two computers don't take each other's
//! projects away; a project goes only when the person removes it.
//!
//! Visitors meet a person by handle only: the sign-in id is never in a public answer.

use serde::{Deserialize, Serialize};
use vivianne_projects::model::{UserId, has_controls};
use vivianne_projects::store::Stored;

/// The most projects one sync may send, and one person may keep.
pub const MOST_PROJECTS: usize = 200;
/// The most people one search returns.
pub const MOST_FOUND: usize = 20;

/// Words the site uses for its own pages, which no one may take as a handle.
const RESERVED: &[&str] = &[
    "about", "account", "admin", "api", "app", "auth", "explore", "help", "hub", "login", "logout",
    "me", "new", "people", "profile", "projects", "search", "settings", "sign-in", "sign-out",
    "sign-up", "signin", "signup", "support", "u", "vivianne", "www",
];

/// One project as its owner sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default)]
    pub github: Option<String>,
    /// Whether visitors see it. Not taken from a sync.
    #[serde(default)]
    pub shown: bool,
}

/// Someone found by a search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    pub handle: String,
    pub name: Option<String>,
    pub avatar: Option<String>,
}

/// What can go wrong setting a handle, beyond the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taken {
    Yes,
    No,
}

/// The handle to keep, lowercased, if it is one: 3 to 30 of `a-z`, `0-9` and `-`, not starting or ending with `-`,
/// and not one of the site's own words.
#[must_use]
pub fn plain_handle(handle: &str) -> Option<String> {
    let handle = handle.trim().to_ascii_lowercase();
    let ok = (3..=30).contains(&handle.len())
        && handle
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !handle.starts_with('-')
        && !handle.ends_with('-')
        && !RESERVED.contains(&handle.as_str());
    ok.then_some(handle)
}

/// A description the person wrote: at most 300 characters, line breaks allowed, no other control character.
#[must_use]
pub fn plain_description(text: &str) -> Option<String> {
    let text = text.trim().replace("\r\n", "\n");
    (text.chars().count() <= 300 && !has_controls(&text.replace('\n', " "))).then_some(text)
}

/// A project as a sync may send it, cleaned, or `None` when any part is not plain.
#[must_use]
pub fn plain_project(p: &Project) -> Option<Project> {
    let id_ok = (1..=40).contains(&p.id.len())
        && p.id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let text = |s: &str, most: usize| s.chars().count() <= most && !has_controls(s);
    let name = p.name.trim();
    let language = p
        .language
        .as_deref()
        .map(str::trim)
        .filter(|l| !l.is_empty());
    let github = match p.github.as_deref().filter(|g| !g.is_empty()) {
        None => None,
        Some(link) => Some(plain_github(link)?),
    };
    let ok = id_ok
        && !name.is_empty()
        && text(name, 80)
        && text(&p.description.replace('\n', " "), 300)
        && language.is_none_or(|l| text(l, 30));
    ok.then(|| Project {
        id: p.id.clone(),
        name: name.to_owned(),
        description: p.description.trim().to_owned(),
        language: language.map(str::to_owned),
        github,
        shown: false,
    })
}

/// `https://github.com/<owner>/<repo>` and nothing else: no sign-in in it, no other host, no more path.
fn plain_github(link: &str) -> Option<String> {
    let rest = link.strip_prefix("https://github.com/")?;
    let mut parts = rest.trim_end_matches('/').split('/');
    let (owner, repo) = (parts.next()?, parts.next()?);
    let word = |w: &str| {
        (1..=100).contains(&w.len())
            && w.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
            && w != ".."
    };
    (parts.next().is_none() && word(owner) && word(repo))
        .then(|| format!("https://github.com/{owner}/{repo}"))
}

pub trait Showcase {
    /// The handle of `user` and whether they keep out of search.
    fn handle_of(&self, user: &UserId) -> Stored<(Option<String>, bool)>;
    /// Sets the handle (already plain) and the search switch. `Taken::Yes` when someone else has the handle.
    fn set_handle(&self, user: &UserId, handle: &str, hidden: bool, now: u64) -> Stored<Taken>;
    /// Whose handle this is.
    fn user_by_handle(&self, handle: &str) -> Stored<Option<UserId>>;
    /// Adds or updates these projects (already plain), leaving each one's `shown` and description as they were: the
    /// description is the person's own words, written on their profile, and a sync never sends one.
    fn sync_projects(&self, user: &UserId, projects: &[Project], now: u64) -> Stored<()>;
    /// `user`'s projects, only the shown ones when `only_shown`, by name.
    fn projects_of(&self, user: &UserId, only_shown: bool) -> Stored<Vec<Project>>;
    /// Switches one on or off; `false` when there is no such project.
    fn set_shown(&self, user: &UserId, id: &str, shown: bool) -> Stored<bool>;
    /// Sets one's description (already plain); `false` when there is no such project.
    fn describe(&self, user: &UserId, id: &str, description: &str) -> Stored<bool>;
    /// Removes one; `false` when there is no such project.
    fn remove_project(&self, user: &UserId, id: &str) -> Stored<bool>;
    /// People with a handle, not keeping out of search, whose handle or name matches `pattern`, made by [`like_pattern`].
    fn search_people(&self, pattern: &str, limit: usize) -> Stored<Vec<Found>>;
}

/// `words` for a `LIKE … ESCAPE '\'`: `%`, `_` and `\` match only themselves.
#[must_use]
pub fn like_pattern(words: &str) -> String {
    let mut out = String::from("%");
    for c in words.trim().to_lowercase().chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('%');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_github_link_is_kept_only_as_owner_and_repository() {
        assert_eq!(
            plain_github("https://github.com/ada/engine/"),
            Some("https://github.com/ada/engine".into())
        );
        assert_eq!(
            plain_github("https://github.com/ada/engine/tree/main"),
            None
        );
        assert_eq!(plain_github("https://x:y@github.com/ada/engine"), None);
        assert_eq!(plain_github("http://github.com/ada/engine"), None);
        assert_eq!(plain_github("https://github.com/../engine"), None);
    }
}
