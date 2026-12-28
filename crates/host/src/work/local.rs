//! Work the Superbot hands over on this computer: the same order and run as a job from the phone, with nothing sent to
//! any service. It needs no switch and no sign-in. Each is done in a thread of its own or one of the person's, and what
//! came of it goes back to the conversation that asked.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;
use tokio::sync::mpsc::unbounded_channel;
use vivianne_bots::prompt::outside;
use vivianne_core::{Mode, Role};
use vivianne_hub_client::{Client, Request, Transport};
use vivianne_projects::jobs::Order;
use vivianne_providers::Provider;
use vivianne_runtime::origin::{By, Handed, Stands};
use vivianne_runtime::store::{self, SavedThread};
use vivianne_tools::confinement::{Confinement, SandboxMode, mode_from_setting};

use super::job::{Bench, End, MakeAgent, Word, chosen_agent};
use super::telling::Said;
use super::{find, new_project, offer};
use crate::app::{App, origins};

/// The most handed-over work going at once.
const MOST_GOING: usize = 4;
/// The most of its last words a report carries.
const MOST_SAID: usize = 4000;
/// How long a report waits for its conversation to be idle before it is left for the next start.
const HOLD: Duration = Duration::from_secs(30 * 60);
const LOOK: Duration = Duration::from_millis(250);

static GOING: AtomicUsize = AtomicUsize::new(0);

/// What runs the work. A test gives a model of its own.
#[derive(Clone)]
pub(crate) struct Means {
    pub make: MakeAgent,
    pub held: Option<bool>,
    pub judge: Option<Arc<dyn Provider>>,
}

impl Default for Means {
    fn default() -> Self {
        Self {
            make: Arc::new(chosen_agent),
            held: None,
            judge: None,
        }
    }
}

/// One piece of work, settled: nothing in it is chosen again.
#[derive(Debug, Clone)]
pub(crate) struct Work {
    /// The Superbot conversation that asked.
    pub asker: String,
    pub title: String,
    pub order: Order,
    /// Coding work names a project or a thread, or has one found. Other work has a folder of its own.
    pub code: bool,
    /// The model was named: a thread that is found moves to it.
    pub picked: bool,
}

/// Nothing here is ever sent anywhere.
#[derive(Debug, Clone, Copy)]
struct Nowhere;

#[async_trait]
impl Transport for Nowhere {
    async fn send(&self, _: &Request, _: Option<&str>) -> Result<(u16, Value), String> {
        Err("work on this computer uses no service".to_owned())
    }
}

/// Counts one piece of work for as long as it is going.
struct Slot;

impl Slot {
    fn take() -> Result<Self, String> {
        GOING
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
                (n < MOST_GOING).then_some(n + 1)
            })
            .map(|_| Self)
            .map_err(|_| {
                format!("{MOST_GOING} pieces of work are going already. Wait for one to end.")
            })
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        GOING.fetch_sub(1, Ordering::SeqCst);
    }
}

static ASKS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

fn asks() -> MutexGuard<'static, BTreeMap<String, String>> {
    ASKS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// All of what `thread`'s work last asked for: a coding agent's question carries no tool call to read it from.
pub(crate) fn asked(thread: &str) -> Option<String> {
    asks().get(thread).cloned()
}

/// What work here may write is never wider than what its folder's settings and its thread allow.
pub(crate) fn narrow(access: &Confinement, folder: &Path, thread: Option<&str>) {
    let rank = |m: SandboxMode| SandboxMode::ALL.iter().position(|x| *x == m);
    let settings = vivianne_runtime::config::resolve(folder, None)
        .sandbox
        .value;
    let stored = thread.and_then(|id| crate::saved::ui_state::thread(id).sandbox);
    for name in [settings, stored].into_iter().flatten() {
        let mode = mode_from_setting(Some(&name)).0;
        // Full access is the mode of a box nothing has set.
        if !access.is_confined() && mode != SandboxMode::DangerFullAccess
            || rank(mode) < rank(access.get())
        {
            access.set(mode);
        }
    }
}

fn restricted(folder: &Path, thread: Option<&str>) -> bool {
    let access = Confinement::default();
    narrow(&access, folder, thread);
    access.is_confined()
}

/// A coding agent cannot be held to a file mode, so where the person set one it asks.
pub(crate) fn mode_for(seat: &str, mode: Mode, restricted: bool) -> Mode {
    if restricted && seat == vivianne_providers::acp::PROVIDER {
        Mode::Ask
    } else {
        mode
    }
}

/// Starts the work and comes back at once.
pub(crate) fn launch(app: &Arc<App>, work: Work, means: Means) -> Result<(), String> {
    let slot = Slot::take()?;
    let app = app.clone();
    app.runtime().spawn(async move {
        let _slot = slot;
        let (title, asker) = (work.title.clone(), work.asker.clone());
        if let Err(why) = run(&app, work, means).await {
            tell(&app, &asker, &words(&title, "was not started", &why)).await;
        }
    });
    Ok(())
}

fn words(title: &str, how: &str, more: &str) -> String {
    let more: String = more.chars().take(MOST_SAID).collect();
    outside("their computers", &format!("\"{title}\" {how}.\n{more}"))
}

/// Gives the conversation the news once it is idle. `false`: it could not be told.
async fn tell(app: &Arc<App>, asker: &str, text: &str) -> bool {
    let until = tokio::time::Instant::now() + HOLD;
    loop {
        match app.open_saved(asker) {
            Ok(chat) if chat.hears(text) => return true,
            Ok(_) => {}
            Err(why) => {
                vivianne_core::debuglog::log("work", format!("{asker}: {why}"));
                return false;
            }
        }
        if tokio::time::Instant::now() >= until {
            return false;
        }
        tokio::time::sleep(LOOK).await;
    }
}

/// Changes how a thread's work stands.
fn mark(thread: &str, change: impl FnOnce(&mut Handed)) {
    let done = store::change_origin(thread, |origin| {
        if let Some(handed) = origin.handed.as_mut() {
            change(handed);
        }
    });
    if let Err(why) = done {
        vivianne_core::debuglog::log("work", format!("{thread}: {why}"));
    }
}

/// Delivers what a thread's asker has still to hear.
async fn report(app: &Arc<App>, thread: &str) {
    let Some(handed) = store::whereabouts(thread).and_then(|(_, o)| o.handed) else {
        return;
    };
    let Some(text) = handed.report else { return };
    if tell(app, &handed.asker, &text).await {
        mark(thread, |h| {
            if h.report.as_deref() == Some(text.as_str()) {
                h.report = None;
            }
        });
    }
}

/// What the app closed on is said to have failed, and what was not yet told is told.
pub(crate) fn recover(app: &Arc<App>) {
    let app = app.clone();
    app.runtime().spawn(async move {
        for (_, thread) in store::list_everywhere() {
            let Some(handed) = &thread.origin.handed else {
                continue;
            };
            // A lease that can be taken means nobody is working on it.
            if handed.stands == Stands::Going && store::lease(&thread.id).is_ok() {
                let why = "Vivianne closed while it was working.";
                let text = words(&thread.title, "did not finish", why);
                mark(&thread.id, |h| {
                    (h.stands, h.fresh) = (Stands::Failed, true);
                    h.said = Some(why.to_owned());
                    h.report = Some(text);
                });
            }
            if store::whereabouts(&thread.id)
                .is_some_and(|(_, o)| o.handed.is_some_and(|h| h.report.is_some()))
            {
                let (app, id) = (app.clone(), thread.id);
                tokio::spawn(async move { report(&app, &id).await });
            }
        }
    });
}

/// The thread the work is done in, saved and marked before anything runs, so that it is seen at once.
fn prepare(work: &mut Work, worker: &str, running: bool) -> Result<(String, Mode), String> {
    let handed = Handed {
        asker: work.asker.clone(),
        thinking: work.order.thinking.clone(),
        ..Handed::default()
    };
    let order = &mut work.order;
    // One at a time, so that two hand-overs cannot both find a thread free.
    static TAKING: Mutex<()> = Mutex::new(());
    let _taking = TAKING.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(id) = order.thread.clone() {
        let saved =
            store::load(&id).ok_or("That conversation is not on this computer any more.")?;
        let earlier = store::whereabouts(&id).and_then(|(_, o)| o.handed);
        if running
            || store::lease(&id).is_err()
            || earlier.is_some_and(|h| {
                // News that nobody is left to hear does not hold the thread.
                h.stands == Stands::Going || (h.report.is_some() && store::load(&h.asker).is_some())
            })
        {
            return Err("That thread is busy. Give it again when it is free.".to_owned());
        }
        store::change_origin(&id, |origin| origin.handed = Some(handed))?;
        let seat = if order.switch_model {
            &order.seat
        } else {
            &saved.provider
        };
        let mode = mode_for(
            seat,
            saved.mode,
            restricted(Path::new(&saved.workspace), Some(&id)),
        );
        return Ok((id, mode));
    }
    let folder: PathBuf = match offer::folder_of(order, worker)? {
        Some(folder) => folder,
        None if work.code => return Err("It needs a project.".to_owned()),
        None => {
            let folder = crate::superbot::jobs().join(&order.id);
            std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
            folder
        }
    };
    let (id, mode) = (uuid::Uuid::new_v4().to_string(), origins::start_mode());
    store::save(&SavedThread {
        id: id.clone(),
        workspace: folder.display().to_string(),
        title: work.title.clone(),
        title_source: "auto".to_owned(),
        provider: order.seat.clone(),
        model: order.model.clone(),
        mode,
        updated_at: store::now(),
        history: Vec::new(),
        parent: None,
        origin: vivianne_runtime::origin::Origin {
            by: By::SuperbotHere,
            job: Some(order.id.clone()),
            handed: Some(handed),
            ..Default::default()
        },
    })?;
    if work.code {
        order.project = None;
    } else {
        order.text += &format!(
            "\n\n(Save everything to hand back in `{}`: nothing outside it can be written.)",
            folder.display()
        );
    }
    order.thread = Some(id.clone());
    // Its thread has this model already; a coding agent's own model is taken up with it.
    order.switch_model = true;
    let mode = mode_for(&order.seat, mode, restricted(&folder, None));
    Ok((id, mode))
}

/// A run that was stopped leaves nothing said, and an empty thread is listed nowhere: the task stays in it.
fn keep(thread: &str, task: &str) {
    if let Some(mut saved) = store::load(thread).filter(|s| s.history.is_empty()) {
        saved.history = vec![vivianne_core::Message::new(Role::User, task)];
        if let Err(why) = store::save(&saved) {
            vivianne_core::debuglog::log("work", format!("{thread}: {why}"));
        }
    }
}

async fn run(app: &Arc<App>, mut work: Work, means: Means) -> Result<(), String> {
    let worker = super::id()?;
    work.order.worker = Some(worker.clone());
    let (said, mut heard) = unbounded_channel::<Said>();
    // Which project, when the person and the bot named none.
    if work.code && work.order.project.is_none() && work.order.thread.is_none() {
        let judge = means.judge.clone();
        let name = super::computer_name();
        let found = find::settle(&mut work.order, &worker, &name, Some(app), judge, &said).await?;
        if !found {
            let mut spots = String::new();
            while let Ok(event) = heard.try_recv() {
                for spot in event.body["spots"].as_array().into_iter().flatten() {
                    let name = spot["name"].as_str().unwrap_or_default();
                    let id = spot["project"].as_str().unwrap_or_default();
                    spots += &format!("\n- {name} (project id {id})");
                }
            }
            let more = format!("Ask them which of these it belongs in, then give it again:{spots}");
            let text = words(
                &work.title,
                "was not started: it is not clear which project",
                &more,
            );
            tell(app, &work.asker, &text).await;
            return Ok(());
        }
        // Where nothing was picked, the conversation found goes on with its own model.
        work.order.switch_model &= work.picked;
    }
    new_project::make(&mut work.order, &worker, &super::computer_name())?;
    let open = work.order.thread.as_ref().and_then(|id| app.thread(id));
    let running = open.is_some_and(|chat| chat.is_running());
    let (thread, mode) = prepare(&mut work, &worker, running)?;
    let bench = Bench {
        wake: std::sync::Arc::default(),
        client: Client::new(Nowhere, None),
        worker,
        name: super::computer_name(),
        cloud: false,
        lease: String::new(),
        newer: Arc::new(AtomicBool::new(false)),
        app: Some(app.clone()),
        runtime: app.runtime(),
        make: means.make,
        held: means.held,
        judge: means.judge,
        local: Some(mode),
    };
    // It says what it asks as it goes; the first time, the conversation is told that it waits.
    let (watching, asker, title) = (app.clone(), work.asker.clone(), work.title.clone());
    let at = thread.clone();
    let watcher = tokio::spawn(async move {
        let (mut needs_project, mut asked, mut notes) = (None, false, Vec::new());
        while let Some(event) = heard.recv().await {
            if event.kind == "coding" {
                needs_project = event.body["why"].as_str().map(str::to_owned);
            }
            // What was refused or answered for them, which "finished" alone would hide.
            if event.kind == "note" && event.mark != "note:open" {
                notes.extend(event.body["text"].as_str().map(str::to_owned));
            }
            if event.kind == "ask" {
                let whole = event.body["detail"].as_str().unwrap_or_default();
                asks().insert(at.clone(), whole.to_owned());
            }
            if event.kind == "ask" && !asked {
                asked = true;
                let what = event.body["title"].as_str().unwrap_or_default();
                let more = format!(
                    "It waits for their yes or no in its thread and under Needs you: {what}"
                );
                let (app, asker) = (watching.clone(), asker.clone());
                let text = words(&title, "needs them", &more);
                tokio::spawn(async move { tell(&app, &asker, &text).await });
            }
        }
        (needs_project, notes)
    });
    // Held until it is over: a dropped sender would read as the job being lost.
    let (stop, mut told) = unbounded_channel::<Word>();
    let end = bench.run(&work.order, said, &mut told, &mut 0).await;
    drop(stop);
    let (needs_project, notes) = watcher.await.unwrap_or_default();
    asks().remove(&thread);
    keep(&thread, &work.order.text);
    let last = store::load(&thread).and_then(|saved| {
        let reply = saved
            .history
            .iter()
            .rev()
            .find(|m| m.role == Role::Assistant && !m.text.trim().is_empty())?;
        Some(reply.text.trim().to_owned())
    });
    let (stands, how, more) = match (end, needs_project) {
        (_, Some(why)) => (Stands::Failed, "needs a project", why),
        (End::Done, None) => (Stands::Done, "is finished", last.unwrap_or_default()),
        (End::Failed(why), None) => (Stands::Failed, "did not work", why),
        (End::Stopped | End::Lost, None) => (Stands::Stopped, "was stopped", String::new()),
    };
    let more = match notes.is_empty() {
        true => more,
        // First, so that a long reply does not cut them off.
        false => format!("{}\n{more}", notes.join("\n")),
    };
    let text = words(&work.title, how, &more);
    mark(&thread, |h| {
        h.stands = stands;
        // What the person stopped needs nothing from them, and they know.
        h.fresh = stands != Stands::Stopped;
        h.said = (!more.is_empty()).then(|| more.chars().take(MOST_SAID).collect());
        h.report = (stands != Stands::Stopped).then_some(text);
    });
    report(app, &thread).await;
    Ok(())
}
