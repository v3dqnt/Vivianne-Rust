//! The lists beside the conversations: the sidebar's, Home's, and the folders to switch to. Reading them reads the
//! disk, so an interface asks off its drawing thread.

use std::path::{Path, PathBuf};

use serde::Serialize;
use vivianne_runtime::origin::By;
use vivianne_runtime::origin::Pull;
use vivianne_runtime::store::{self, Summary};

use super::origins::{look_at_pulls, standing, who};
use super::{App, banner};
use crate::chat::text::saved_title;
use crate::worst;

/// Chats on disk listed under the open ones. Home has the rest.
pub const RECENT: usize = 40;
/// Open chats listed before "N more".
pub const OPEN_LISTED: usize = 20;

/// A project folder by its last part.
#[must_use]
pub fn project_name(folder: &Path) -> String {
    folder.file_name().map_or_else(
        || folder.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// The saved chats of `workspace` to list: newest first, without those already open.
pub fn recent<'a>(
    saved: &'a [(String, Summary)],
    workspace: &'a Path,
    open: &'a [String],
) -> impl Iterator<Item = &'a (String, Summary)> {
    saved
        .iter()
        .filter(move |(folder, chat)| Path::new(folder) == workspace && !open.contains(&chat.id))
        .take(RECENT)
}

/// One thread in a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ThreadRow {
    pub id: String,
    pub title: String,
    pub running: bool,
    /// Open now; otherwise it is only on disk.
    pub open: bool,
    /// Who started it: `you`, `superbot` or `automation`.
    pub by: &'static str,
    /// `working`, `needsYou`, `settled` or `idle`.
    pub standing: &'static str,
    /// The pull request it opened.
    pub pull: Option<Pull>,
}

/// A folder the person works in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Folder {
    pub path: String,
    pub name: String,
    pub current: bool,
    /// A thread there is working.
    pub working: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sidebar {
    pub name: String,
    pub workspace: String,
    /// The colour of a banner with no picture, from 0 to 1.
    pub hue: f32,
    pub banner: Option<String>,
    /// This project's open threads.
    pub open: Vec<ThreadRow>,
    /// How many more are open than are listed, in words.
    pub more_open: Option<String>,
    /// This project's saved threads that are not open.
    pub saved: Vec<ThreadRow>,
    /// The latest work sent from the person's phone, whatever folder it is done in. Not listed above as well.
    pub phone: Vec<ThreadRow>,
    pub folders: Vec<Folder>,
}

fn on_disk(chat: &Summary) -> ThreadRow {
    ThreadRow {
        by: who(&chat.origin),
        standing: standing(&chat.origin, false),
        pull: chat.origin.pull.clone(),
        id: chat.id.clone(),
        title: saved_title(&chat.title),
        running: false,
        open: false,
    }
}

const PHONE_LISTED: usize = 5;

/// `saved` is newest first; `working` are the threads a reply is under way in.
fn from_phone(saved: &[(String, Summary)], working: &[String]) -> Vec<ThreadRow> {
    let mut sent: Vec<&Summary> = saved
        .iter()
        .map(|(_, chat)| chat)
        .filter(|chat| chat.origin.by == By::SuperbotPhone && !chat.origin.bot)
        .collect();
    // One under way is never left out for newer ones that are over.
    sent.sort_by_key(|chat| !working.contains(&chat.id));
    sent.into_iter()
        .take(PHONE_LISTED)
        .map(|chat| {
            let running = working.contains(&chat.id);
            ThreadRow {
                standing: standing(&chat.origin, running),
                running,
                open: running,
                ..on_disk(chat)
            }
        })
        .collect()
}

impl App {
    fn open_rows(&self) -> Vec<(PathBuf, ThreadRow)> {
        self.open_chats()
            .into_iter()
            // The Superbot's are in its own section, and in no project.
            .filter(|chat| !crate::superbot::owns(chat.workspace()))
            .map(|chat| {
                let id = chat.thread_id();
                // By id: one nothing has been said in yet is in no list of the saved.
                let origin = store::whereabouts(&id).map(|(_, o)| o).unwrap_or_default();
                let row = ThreadRow {
                    by: who(&origin),
                    standing: standing(&origin, chat.is_running()),
                    pull: origin.pull,
                    id,
                    title: chat.title(),
                    running: chat.is_running(),
                    open: true,
                };
                (chat.workspace().to_path_buf(), row)
            })
            .collect()
    }

    #[must_use]
    pub fn sidebar(&self) -> Sidebar {
        let workspace = self.workspace();
        let saved = if worst::enabled() {
            worst::saved_threads(&workspace.display().to_string())
        } else {
            store::list_everywhere()
        };
        look_at_pulls(&self.runtime());
        let working: Vec<String> = self
            .open_chats()
            .iter()
            .filter(|chat| chat.is_running())
            .map(|chat| chat.thread_id())
            .collect();
        let phone = from_phone(&saved, &working);
        let mut all_open = self.open_rows();
        all_open.retain(|(_, row)| phone.iter().all(|sent| sent.id != row.id));
        let open_ids: Vec<String> = all_open
            .iter()
            .map(|(_, row)| row.id.clone())
            .chain(phone.iter().map(|row| row.id.clone()))
            .collect();
        let here: Vec<ThreadRow> = all_open
            .into_iter()
            .filter(|(folder, _)| *folder == workspace)
            .map(|(_, row)| row)
            .collect();
        Sidebar {
            name: project_name(&workspace),
            workspace: workspace.display().to_string(),
            hue: banner::hue(&project_name(&workspace)),
            banner: banner::saved(&workspace).map(|picture| picture.display().to_string()),
            more_open: crate::text::more(here.len(), OPEN_LISTED),
            open: here.into_iter().take(OPEN_LISTED).collect(),
            saved: recent(&saved, &workspace, &open_ids)
                .filter(|(_, chat)| !chat.origin.bot)
                .map(|(_, chat)| on_disk(chat))
                .collect(),
            folders: self.folders(),
            phone,
        }
    }

    /// Home's list: every open thread, then this project's saved ones that are not open.
    #[must_use]
    pub fn thread_rows(&self) -> Vec<ThreadRow> {
        let mut rows: Vec<ThreadRow> = self.open_rows().into_iter().map(|(_, row)| row).collect();
        let saved = store::list(&self.workspace().display().to_string());
        let unopened: Vec<ThreadRow> = saved
            .iter()
            .filter(|chat| !chat.origin.bot && rows.iter().all(|row| row.id != chat.id))
            .map(on_disk)
            .collect();
        rows.extend(unopened);
        rows
    }

    /// The person's folders that are still there.
    #[must_use]
    pub fn folders(&self) -> Vec<Folder> {
        let workspace = self.workspace();
        let working: Vec<PathBuf> = self
            .open_chats()
            .iter()
            .filter(|chat| chat.is_running())
            .map(|chat| chat.workspace().to_path_buf())
            .collect();
        let known: Vec<(String, PathBuf)> = if worst::enabled() {
            worst::projects()
        } else {
            vivianne_runtime::projects::list()
                .into_iter()
                .filter_map(|project| project.path.map(|path| (project.name, PathBuf::from(path))))
                .filter(|(_, path)| path.is_dir())
                .collect()
        };
        known
            .into_iter()
            .filter(|(_, path)| !crate::superbot::owns(path))
            .map(|(name, path)| Folder {
                current: path == workspace,
                working: working.contains(&path),
                path: path.display().to_string(),
                name,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(workspace: &str, id: &str) -> (String, Summary) {
        (
            workspace.to_owned(),
            Summary {
                id: id.to_owned(),
                title: id.to_owned(),
                updated_at: 0,
                origin: vivianne_runtime::origin::Origin::default(),
            },
        )
    }

    #[test]
    fn only_this_workspaces_chats_are_listed_and_open_ones_not_twice() {
        let all = [
            saved("/w/alpha", "a"),
            saved("/w/beta", "b"),
            saved("/w/beta", "c"),
        ];
        let open = ["b".to_owned()];
        let listed: Vec<_> = recent(&all, Path::new("/w/beta"), &open)
            .map(|(_, chat)| chat.id.as_str())
            .collect();
        assert_eq!(listed, ["c"]);
        assert_eq!(project_name(Path::new("/w/beta")), "beta");
        assert_eq!(project_name(Path::new("/")), "/");
    }

    #[test]
    fn only_so_many_saved_chats_are_listed() {
        let all: Vec<_> = (0..100).map(|n| saved("/w", &n.to_string())).collect();
        assert_eq!(recent(&all, Path::new("/w"), &[]).count(), RECENT);
    }
}

/// What a thread's row says on hover, read from disk only when asked.
#[must_use]
pub fn thread_info(id: &str) -> Option<vivianne_runtime::store::ThreadInfo> {
    let mut info = vivianne_runtime::store::info(id)?;
    // A coding agent's thread is saved under internal ids: say its name instead.
    if info.provider == vivianne_providers::acp::PROVIDER {
        "Coding agent".clone_into(&mut info.provider);
        if let Some(name) = vivianne_providers::acp::known_name(&info.model) {
            info.model = name;
        }
    }
    Some(info)
}
