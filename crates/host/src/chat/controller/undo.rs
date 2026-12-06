//! What the newest run changed, undoing it, and going back to before a message: the conversation is cut there and
//! the files the thread changed since are put back. A copy of the whole conversation is saved first, and a file that
//! changed again afterwards is left alone and counted. Asking before either is the interface's.

use std::sync::Arc;

use vivianne_runtime::edits::{Moment, Recording};

use super::{Chat, ChatUpdate, State};
use crate::chat::items::{Item, NoticeKind};

/// The turn to cut before, given how many messages the person typed in the whole history and how many are shown
/// from the picked one on. Counted from the end, so a history whose start was condensed still cuts in the right place.
#[must_use]
pub fn turn_to_cut(typed: usize, from_picked: usize) -> Option<usize> {
    (from_picked >= 1 && from_picked <= typed).then(|| typed - from_picked + 1)
}

/// The changes of `thread` from turn `turn` on, newest first: the order they must be undone in.
fn since<'a>(moments: &'a [Moment], thread: &str, turn: u64) -> Vec<&'a Moment> {
    let mut found: Vec<&Moment> = moments
        .iter()
        .filter(|m| {
            m.origin.thread.as_deref() == Some(thread) && m.origin.turn.is_some_and(|t| t >= turn)
        })
        .collect();
    found.sort_by_key(|m| std::cmp::Reverse(m.at_ms));
    found
}

/// Puts back every file those changes touched. Returns how many were restored and how many could not be.
fn put_back(recording: &Recording, thread: &str, turn: u64) -> (usize, usize) {
    let Ok(Some(timeline)) = recording.moments_since(None, 1_000) else {
        return (0, 0);
    };
    let mut done = (0, 0);
    for moment in since(&timeline.moments, thread, turn) {
        for (_, result) in recording.undo_moment(moment) {
            match result {
                Ok(_) => done.0 += 1,
                Err(_) => done.1 += 1,
            }
        }
    }
    done
}

fn said(restored: usize, left: usize) -> String {
    let changes = if restored == 1 {
        "file change"
    } else {
        "file changes"
    };
    let mut said = format!("Went back. Restored {restored} {changes}.");
    if left > 0 {
        said.push_str(&format!(" {left} could not be put back (changed again since, or no longer kept) and were left as they are."));
    }
    said.push_str(" The full conversation was saved first as \"before rewind\", and the message you went back before is on the clipboard.");
    said
}

impl Chat {
    /// A message of the person's or the agent's, as it may be copied: credentials masked.
    #[must_use]
    pub fn message_text(&self, index: usize) -> Option<String> {
        match self.lock().items.get(index) {
            Some(Item::User(text) | Item::Assistant(text)) => {
                Some(vivianne_runtime::secrets::mask(text))
            }
            _ => None,
        }
    }

    /// What the newest run changed, read from the checkpoints taken around it, for the side panel.
    #[must_use]
    pub fn last_run(&self) -> Option<vivianne_runtime::checkpoints::LastRun> {
        self.lock().changes.clone()
    }

    pub(super) fn refresh_changes(self: &Arc<Self>) {
        let (recorder, folder, thread) = {
            let state = self.lock();
            let session = &state.session;
            (
                session.change_recorder(),
                session.folder().to_path_buf(),
                session.thread_id().to_owned(),
            )
        };
        let chat = self.clone();
        self.runtime.spawn(async move {
            let run = vivianne_runtime::checkpoints::last_run(&folder, &thread)
                .await
                .ok()
                .flatten();
            let summary = match &recorder {
                Some(recorder) => recorder.latest().await,
                None => None,
            };
            let mut state = chat.lock();
            state.changes = run;
            state.summary.clone_from(&summary);
            chat.tell(ChatUpdate::Changes {
                undoable: state.changes.is_some(),
                summary,
            });
        });
    }

    pub(super) fn say(&self, item: Item) {
        let mut state = self.lock();
        self.push(&mut state, item);
    }

    /// Undoes the newest run: the files it changed are restored and the ones it created are removed. A file that
    /// changed again since is left alone, and nothing else in the project is touched.
    pub fn undo_last_run(self: &Arc<Self>) {
        let (folder, thread, before) = {
            let mut state = self.lock();
            let Some(before) = state.changes.as_ref().map(|run| run.before) else {
                return;
            };
            if state.undoing {
                return;
            }
            if state.running {
                let wait = "Wait for the reply to finish, or stop it, before undoing it.";
                self.push(&mut state, Item::Notice(wait.to_owned()));
                return;
            }
            state.undoing = true;
            (
                state.session.folder().to_path_buf(),
                state.session.thread_id().to_owned(),
                before,
            )
        };
        let chat = self.clone();
        self.runtime.spawn(async move {
            let result =
                vivianne_runtime::checkpoints::undo::undo_run(&folder, &thread, before).await;
            chat.lock().undoing = false;
            chat.say(match result {
                Ok(done) if done.failed.is_empty() => Item::Notice(done.said()),
                Ok(done) => Item::Alert(NoticeKind::Warning, done.said()),
                Err(problem) => Item::Alert(
                    NoticeKind::Error,
                    format!("Couldn't undo the last run: {problem}"),
                ),
            });
            chat.refresh_changes();
        });
    }

    /// Goes back to before the message at `index`.
    pub fn rewind(self: &Arc<Self>, index: usize) {
        let mut state = self.lock();
        let Some(planned) = self.plan_rewind(&mut state, index) else {
            return;
        };
        state.undoing = true;
        drop(state);
        let chat = self.clone();
        self.runtime.spawn(async move {
            let done = tokio::task::spawn_blocking(move || planned.carry_out())
                .await
                .unwrap_or_else(|e| Err(e.to_string()));
            let mut state = chat.lock();
            state.undoing = false;
            match done {
                Ok(done) => {
                    state.session.restore(done.thread, done.kept);
                    state.items.truncate(index);
                    chat.tell(ChatUpdate::Reset(state.items.clone()));
                    // The message gone back to, to say again differently.
                    chat.tell(ChatUpdate::Copy(done.draft));
                    chat.push(&mut state, Item::Notice(said(done.restored, done.left)));
                }
                Err(why) => chat.push(
                    &mut state,
                    Item::Alert(NoticeKind::Error, format!("Couldn't go back: {why}")),
                ),
            }
            drop(state);
            chat.refresh_changes();
        });
    }

    /// What going back would do; `None` when it cannot, having said why.
    fn plan_rewind(&self, state: &mut State, index: usize) -> Option<Planned> {
        if state.undoing {
            return None;
        }
        let refusal = |why: &str| Item::Notice(why.to_owned());
        if state.running {
            self.push(
                state,
                refusal("Wait for the reply to finish, or stop it, before going back."),
            );
            return None;
        }
        if state.session.agent().is_none() {
            self.push(state, refusal("A coding agent keeps its own conversation, so this one cannot be rewound here."));
            return None;
        }
        let from_picked = state
            .items
            .iter()
            .skip(index)
            .filter(|i| matches!(i, Item::User(_)))
            .count();
        let history = state.session.history()?.to_vec();
        let typed = history.iter().filter(|m| m.is_typed()).count();
        let cut = turn_to_cut(typed, from_picked).and_then(|turn| {
            Some((
                turn,
                vivianne_runtime::session::fork_before(&history, turn)?,
            ))
        });
        let Some((turn, kept)) = cut else {
            self.push(state, refusal("That message is no longer in the saved conversation (it was condensed), so it cannot be gone back to."));
            return None;
        };
        let draft = match state.items.get(index) {
            Some(Item::User(text)) => vivianne_runtime::secrets::mask(text),
            _ => String::new(),
        };
        Some(Planned {
            folder: state.session.folder().to_path_buf(),
            thread: state.session.thread_id().to_owned(),
            provider: state.selection.provider.clone(),
            model: state.selection.model.clone(),
            mode: state.mode,
            turn: turn as u64,
            kept,
            draft,
        })
    }
}

struct Planned {
    folder: std::path::PathBuf,
    thread: String,
    provider: String,
    model: String,
    mode: vivianne_core::Mode,
    turn: u64,
    kept: Vec<vivianne_core::Message>,
    draft: String,
}

struct Done {
    thread: String,
    kept: Vec<vivianne_core::Message>,
    draft: String,
    restored: usize,
    left: usize,
}

impl Planned {
    /// Saves the whole conversation as a copy, puts the files back, and saves the cut one.
    fn carry_out(self) -> Result<Done, String> {
        if let Some(mut saved) = vivianne_runtime::store::load(&self.thread) {
            saved.id = vivianne_runtime::orchestration::new_thread_id();
            saved.title = format!("{} (before rewind)", saved.title);
            saved.title_source = "user".to_owned();
            vivianne_runtime::store::save(&saved)?;
        }
        let (restored, left) = put_back(
            &Recording::for_folder(&self.folder),
            &self.thread,
            self.turn,
        );
        vivianne_runtime::store::checkpoint(
            &self.thread,
            &self.folder.display().to_string(),
            &self.provider,
            &self.model,
            self.mode,
            &self.kept,
        )?;
        Ok(Done {
            thread: self.thread,
            kept: self.kept,
            draft: self.draft,
            restored,
            left,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cut_is_counted_from_the_end() {
        // Four typed in the history, the picked message and one after it are shown: cut before the third.
        assert_eq!(turn_to_cut(4, 2), Some(3));
        assert_eq!(turn_to_cut(4, 4), Some(1));
        // More shown than the history holds (condensed away), or none: nothing to cut at.
        assert_eq!(turn_to_cut(2, 3), None);
        assert_eq!(turn_to_cut(2, 0), None);
        assert!(said(2, 1).contains("2 file changes") && said(2, 1).contains("left as they are"));
        assert!(!said(1, 0).contains("could not"));
    }
}
