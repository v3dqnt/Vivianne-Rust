//! Copying a message, and going back to before one: the conversation is cut there and the files the thread changed
//! since are put back. A copy of the whole conversation is saved first, and a file that changed again afterwards is
//! left alone and counted.

use gpui_kit::{ClipboardItem, Context, Window};
use vivianne_runtime::edits::{Moment, Recording};

use super::ChatView;
use super::items::{Item, NoticeKind};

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
        .filter(|m| m.origin.thread.as_deref() == Some(thread) && m.origin.turn.is_some_and(|t| t >= turn))
        .collect();
    found.sort_by_key(|m| std::cmp::Reverse(m.at_ms));
    found
}

/// Puts back every file those changes touched. Returns how many were restored and how many could not be.
fn restore(recording: &Recording, thread: &str, turn: u64) -> (usize, usize) {
    let Ok(Some(timeline)) = recording.moments_since(None, 1_000) else { return (0, 0) };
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
    let mut said = format!("Went back. Restored {}.", vivianne_ui_base::text::plural(restored as u64, "file change", "file changes"));
    if left > 0 {
        said.push_str(&format!(" {left} could not be put back (changed again since, or no longer kept) and were left as they are."));
    }
    said.push_str(" The full conversation was saved first as \"before rewind\", and the message you went back before is on the clipboard.");
    said
}

impl ChatView {
    pub(super) fn copy_message(&mut self, index: usize, cx: &mut Context<Self>) {
        let text = match self.items.get(index) {
            Some(Item::User(text) | Item::Assistant(text)) => vivianne_runtime::secrets::mask(text),
            _ => return,
        };
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    }

    /// Asks, then goes back to before the message at `index`.
    pub(super) fn ask_rewind(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.running {
            self.push_item(Item::Notice("Wait for the reply to finish, or stop it, before going back.".to_owned()), cx);
            return;
        }
        vivianne_ui_base::confirm::confirm(
            window,
            cx,
            "Go back to before this message?",
            "The conversation is cut there and the files this thread changed since are put back. A copy of the whole conversation is saved first.",
            "Go back",
            move |chat, cx| chat.rewind(index, cx),
        );
    }

    fn rewind(&mut self, index: usize, cx: &mut Context<Self>) {
        let from_picked = self.items.iter().skip(index).filter(|i| matches!(i, Item::User(_))).count();
        let Ok(session) = &self.session else { return };
        if session.agent().is_none() {
            self.push_item(Item::Notice("A coding agent keeps its own conversation, so this one cannot be rewound here.".to_owned()), cx);
            return;
        }
        let (folder, thread) = (session.folder().to_path_buf(), session.thread_id().to_owned());
        let Some(history) = session.history().map(<[_]>::to_vec) else { return };
        let typed = history.iter().filter(|m| m.is_typed()).count();
        let cut = turn_to_cut(typed, from_picked).and_then(|turn| Some((turn, vivianne_runtime::session::fork_before(&history, turn)?)));
        let Some((turn, kept)) = cut else {
            self.push_item(Item::Notice("That message is no longer in the saved conversation (it was condensed), so it cannot be gone back to.".to_owned()), cx);
            return;
        };
        // The message gone back to is put on the clipboard, to say again differently.
        let draft = match self.items.get(index) {
            Some(Item::User(text)) => vivianne_runtime::secrets::mask(text),
            _ => String::new(),
        };
        let (provider, model, mode) = (self.selection.provider.clone(), self.selection.model.clone(), self.composer.mode);
        let view = cx.entity().downgrade();
        let id = thread.clone();
        let work = async move {
            tokio::task::spawn_blocking(move || {
                if let Some(mut saved) = vivianne_runtime::store::load(&id) {
                    saved.id = vivianne_runtime::orchestration::new_thread_id();
                    saved.title = format!("{} (before rewind)", saved.title);
                    saved.title_source = "user".to_owned();
                    vivianne_runtime::store::save(&saved)?;
                }
                let files = restore(&Recording::for_folder(&folder), &id, turn as u64);
                vivianne_runtime::store::checkpoint(&id, &folder.display().to_string(), &provider, &model, mode, &kept)?;
                Ok::<_, String>((kept, files))
            })
            .await
            .unwrap_or_else(|e| Err(e.to_string()))
        };
        crate::backend::run(cx, work, move |done, cx| {
            view.update(cx, |chat, cx| match done {
                Ok((kept, (restored, left))) => {
                    cx.write_to_clipboard(ClipboardItem::new_string(draft));
                    chat.rewound(index, thread, kept, cx);
                    chat.push_item(Item::Notice(said(restored, left)), cx);
                    chat.refresh_changes(cx);
                }
                Err(why) => chat.push_item(Item::Alert(NoticeKind::Error, format!("Couldn't go back: {why}")), cx),
            })
            .ok();
        });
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
