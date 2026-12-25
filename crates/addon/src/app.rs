//! The app around its conversations: projects, the threads open in them, and the lists beside them.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use napi::bindgen_prelude::AsyncTask;
use napi::{Env, JsFunction, Result};
use napi_derive::napi;
use vivianne_host::app::App;
use vivianne_host::chat::controller::Chat;

use crate::chat::{ChatHandle, failed, json, listener, show};
use crate::job::Job;
use crate::settings::change;

#[napi]
pub struct AppHandle {
    app: Arc<App>,
}

impl std::fmt::Debug for AppHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppHandle").finish_non_exhaustive()
    }
}

/// The app in `workspace`. Listening does not keep the program running by itself.
#[napi(
    catch_unwind,
    ts_args_type = "workspace: string, onUpdates: (json: string) => void"
)]
#[allow(dead_code)]
pub fn open_app(env: Env, workspace: String, on_updates: JsFunction) -> Result<AppHandle> {
    let runtime = crate::runtime()?;
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let app = App::new(runtime.clone(), PathBuf::from(workspace), tx).map_err(failed)?;
    listener(env, &runtime, on_updates, rx, |_| {})?;
    Ok(AppHandle { app })
}

fn id_of(chat: std::result::Result<Arc<Chat>, String>) -> Result<String> {
    chat.map(|chat| chat.thread_id()).map_err(failed)
}

#[napi]
impl AppHandle {
    /// Lets agents reach the threads here, and starts what is due by itself.
    #[napi(catch_unwind)]
    pub fn start(&self) {
        self.app.connect_agents();
        self.app.start_scheduler();
        vivianne_host::sync::start(self.app.clone());
        vivianne_host::work::start(&self.app);
    }

    #[napi(catch_unwind)]
    pub fn workspace(&self) -> String {
        self.app.workspace().display().to_string()
    }

    /// Starts a thread in the project. Its id.
    #[napi(catch_unwind)]
    pub fn new_thread(&self) -> Result<String> {
        id_of(self.app.new_thread())
    }

    /// The thread the app starts with: the one with an unsent draft the last close left, or a new one. Its id.
    #[napi(catch_unwind)]
    pub fn first_thread(&self) -> Result<String> {
        id_of(self.app.first_thread())
    }

    #[allow(clippy::needless_pass_by_value)]
    /// Opens a saved thread, or finds the open one. Its id.
    #[napi(catch_unwind)]
    pub fn open_saved(&self, id: String) -> Result<String> {
        id_of(self.app.open_saved(&id))
    }

    #[allow(clippy::needless_pass_by_value)]
    /// An open thread's calls; `null` if it is not open.
    #[napi(catch_unwind)]
    pub fn thread(&self, id: String) -> Option<ChatHandle> {
        self.app.thread(&id).map(|chat| ChatHandle { chat })
    }

    /// Follows an open thread, from its first update. Once per thread: `false` after that, or if it is not open.
    #[napi(
        catch_unwind,
        ts_args_type = "id: string, onUpdates: (json: string) => void"
    )]
    #[allow(clippy::needless_pass_by_value, clippy::semicolon_if_nothing_returned)]
    pub fn listen(&self, env: Env, id: String, on_updates: JsFunction) -> Result<bool> {
        let (Some(chat), Some(rx)) = (self.app.thread(&id), self.app.take_updates(&id)) else {
            return Ok(false);
        };
        let shown = Arc::downgrade(&chat);
        let runtime = crate::runtime()?;
        listener(env, &runtime, on_updates, rx, move |update| {
            show(&shown, update)
        })?;
        Ok(true)
    }

    #[allow(clippy::needless_pass_by_value)]
    #[napi(catch_unwind)]
    pub fn close(&self, id: String) -> bool {
        self.app.close(&id)
    }

    #[allow(clippy::needless_pass_by_value)]
    #[napi(catch_unwind)]
    pub fn browse(&self, folder: String) -> Result<()> {
        self.app.browse(Path::new(&folder)).map_err(failed)
    }

    #[allow(clippy::needless_pass_by_value)]
    /// Works in another project, in a new thread there. Its id.
    #[napi(catch_unwind)]
    pub fn switch_project(&self, folder: String, leaving: Option<String>) -> Result<String> {
        id_of(self.app.switch(Path::new(&folder), leaving.as_deref()))
    }

    #[allow(clippy::needless_pass_by_value)]
    /// Goes to an open thread and its project.
    #[napi(catch_unwind)]
    pub fn go_to(&self, id: String) -> Result<()> {
        id_of(self.app.go_to(&id)).map(|_| ())
    }

    /// Gives a thread a message from a page, such as a review's findings; a busy one gets it when it is idle.
    #[napi(ts_return_type = "Promise<string>")]
    pub fn hand_over(&self, id: String, text: String) -> AsyncTask<Job> {
        let app = self.app.clone();
        change(move || async move { app.hand_over(&id, text).await })
    }

    /// Opens the threads that were cut off when the app last closed. Their ids, as JSON.
    #[napi(catch_unwind)]
    pub fn offer_resumable(&self) -> Result<String> {
        json(&self.app.offer_resumable())
    }

    /// The sidebar, as JSON.
    #[napi(catch_unwind, ts_return_type = "Promise<string>")]
    pub fn sidebar(&self) -> AsyncTask<Job> {
        let app = self.app.clone();
        Job::task(move || json(&app.sidebar()))
    }

    /// Home's threads, as JSON.
    #[napi(catch_unwind, ts_return_type = "Promise<string>")]
    pub fn thread_rows(&self) -> AsyncTask<Job> {
        let app = self.app.clone();
        Job::task(move || json(&app.thread_rows()))
    }

    #[allow(clippy::needless_pass_by_value)]
    /// Keeps a picture as the project's banner; `null` takes it away.
    #[napi(catch_unwind)]
    pub fn set_banner(&self, picture: Option<String>) -> Result<()> {
        self.app
            .set_banner(picture.as_deref().map(Path::new))
            .map_err(failed)
    }

    #[allow(clippy::needless_pass_by_value)]
    /// `{folder, name}` for a save dialog, as JSON; `null` if the thread is not open.
    #[napi(catch_unwind)]
    pub fn export_target(&self, id: String, zip: bool) -> Result<String> {
        json(&self.app.export_target(&id, zip))
    }

    /// Writes the thread to `path`; the thread says how it went.
    #[napi(catch_unwind, ts_return_type = "Promise<string>")]
    pub fn export(&self, id: String, path: String, zip: bool) -> AsyncTask<Job> {
        let app = self.app.clone();
        Job::task(move || {
            app.export(&id, Path::new(&path), zip);
            Ok(String::new())
        })
    }
}

#[allow(clippy::needless_pass_by_value, dead_code)]
/// What a thread's row says on hover, as JSON, or nothing when the thread is not on disk.
#[napi(catch_unwind)]
pub fn thread_info(id: String) -> Result<Option<String>> {
    vivianne_host::app::lists::thread_info(&id)
        .map(|info| json(&info))
        .transpose()
}

#[allow(dead_code)]
/// The sessions a coding agent remembers for this folder, as JSON.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn agent_sessions(agent: String, workspace: String) -> AsyncTask<Job> {
    crate::providers::read(move || async move {
        let found = vivianne_host::app::import::sessions(&agent, &workspace).await?;
        serde_json::to_string(&found).map_err(|e| e.to_string())
    })
}

#[allow(dead_code)]
/// Brings one of them in as a thread; its id.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn import_session(
    agent: String,
    session: String,
    title: String,
    workspace: String,
) -> AsyncTask<Job> {
    crate::providers::read(move || async move {
        vivianne_host::app::import::import(&agent, &session, &title, &workspace).await
    })
}

#[allow(dead_code)]
/// Brings in other agents' sessions for this folder, when the setting allows; how many, as text.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn auto_import(workspace: String) -> AsyncTask<Job> {
    crate::providers::read(move || async move {
        vivianne_host::app::import::auto(&workspace)
            .await
            .map(|made| made.to_string())
    })
}

#[allow(clippy::unnecessary_wraps, dead_code)]
#[napi(catch_unwind)]
pub fn auto_import_on() -> Result<bool> {
    Ok(vivianne_host::saved::ui_state::import_sessions())
}

/// Whether the first-run walk-through is over.
#[napi(catch_unwind)]
pub fn onboarded() -> Result<bool> {
    Ok(vivianne_host::saved::ui_state::onboarded())
}

#[napi(catch_unwind)]
pub fn set_onboarded(done: bool) -> Result<()> {
    vivianne_host::saved::ui_state::save_onboarded(done);
    Ok(())
}

#[allow(clippy::unnecessary_wraps, dead_code)]
#[napi(catch_unwind)]
pub fn set_auto_import(on: bool) -> Result<()> {
    vivianne_host::saved::ui_state::save_import_sessions(on);
    Ok(())
}
