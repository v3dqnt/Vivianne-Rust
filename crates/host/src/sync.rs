//! Saved conversations and memories kept the same on a person's devices (`vivianne_hub_client::{sync, memory}`). Off until turned on, and
//! only the user can turn it on: the switch lives in `~/.viv`, which no repository writes. `viv sync` and the app
//! both go through here; the app also does it by itself (see [`start`]).

use std::any::Any;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::Notify;
use vivianne_ai::inference::usage_store;
use vivianne_hub_client::memory::Kept;
use vivianne_hub_client::sync::{Local, Report, State};
use vivianne_hub_client::usage::Row;
use vivianne_hub_client::{Client, Error, Http, config};
use vivianne_memory::sync::{self as shared, List, Part};
use vivianne_runtime::store::{self, SavedThread};

use crate::app::{App, AppUpdate};

const BUSY: &str = "a sync is already running";
pub(crate) const SIGN_IN: &str = "Sign in from Vivianne first: sync uses the same account.";
/// How often the app looks for what other devices did, and sends usage.
const LOOK_EVERY: Duration = Duration::from_secs(5 * 60);
const USAGE_EVERY: Duration = Duration::from_secs(60 * 60);
/// A moment after a reply ends, so a queued message going out right behind it is not raced.
const AFTER_A_REPLY: Duration = Duration::from_secs(5);

/// When conversations were last compared, in milliseconds, and why the last try failed.
static LAST: std::sync::Mutex<(Option<u64>, Option<String>)> = std::sync::Mutex::new((None, None));

#[must_use]
pub(crate) fn last() -> (Option<u64>, Option<String>) {
    LAST.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

fn note(problem: Option<&str>) {
    let mut last = LAST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if problem.is_none() {
        last.0 = Some(store::now().saturating_mul(1000));
    }
    last.1 = problem.map(str::to_owned);
}

static REPLY_SAVED: LazyLock<Notify> = LazyLock::new(Notify::new);

/// A chat saved a finished reply: it is sent shortly.
pub(crate) fn reply_saved() {
    REPLY_SAVED.notify_one();
}

/// Keeps sync going for as long as the app is open. It does nothing while the switch is off. Once.
pub fn start(app: Arc<App>) {
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    app.runtime().spawn(keep(Some(app.clone())));
}

/// Syncs while the switch is on, for as long as it is polled. `app`: the open window, if there is one.
pub async fn keep(app: Option<Arc<App>>) {
    let mut failures = 0;
    let mut reported: Option<Instant> = None;
    loop {
        if is_on() {
            let usage = reported.is_none_or(|at| at.elapsed() >= USAGE_EVERY);
            let workspace = match &app {
                Some(app) => app.workspace().to_path_buf(),
                None => std::env::current_dir().unwrap_or_default(),
            };
            let workspace = workspace.display().to_string();
            match sync_now(workspace, app.clone(), false, usage).await {
                Ok(report) => {
                    failures = 0;
                    for (id, why) in &report.skipped {
                        vivianne_core::debuglog::log("sync", format!("{id}: {why}"));
                    }
                    if usage {
                        reported = Some(Instant::now());
                    }
                    if let Some(app) = &app
                        && !(report.pulled.is_empty() && report.kept_both.is_empty())
                    {
                        app.tell(AppUpdate::Lists);
                    }
                }
                Err(why) if why == BUSY => {}
                Err(why) => {
                    failures = (failures + 1).min(3);
                    vivianne_core::debuglog::log("sync", why);
                }
            }
        }
        // A service that is failing is asked less often, whatever is said meanwhile.
        let wait = LOOK_EVERY * (1 << failures);
        if failures > 0 {
            tokio::time::sleep(wait).await;
        } else if tokio::time::timeout(wait, REPLY_SAVED.notified())
            .await
            .is_ok()
        {
            tokio::time::sleep(AFTER_A_REPLY).await;
        }
    }
}

#[must_use]
pub fn is_on() -> bool {
    Switch::load().on
}

/// # Errors
/// The switch cannot be written.
pub fn turn_on() -> Result<(), String> {
    let mut switch = Switch::load();
    if !switch.on {
        (switch.on, switch.since) = (true, store::now());
    }
    switch.memory = true;
    if switch.device.is_empty() {
        switch.device = uuid::Uuid::new_v4().to_string();
    }
    switch.save()
}

/// # Errors
/// The switch cannot be written.
pub fn turn_off() -> Result<(), String> {
    let switch = Switch::load();
    if !switch.on {
        return Ok(());
    }
    Switch {
        on: false,
        ..switch
    }
    .save()
}

/// Whether a conversation is one with the Superbot, such as every one the phone wrote.
fn of_the_bot(thread: &Value) -> bool {
    let text = |key: &str| thread[key].as_str().unwrap_or_default();
    let marked = vivianne_runtime::origin::Origin {
        bot: thread["origin"]["bot"].as_bool().unwrap_or(false),
        ..Default::default()
    };
    marked.read(text("provider"), text("model")).bot
}

struct Threads {
    workspace: String,
    /// The window's app, so an open chat takes what was fetched.
    app: Option<Arc<App>>,
}

impl Local for Threads {
    fn ids(&self) -> Vec<String> {
        store::list_everywhere()
            .into_iter()
            // What the phone gave this computer is in the phone's own conversation already.
            .filter(|(folder, _)| !crate::work::is_job_folder(folder))
            .map(|(_, thread)| thread.id)
            .collect()
    }
    fn load(&self, id: &str) -> Option<Value> {
        serde_json::to_value(store::load(id)?).ok()
    }
    fn save(&self, _: &str, thread: &Value) -> Result<(), String> {
        let thread: SavedThread = serde_json::from_value(thread.clone())
            .map_err(|e| format!("not a saved conversation: {e}"))?;
        // The open chat first: one that is mid-reply would write its own history over this on finishing.
        if let Some(chat) = self.app.as_ref().and_then(|app| app.thread(&thread.id))
            && !chat.restore(thread.clone())
        {
            return Err("a run is working on it".to_owned());
        }
        store::save(&thread)
    }
    fn lease(&self, id: &str) -> Option<Box<dyn Any + Send>> {
        let held = store::lease(id).ok()?;
        // A run lets go of the lease a moment before its last save. Asking the open chat waits for that save.
        if let Some(chat) = self.app.as_ref().and_then(|app| app.thread(id))
            && chat.is_running()
        {
            return None;
        }
        Some(Box::new(held))
    }
    fn workspace(&self) -> String {
        self.workspace.clone()
    }
    fn workspace_for(&self, thread: &Value) -> String {
        if of_the_bot(thread) {
            crate::superbot::folder().display().to_string()
        } else {
            self.workspace()
        }
    }
    fn home(&self, thread: &Value) -> Value {
        // A conversation with the Superbot lives in no project.
        if of_the_bot(thread) {
            return Value::Null;
        }
        let folder = thread["workspace"].as_str().unwrap_or_default();
        let folder = std::path::Path::new(folder).file_name();
        match (crate::work::id(), folder) {
            (Ok(worker), Some(folder)) => serde_json::json!({
                "worker": worker,
                "name": crate::work::computer_name(),
                "folder": folder.to_string_lossy(),
            }),
            _ => Value::Null,
        }
    }
    fn new_id(&self) -> String {
        uuid::Uuid::new_v4().to_string()
    }
}

struct Shared(Part);

#[async_trait]
impl Kept for Shared {
    type List = List;
    fn part(&self) -> &'static str {
        self.0.name()
    }
    async fn join(&self) -> Result<(), String> {
        shared::join(self.0).await
    }
    async fn next(&self) -> Result<Option<List>, String> {
        shared::next(self.0).await
    }
    async fn sent(&self, list: List, replies: Vec<Value>) -> Result<(), String> {
        shared::sent(self.0, list, replies).await
    }
    async fn held(&self) -> Result<u64, String> {
        shared::held(self.0).await
    }
    async fn take(&self, packed: Vec<u8>, rev: u64) -> Result<bool, String> {
        shared::take(self.0, packed, rev).await
    }
}

/// Empties the person's memory in their account, when it is kept there: erased here alone, it would come back.
///
/// # Errors
/// The service did not do it. Nothing should be erased here either then.
pub(crate) async fn erase_life() -> Result<(), String> {
    let switch = Switch::load();
    if !switch.on || !switch.memory {
        return Ok(());
    }
    match client().await?.erase_memory(Part::Life.name()).await {
        Ok(()) | Err(Error::NotFound) => Ok(()),
        Err(why) => Err(format!(
            "Nothing was erased, because your account could not be reached: {why}"
        )),
    }
}

fn file(name: &str) -> Result<PathBuf, String> {
    Ok(vivianne_ai::paths::viv_agent_dir()?.join(name))
}

/// Whether sync is on, and since when. Only turning it on or off writes it.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Switch {
    on: bool,
    since: u64,
    /// Memories too. Not for those who turned sync on before it covered them, until they turn it on again.
    #[serde(default)]
    memory: bool,
    /// What this device's usage is filed under.
    #[serde(default)]
    device: String,
}

impl Switch {
    fn load() -> Self {
        file("sync.json")
            .ok()
            .and_then(|p| serde_json::from_slice(&std::fs::read(p).ok()?).ok())
            .unwrap_or_default()
    }
    fn save(&self) -> Result<(), String> {
        let path = file("sync.json")?;
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| e.to_string())
    }
}

/// The service and this device's sign-in to it.
///
/// # Errors
/// Nobody is signed in, or the saved address may not be used.
pub async fn client() -> Result<Client<Http>, String> {
    let address = config::address().ok_or("The saved service address may not be used.")?;
    // A service on this machine, for trying things out, may be given its token directly. A hosted one may not: a
    // token in the environment would be in reach of every command the agent runs.
    let local = address.starts_with("http://");
    // A test run stops here for any address but this machine's, before a sign-in is looked for.
    config::may_reach(&address)?;
    let token = match std::env::var("VIV_HUB_TOKEN") {
        Ok(token) if local => Some(token),
        _ => config::token(&address).await?,
    };
    if token.is_none() {
        return Err(SIGN_IN.to_owned());
    }
    let transport = Http::new(&address)?;
    Ok(Client::new(transport, token))
}

/// One sync. `all` sends the threads from before sync was turned on too. `workspace` is where a thread new to this
/// device works; `usage` reports what was used as well.
///
/// # Errors
/// Sync is off or already running, nobody is signed in, or the service did not take it.
pub async fn sync_now(
    workspace: String,
    app: Option<Arc<App>>,
    all: bool,
    usage: bool,
) -> Result<Report, String> {
    let switch = Switch::load();
    if !switch.on {
        return Err("Sync is off. Turn it on with `viv sync on`.".to_owned());
    }
    // Two syncs at once would each write over what the other remembered.
    let _one = store::lease("sync-engine").map_err(|_| BUSY.to_owned())?;
    let path = file("sync-state.json")?;
    let mut state = State::load(&path);
    (state.on, state.since) = (true, switch.since);
    let client = client().await?;
    let threads = Threads { workspace, app };
    let mut done = client.sync(&threads, &mut state, all).await;
    // What did go through is remembered even when the rest failed.
    state.save(&path)?;
    note(done.as_ref().err().map(ToString::to_string).as_deref());
    if let (Ok(report), true) = (&mut done, switch.memory) {
        for part in Part::ALL {
            match client.sync_memory(&Shared(part)).await {
                // A service without it yet.
                Ok(_) | Err(Error::NotFound) => {}
                Err(why) => {
                    let name = format!("{} memory", part.name());
                    report.skipped.push((name, why.to_string()));
                }
            }
        }
    }
    if usage && done.is_ok() {
        report_usage(&client, &switch, all)
            .await
            .map_err(|e| format!("usage was not reported: {e}"))?;
    }
    done.map_err(|e| match e {
        Error::NotFound => "the service does not have sync yet".to_owned(),
        other => other.to_string(),
    })
}

/// Sends what this device used, per day and model, from the day sync was turned on (`all`: every day).
async fn report_usage(client: &Client<Http>, switch: &Switch, all: bool) -> Result<(), Error> {
    if switch.device.is_empty() {
        return Ok(());
    }
    usage_store::flush_all().await;
    let days_on = store::now().saturating_sub(switch.since) / 86_400;
    let since = usage_store::days_ago_key(i64::try_from(days_on).unwrap_or(0));
    let rows: Vec<Row> = usage_store::read_history_by_model()
        .await
        .into_iter()
        .filter(|(day, _)| all || *day >= since)
        .flat_map(|(day, models)| {
            models.into_iter().map(move |(model, used)| Row {
                day: day.clone(),
                model,
                requests: u64::from(used.requests),
                input: used.input,
                output: used.output,
                cache_read: used.cache_read,
                cache_write: used.cache_write,
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                cost_micros: (used.cost.max(0.0) * 1e6).round() as u64,
                cost_partial: used.has_unknown_cost,
            })
        })
        .collect();
    client.report_usage(&switch.device, &rows).await
}
