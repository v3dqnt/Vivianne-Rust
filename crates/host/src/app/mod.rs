//! The app around its conversations: the project it is in and the threads open in it. An interface asks for a thread
//! by id, takes its stream of updates once, and draws it.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use tokio::runtime::Runtime;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::chat::controller::{Chat, ChatUpdate};
use crate::chat::setup::new_session;

mod agents;
pub mod banner;
mod export;
pub mod import;
pub mod lists;
pub(crate) mod origins;
mod schedule;

pub use agents::Threads;
pub use export::{ExportTarget, file_stem, write_export};

/// What changed around the conversations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum AppUpdate {
    /// The open threads or the project changed: the lists are worth reading again.
    Lists,
    /// A thread was opened by something other than the person: an automation, a task or another thread. Its id.
    Opened(String),
    /// A thread the person is to be taken to: a saved one that something else wrote to. Its id.
    Show(String),
}

struct Open {
    chat: Arc<Chat>,
    /// Until the interface takes them; everything said before that waits here.
    updates: Option<UnboundedReceiver<ChatUpdate>>,
}

struct State {
    workspace: PathBuf,
    threads: Vec<Open>,
    /// Records the project's edit history for as long as the project is the one shown.
    watching: Option<vivianne_runtime::edits::Watching>,
}

pub struct App {
    state: Mutex<State>,
    runtime: Arc<Runtime>,
    updates: UnboundedSender<AppUpdate>,
}

impl std::fmt::Debug for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("App").finish_non_exhaustive()
    }
}

fn watch(folder: &Path) -> Option<vivianne_runtime::edits::Watching> {
    vivianne_runtime::edits::Recording::for_folder(folder)
        .watch()
        .map_err(|why| vivianne_core::debuglog::log("app", format!("edit history: {why}")))
        .ok()
}

impl App {
    /// The app in `workspace`, which joins the person's folders.
    ///
    /// # Errors
    /// When `workspace` is not a folder.
    pub fn new(
        runtime: Arc<Runtime>,
        workspace: PathBuf,
        updates: UnboundedSender<AppUpdate>,
    ) -> Result<Arc<Self>, String> {
        must_be_folder(&workspace)?;
        arrive(&workspace);
        let watching = watch(&workspace);
        let app = Arc::new(Self {
            state: Mutex::new(State {
                workspace,
                threads: Vec::new(),
                watching,
            }),
            runtime,
            updates,
        });
        *OPEN.lock().unwrap_or_else(PoisonError::into_inner) = Arc::downgrade(&app);
        Ok(app)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Nobody listening is fine: the app carries on.
    pub(crate) fn tell(&self, update: AppUpdate) {
        let _ = self.updates.send(update);
    }

    pub(crate) fn runtime(&self) -> Arc<Runtime> {
        self.runtime.clone()
    }

    /// The project shown.
    #[must_use]
    pub fn workspace(&self) -> PathBuf {
        self.lock().workspace.clone()
    }

    fn open_chats(&self) -> Vec<Arc<Chat>> {
        self.lock()
            .threads
            .iter()
            .map(|open| open.chat.clone())
            .collect()
    }

    /// The open thread with this id.
    #[must_use]
    pub fn thread(&self, id: &str) -> Option<Arc<Chat>> {
        self.open_chats()
            .into_iter()
            .find(|chat| chat.thread_id() == id)
    }

    /// The thread's stream of updates, from its first one. Given once.
    #[must_use]
    pub fn take_updates(&self, id: &str) -> Option<UnboundedReceiver<ChatUpdate>> {
        self.lock()
            .threads
            .iter_mut()
            .find(|open| open.chat.thread_id() == id)?
            .updates
            .take()
    }

    fn add(&self, folder: &Path) -> Result<Arc<Chat>, String> {
        let (session, selection) = new_session(&self.runtime, folder)?;
        let (tx, rx) = unbounded_channel();
        let chat = Chat::new(session, selection, folder.to_path_buf(), tx);
        chat.refresh_figures();
        self.lock().threads.push(Open {
            chat: chat.clone(),
            updates: Some(rx),
        });
        vivianne_telemetry::track("thread.new", serde_json::json!({}));
        self.tell(AppUpdate::Lists);
        Ok(chat)
    }

    /// Starts a thread in the project.
    ///
    /// # Errors
    /// When no model is set up; the words say what is missing.
    pub fn new_thread(&self) -> Result<Arc<Chat>, String> {
        let chat = self.add(&self.workspace())?;
        chat.start_in(origins::start_mode());
        Ok(chat)
    }

    /// The thread the app starts with: the unsent one the last close left a draft in, if there is one and it works in
    /// this project, else a new one. Only at launch: the button for a new thread always starts a new one.
    ///
    /// # Errors
    /// When no model is set up; the words say what is missing.
    pub fn first_thread(&self) -> Result<Arc<Chat>, String> {
        let folder = self.workspace().display().to_string();
        let unsent = crate::saved::composer::latest_unsent(&folder, |id| {
            vivianne_runtime::store::load(id).is_some()
        })
        .filter(|id| self.thread(id).is_none());
        let chat = self.new_thread()?;
        if let Some(id) = unsent {
            chat.adopt_thread(id);
        }
        Ok(chat)
    }

    /// The thread with this id: the open one, or the saved one, opened in the folder it was written in.
    ///
    /// # Errors
    /// When there is no such thread, or no model is set up.
    pub fn open_saved(&self, id: &str) -> Result<Arc<Chat>, String> {
        if let Some(chat) = self.thread(id) {
            return Ok(chat);
        }
        let saved =
            vivianne_runtime::store::load(id).ok_or_else(|| format!("no saved thread: {id}"))?;
        origins::seen(id);
        let chat = self.add(&self.folder_of(&saved)?)?;
        chat.start_in(origins::start_mode());
        chat.restore(saved);
        self.tell(AppUpdate::Lists);
        Ok(chat)
    }

    /// The folder a saved thread is opened in. A conversation with the Superbot, and work it handed over, is opened
    /// in its own folder and never in a project, where the coding agent would answer it.
    fn folder_of(&self, saved: &vivianne_runtime::store::SavedThread) -> Result<PathBuf, String> {
        let origin = saved.origin.clone().read(&saved.provider, &saved.model);
        let own = if origin.bot {
            crate::superbot::folder()
        } else {
            PathBuf::from(&saved.workspace)
        };
        if crate::superbot::owns(&own) {
            std::fs::create_dir_all(&own).map_err(|e| e.to_string())?;
        }
        Ok(if own.is_dir() { own } else { self.workspace() })
    }

    /// A conversation with the Superbot: the saved one with this id, or else one nothing has been said in yet.
    ///
    /// # Errors
    /// When there is no such thread, or no model is set up.
    pub fn open_superbot(&self, id: Option<&str>) -> Result<Arc<Chat>, String> {
        let folder = crate::superbot::folder();
        if let Some(id) = id {
            let chat = self.open_saved(id)?;
            return if chat.workspace() == folder {
                Ok(chat)
            } else {
                Err("That is not a conversation with your Superbot.".to_owned())
            };
        }
        let unused = self
            .open_chats()
            .into_iter()
            .find(|chat| chat.workspace() == folder && chat.is_empty());
        if let Some(chat) = unused {
            return Ok(chat);
        }
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let chat = self.add(&folder)?;
        chat.start_in(origins::start_mode());
        Ok(chat)
    }

    /// Closes an open thread, stopping what it was doing. `false` if it was not open.
    pub fn close(&self, id: &str) -> bool {
        let Some(chat) = self.thread(id) else {
            return false;
        };
        chat.cancel();
        self.lock()
            .threads
            .retain(|open| !Arc::ptr_eq(&open.chat, &chat));
        self.tell(AppUpdate::Lists);
        true
    }

    /// Looks at another project without starting a thread in it. Threads open elsewhere stay open.
    ///
    /// # Errors
    /// When `folder` is not a folder.
    pub fn browse(&self, folder: &Path) -> Result<(), String> {
        must_be_folder(folder)?;
        // The Superbot's folders are no project: their threads are shown from where the window is.
        if self.workspace() == folder || crate::superbot::owns(folder) {
            return Ok(());
        }
        arrive(folder);
        let watching = watch(folder);
        let mut state = self.lock();
        state.workspace = folder.to_path_buf();
        state.watching = watching;
        drop(state);
        self.tell(AppUpdate::Lists);
        Ok(())
    }

    /// Works in another project: goes there and starts a thread. The thread the choice was made in (`leaving`) makes
    /// way for it if nothing was said there.
    ///
    /// # Errors
    /// When `folder` is not a folder, or no model is set up.
    pub fn switch(&self, folder: &Path, leaving: Option<&str>) -> Result<Arc<Chat>, String> {
        must_be_folder(folder)?;
        if let Some(chat) = leaving.and_then(|id| self.thread(id)) {
            if chat.workspace() == folder {
                return Ok(chat);
            }
            if chat.is_empty() {
                self.close(&chat.thread_id());
            }
        }
        self.browse(folder)?;
        self.new_thread()
    }

    /// Goes to an open thread, and to its project if that is another one.
    ///
    /// # Errors
    /// When it is not open, or its folder is gone.
    pub fn go_to(&self, id: &str) -> Result<Arc<Chat>, String> {
        let chat = self
            .thread(id)
            .ok_or_else(|| format!("that thread is not open: {id}"))?;
        self.browse(chat.workspace())?;
        Ok(chat)
    }

    /// Tasks that were running or waiting in this project when the app last closed: each opens in the thread it was
    /// in, with the message that resumes it ready to send. Nothing runs until the person sends it. Their ids.
    pub fn offer_resumable(&self) -> Vec<String> {
        use vivianne_runtime::{ledger, store};
        let workspace = self.workspace().display().to_string();
        let mut offered = Vec::new();
        for task in ledger::resumable(&workspace, |id| store::load(id).is_some()) {
            let Ok(chat) = self.open_saved(&task.key) else {
                continue;
            };
            // Offered once: whether or not it is taken up, it is not a cut-off run on the next launch too.
            ledger::finish(
                &task.key,
                ledger::Outcome::Paused("interrupted when the app closed".to_owned()),
            );
            chat.offer_resume();
            self.tell(AppUpdate::Opened(task.key.clone()));
            offered.push(task.key);
        }
        offered
    }
}

static OPEN: std::sync::Mutex<std::sync::Weak<App>> = std::sync::Mutex::new(std::sync::Weak::new());

/// The app of the window that is open, for the pages that are asked for without one.
pub(crate) fn current() -> Option<Arc<App>> {
    let open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    open.upgrade()
}

fn must_be_folder(folder: &Path) -> Result<(), String> {
    if folder.is_dir() {
        Ok(())
    } else {
        Err(format!("not a folder: {}", folder.display()))
    }
}

/// What happens on coming to a project: it is remembered.
fn arrive(folder: &Path) {
    if let Err(why) = vivianne_runtime::projects::add_folder(folder) {
        vivianne_core::debuglog::log("app", format!("project not remembered: {why}"));
    }
    crate::services::start_bar();
}
