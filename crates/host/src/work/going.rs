//! What a job goes on with: the conversation an earlier job here had, or one of the person's own on this computer.

use std::path::Path;
use std::sync::Arc;

use vivianne_core::Mode;
use vivianne_projects::jobs::{Kind, Order};
use vivianne_runtime::origin::{By, Origin};
use vivianne_runtime::store::{self, SavedThread};

use super::state::{Going, State};
use super::telling::Telling;
use crate::app::App;
use crate::chat::attachments::{AttachedFile, compose_message};
use crate::chat::controller::Chat;
use crate::chat::session::Session;

pub(super) const BUSY_THERE: &str =
    "It is working on something there right now. Try again when it is done.";

/// The person's own conversation the order goes on with, if it names one and that can go on here.
pub(super) fn conversation(
    order: &Order,
    cloud: bool,
    app: Option<&Arc<App>>,
) -> Result<Option<SavedThread>, String> {
    let Some(id) = &order.thread else {
        return Ok(None);
    };
    // Only by the name of the computer it lives on: its folder and its model are read here, never sent.
    if cloud || order.worker.is_none() {
        return Err("That conversation goes on only on the computer it is on.".to_owned());
    }
    let saved = store::load(id).ok_or("That conversation is not on this computer any more.")?;
    if saved.workspace.is_empty() || !Path::new(&saved.workspace).is_dir() {
        return Err(format!(
            "Its folder is not there any more: {}",
            saved.workspace
        ));
    }
    if app
        .and_then(|a| a.thread(id))
        .is_some_and(|c| c.is_running())
    {
        return Err(BUSY_THERE.to_owned());
    }
    Ok(Some(saved))
}

/// Writes a phone's job with no conversation of this computer down as it starts, so that it shows here while it runs
/// and not only once it is over. One that goes on from an earlier job keeps what that said. `None` when it could not be
/// written.
pub(super) fn record(order: &Order, folder: &Path, thread: &str) -> Option<SavedThread> {
    let mark = |origin: &mut Origin| {
        origin.by = By::SuperbotPhone;
        origin.job = Some(order.id.clone());
    };
    if store::whereabouts(thread).is_some() {
        let _ = store::change_origin(thread, mark);
        return store::load(thread);
    }
    let title = order.title.as_deref().unwrap_or(&order.text);
    let mut saved = SavedThread {
        id: thread.to_owned(),
        workspace: folder.display().to_string(),
        title: vivianne_runtime::title::fallback_title(title),
        title_source: "auto".to_owned(),
        provider: order.seat.clone(),
        model: order.model.clone(),
        mode: crate::app::origins::start_mode(),
        updated_at: store::now(),
        history: Vec::new(),
        parent: None,
        origin: Origin::default(),
    };
    mark(&mut saved.origin);
    store::save(&saved)
        .inspect_err(|why| vivianne_core::debuglog::log("work", format!("{thread}: {why}")))
        .ok()?;
    Some(saved)
}

/// A job that was shown in a conversation is over: what was said is kept there, with how it ended.
pub(super) fn over(
    saved: SavedThread,
    session: &Session,
    app: Option<&Arc<App>>,
    shown: Option<&Arc<Chat>>,
    (job, failed): (&str, bool),
    telling: &Telling,
) {
    let id = saved.id.clone();
    put_back(saved, session, app, shown);
    super::offer::ended(&id, job, failed, telling);
    lists(app);
}

/// The window reads its lists again: a phone's job started or ended.
pub(super) fn lists(app: Option<&Arc<App>>) {
    if let Some(app) = app {
        app.tell(crate::app::AppUpdate::Lists);
    }
}

/// What the model is sent. `fresh`: this worker has not heard the conversation before.
pub(super) fn message(
    order: &Order,
    fresh: bool,
    files: &[AttachedFile],
    folder: &std::path::Path,
) -> String {
    if order.thread.is_some() {
        return compose_message(&order.text, files);
    }
    let mut text = String::new();
    if fresh && !order.earlier.trim().is_empty() {
        text = format!(
            "What was said before, on another computer:\n<earlier>\n{}\n</earlier>\n\n",
            order.earlier.trim()
        );
    }
    text += &compose_message(&order.text, files);
    if order.kind == Some(Kind::Superbot) {
        text += &format!(
            "\n\n(I am writing from my phone. What I attach is in `in/`. Save everything to send me back in `{}`: \
             nothing outside it can be written. Scratch work goes in a folder there whose name starts with a dot.)",
            folder.display()
        );
        return text;
    }
    text += "\n\n(I am writing from my phone. What I attach is in `in/`. Put every file you finish for me directly in \
             `out/`: only those reach me.)";
    text
}

/// Goes on in the conversation this worker had, when the job before this one was done here. `true`: it starts a new one.
pub(super) fn resume(order: &Order, session: &mut Session) -> bool {
    let state = State::load();
    let Some(saved) = state
        .chats
        .get(&order.chat)
        .filter(|going| order.after.as_deref() == Some(going.last.as_str()))
        .and_then(|going| store::load(&going.thread))
    else {
        return true;
    };
    session.restore(saved.id, saved.history);
    false
}

pub(super) fn remember(order: &Order, session: &Session) {
    let thread = session.thread_id().to_owned();
    if let Some(history) = session.history().filter(|h| !h.is_empty()) {
        let folder = session.folder().display().to_string();
        let saved = store::checkpoint(
            &thread,
            &folder,
            &order.seat,
            &order.model,
            Mode::Ask,
            history,
        );
        if saved.is_err() {
            return;
        }
        let mut state = State::load();
        let last = order.id.clone();
        state
            .chats
            .insert(order.chat.clone(), Going { thread, last });
        let _ = state.save();
    }
}

/// Puts what was said back into the person's own conversation, which keeps its name and mode. An open window shows it.
fn put_back(
    mut saved: SavedThread,
    session: &Session,
    app: Option<&Arc<App>>,
    shown: Option<&Arc<Chat>>,
) {
    let Some(history) = session.history().filter(|h| !h.is_empty()) else {
        if let Some(chat) = shown {
            chat.phone_ends(None);
            chat.after_phone();
        }
        return;
    };
    saved.history = history.to_vec();
    saved.updated_at = store::now();
    let chat = shown
        .cloned()
        .or_else(|| app.and_then(|a| a.thread(&saved.id)));
    if chat
        .as_ref()
        .is_some_and(|chat| !chat.phone_ends(Some(saved.clone())))
    {
        // The person wrote there in the same moment. Their window goes on, and this is kept beside it.
        saved.id = uuid::Uuid::new_v4().to_string();
        saved.title += " (from your phone)";
    }
    if let Err(why) = store::save(&saved) {
        vivianne_core::debuglog::log("work", format!("{}: {why}", saved.id));
    }
    if let Some(chat) = chat {
        chat.after_phone();
    }
    crate::sync::reply_saved();
}
