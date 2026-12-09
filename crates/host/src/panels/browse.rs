//! The Files page as an interface asks for it: the tree with git's marks, one file, and where it stands. Reading the
//! tree and a file touches the disk and runs git: not for a drawing thread.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Serialize;
use vivianne_tools::open_apps;

use super::files::{self, Content};
use super::git::Snapshot;
use super::{file_icons, standing};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TreeRow {
    pub path: String,
    pub name: String,
    pub depth: usize,
    pub dir: bool,
    pub expanded: bool,
    /// The icon's file in the asset catalog, and its colour as `0xRRGGBB`.
    pub icon: &'static str,
    pub color: u32,
    /// A file's language in letters, where it has one.
    pub letters: Option<&'static str>,
    /// Git's letter for a changed file.
    pub mark: Option<&'static str>,
}

/// Opens a web page in the default browser. Only `https`, since the address comes from a service, or plain `http` on
/// this computer, where a dev server says it is.
///
/// # Errors
/// Any other kind of address, or no browser could be started.
pub fn open_address(address: &str) -> Result<(), String> {
    if !openable(address) {
        return Err("Only https addresses, and this computer's own, are opened.".to_owned());
    }
    open_apps::open_url(address)
}

/// Opens a file the agent made (under `~/.viv/agent/media/`) in the system's own player, or shows it in its folder.
/// Only those files: a path from anywhere else is refused, so this never runs a program.
///
/// # Errors
/// A path outside the media folder, a file that is not there, or nothing could open it.
pub fn open_media(path: &Path, show_in_folder: bool) -> Result<(), String> {
    let root = vivianne_ai::paths::viv_home_path(&["agent", "media"]);
    let (Ok(root), Ok(file)) = (root.canonicalize(), path.canonicalize()) else {
        return Err("That file is not there any more.".to_owned());
    };
    if !file.starts_with(&root) || !file.is_file() {
        return Err("Only files the agent made are opened from the chat.".to_owned());
    }
    if show_in_folder {
        open_apps::reveal(&file)
    } else {
        open_apps::open_default(&file)
    }
}

fn openable(address: &str) -> bool {
    if address.starts_with("https://") {
        return true;
    }
    let Some(rest) = address.strip_prefix("http://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    ["localhost", "127.0.0.1", "[::1]", "0.0.0.0"]
        .iter()
        .any(|host| {
            authority.strip_prefix(host).is_some_and(|port| {
                port.is_empty()
                    || port
                        .strip_prefix(':')
                        .is_some_and(|n| n.bytes().all(|c| c.is_ascii_digit()))
            })
        })
}

/// The rows to show under `root` with the folders in `expanded` open.
#[must_use]
pub fn tree(root: &Path, expanded: &[PathBuf]) -> Vec<TreeRow> {
    let expanded: HashSet<PathBuf> = expanded.iter().cloned().collect();
    let marks = Snapshot::read(root).by_path();
    files::visible_rows(root, &expanded)
        .into_iter()
        .map(|row| {
            let look = if row.is_dir {
                file_icons::folder(&row.name, row.expanded)
            } else {
                file_icons::file(&row.name)
            };
            TreeRow {
                letters: (!row.is_dir)
                    .then(|| file_icons::language(&row.name))
                    .flatten()
                    .map(|(letters, _)| letters),
                mark: marks.get(&row.path).map(|kind| kind.letter()),
                path: row.path.display().to_string(),
                name: row.name,
                depth: row.depth,
                dir: row.is_dir,
                expanded: row.expanded,
                icon: look.icon,
                color: look.color,
            }
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Opened {
    /// `text`, `markdown`, `image` or `unavailable`.
    pub kind: &'static str,
    /// The file's text, or why it cannot be shown; empty for an image.
    pub text: String,
    /// Language, lines and size.
    pub facts: String,
}

#[must_use]
pub fn open(path: &Path) -> Opened {
    let content = files::classify(path);
    let facts = files::facts(path, &content);
    let (kind, text) = match content {
        Content::Text(text) => ("text", text),
        Content::Markdown(text) => ("markdown", text),
        Content::Image => ("image", String::new()),
        Content::Unavailable(why) => ("unavailable", why),
    };
    Opened { kind, text, facts }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diff {
    pub patch: String,
    pub added: usize,
    pub removed: usize,
}

fn diff_of(patch: &str) -> Option<Diff> {
    let (added, removed) = standing::counts(patch);
    (!patch.is_empty()).then(|| Diff {
        patch: patch.to_owned(),
        added,
        removed,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct State {
    pub said: String,
    pub tone: standing::Tone,
    /// Against the last commit.
    pub changes: Option<Diff>,
    /// Against where this branch left the main one, when that says more.
    pub branch: Option<Diff>,
}

/// Where the file at `path` stands in git.
pub async fn state(path: &str) -> State {
    let read = vivianne_tools::git::file::read(path).await;
    let (said, tone) = standing::standing(&read);
    State {
        said,
        tone,
        changes: diff_of(&read.uncommitted),
        branch: standing::branch_adds(&read)
            .then(|| diff_of(&read.branch))
            .flatten(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct App {
    pub id: String,
    pub label: String,
}

/// The apps a file can be opened in. It searches the whole path.
#[must_use]
pub fn apps() -> Vec<App> {
    open_apps::list()
        .into_iter()
        .map(|app| App {
            id: app.id,
            label: app.label,
        })
        .collect()
}

/// # Errors
/// A path that is not on this computer, or an app that does not start.
pub fn open_in(path: &str, app: &str) -> Result<(), String> {
    open_apps::open_in(path, app, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tree_and_a_file_are_read_for_an_interface() {
        let dir = std::env::temp_dir().join(format!("viv-browse-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("src")).expect("a folder");
        std::fs::write(dir.join("src").join("main.rs"), "fn main() {}\n").expect("a file");
        let rows = tree(&dir, &[dir.join("src")]);
        assert_eq!(
            rows.iter()
                .map(|r| (r.name.as_str(), r.depth, r.dir))
                .collect::<Vec<_>>(),
            [("src", 0, true), ("main.rs", 1, false)]
        );
        assert!(rows[1].letters.is_some());
        let opened = open(&dir.join("src").join("main.rs"));
        assert_eq!(opened.kind, "text");
        assert!(opened.facts.contains("1 line"));
        assert_eq!(open(&dir.join("gone.txt")).kind, "unavailable");
        assert!(open_in("relative", "reveal").is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn only_https_and_this_computers_own_server_are_opened() {
        for yes in [
            "https://example.com/a",
            "http://localhost:5173",
            "http://127.0.0.1:3000/x",
            "http://[::1]:8080",
            "http://0.0.0.0:4000",
            "http://localhost",
        ] {
            assert!(openable(yes), "{yes}");
        }
        for no in [
            "http://example.com",
            "http://localhost.example.com",
            "http://localhost@example.com",
            "http://localhost:80@example.com",
            "file:///C:/x",
            "localhost:5173",
        ] {
            assert!(!openable(no), "{no}");
        }
    }
}
