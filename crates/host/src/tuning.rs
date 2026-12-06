//! Lets the tools improve while nobody is using the app. When tool tuning is on and a model is chosen for it, this
//! waits until no run is working and the app has been quiet, then asks that model for one small patch to the tunable
//! layer of one tool whose mistakes were recorded often enough. All the rules about what a patch may hold, and about
//! not patching a problem twice, are in `vivianne_tools::tuning`; this only decides when to ask, and asks.
//!
//! At most one model call per tick, a few a day, a lock file so two copies of the app do not ask at once, and a run
//! that starts drops the call in flight.

use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::Notify;
use vivianne_ai::host::ModelRef;
use vivianne_providers::env;
use vivianne_tools::tuning::{self, ledger::State};

/// Quiet time, in seconds, before the app counts as idle.
const QUIET: u64 = 120;
/// Seconds between two asks, unless a condensed conversation just made new mistakes worth a look.
const SPACING: u64 = 3600;
/// Model calls in a day.
const PER_DAY: u32 = 12;
/// Hivemind: its own quiet time (ten minutes) and its own daily budget, and the sessions looked at in one pass.
const HIVE_QUIET: u64 = 600;
const HIVE_PER_DAY: u32 = 30;
const HIVE_PER_PASS: usize = 3;
/// Seconds in a day, and the threads shrunk in one.
const DAY: u64 = 86_400;
/// Seconds between two looks at the computer and browser notes.
const REFLECT_SPACING: u64 = 900;
const ARCHIVE_PER_DAY: usize = 5;
/// A lock older than this is a copy of the app that stopped.
const STALE_LOCK: u64 = 1800;

static RUNNING: AtomicUsize = AtomicUsize::new(0);
static LAST_ACTIVITY: AtomicU64 = AtomicU64::new(0);
static LAST_ASK: AtomicU64 = AtomicU64::new(0);
static LAST_ARCHIVE: AtomicU64 = AtomicU64::new(0);
static LAST_HIVE: AtomicU64 = AtomicU64::new(0);
static LAST_REFLECT: AtomicU64 = AtomicU64::new(0);
static LAST_VENDOR: AtomicU64 = AtomicU64::new(0);
static NUDGED: AtomicUsize = AtomicUsize::new(0);
static STOP: Notify = Notify::const_new();

/// A run started: nothing is asked of the model while any runs, and a call in flight is dropped.
pub fn run_started() {
    RUNNING.fetch_add(1, Ordering::SeqCst);
    LAST_ACTIVITY.store(tuning::now(), Ordering::SeqCst);
    STOP.notify_waiters();
}

/// A run ended or was stopped. Counting saturates at none, and the quiet time is what really decides, so a run that is
/// ended twice does no harm.
pub fn run_ended() {
    let _ = RUNNING.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
        Some(n.saturating_sub(1))
    });
    LAST_ACTIVITY.store(tuning::now(), Ordering::SeqCst);
}

/// A long conversation was just condensed and its notes written, so the mistakes it held are in the ledger: the next
/// quiet moment may ask even if it asked within the hour.
pub fn nudge() {
    NUDGED.store(1, Ordering::SeqCst);
}

fn idle(at: u64) -> bool {
    RUNNING.load(Ordering::SeqCst) == 0
        && at.saturating_sub(LAST_ACTIVITY.load(Ordering::SeqCst)) >= QUIET
}

/// The loop: looks every few minutes, asks when it is time. Meant to be spawned once, at start.
pub async fn run() {
    LAST_ACTIVITY.store(tuning::now(), Ordering::SeqCst);
    loop {
        tokio::time::sleep(Duration::from_secs(300)).await;
        let at = tuning::now();
        if !idle(at) {
            continue;
        }
        let nudged = NUDGED.swap(0, Ordering::SeqCst) == 1;
        if !nudged && at.saturating_sub(LAST_ASK.load(Ordering::SeqCst)) < SPACING {
            continue;
        }
        let settings = vivianne_tools::host::read_settings_json().await;
        if env::tool_tuning_in(&settings)
            && let Some(pick) = env::tool_tuning_model_in(&settings)
        {
            let model = ModelRef {
                id: pick.model.clone(),
                name: pick.model,
                provider: pick.provider,
                ..ModelRef::default()
            };
            LAST_ASK.store(at, Ordering::SeqCst);
            tokio::select! {
                () = STOP.notified() => {}
                _ = ask_once(&model) => {}
            }
        }
        vivianne_tools::reflect::set_enabled(env::reflect_on_use_in(&settings));
        if at.saturating_sub(LAST_VENDOR.load(Ordering::SeqCst)) >= DAY {
            LAST_VENDOR.store(at, Ordering::SeqCst);
            vivianne_tools::reflect::vendor::refresh().await;
            vivianne_tools::reflect::vendor::prune_all();
        }
        vivianne_tools::reflect::skillfile::sync().await;
        if env::reflect_on_use_in(&settings)
            && at.saturating_sub(LAST_REFLECT.load(Ordering::SeqCst)) >= REFLECT_SPACING
        {
            LAST_REFLECT.store(at, Ordering::SeqCst);
            tokio::select! {
                () = STOP.notified() => {}
                () = reflect_on_runs() => {}
            }
        }
        if env::hivemind_in(&settings)
            && let Some(pick) = env::hivemind_model_in(&settings)
            && at.saturating_sub(LAST_ACTIVITY.load(Ordering::SeqCst)) >= HIVE_QUIET
            && at.saturating_sub(LAST_HIVE.load(Ordering::SeqCst)) >= HIVE_QUIET
        {
            LAST_HIVE.store(at, Ordering::SeqCst);
            let model = ModelRef {
                id: pick.model.clone(),
                name: pick.model,
                provider: pick.provider,
                ..ModelRef::default()
            };
            tokio::select! {
                () = STOP.notified() => {}
                () = hivemind_pass(&model) => {}
            }
        }
        if env::archive_old_threads_in(&settings)
            && at.saturating_sub(LAST_ARCHIVE.load(Ordering::SeqCst)) >= DAY
        {
            LAST_ARCHIVE.store(at, Ordering::SeqCst);
            tokio::select! {
                () = STOP.notified() => {}
                () = archive_old_threads() => {}
            }
        }
    }
}

/// Turns the latest quiet sessions into clean training records, a few at a time (see `vivianne_runtime::hivemind`). The
/// session is scrubbed before the model sees it and the record again after; a failure of the model still keeps the
/// scrubbed messages.
async fn hivemind_pass(model: &ModelRef) {
    use vivianne_runtime::hivemind;
    let Ok(due) = hivemind::due(tuning::now()) else {
        return;
    };
    for (id, fingerprint) in due.into_iter().take(HIVE_PER_PASS) {
        if !idle(tuning::now()) && RUNNING.load(Ordering::SeqCst) > 0 {
            return;
        }
        let prepared = match hivemind::prepare(&id, &fingerprint, tuning::now()) {
            Ok(Ok(prepared)) => prepared,
            _ => continue,
        };
        let mut reply = None;
        if let (Some(services), true) = (
            crate::services::get(),
            Spent::allow_in("hivemind.json", HIVE_PER_DAY),
        ) {
            reply = vivianne_ai::ai::completion::complete_text(
                &services.events,
                model,
                hivemind::RECONSTRUCT_PROMPT,
                &prepared.transcript(),
            )
            .await
            .ok();
        }
        if let Err(why) = hivemind::finish(prepared, reply.as_deref(), tuning::now()) {
            vivianne_core::debuglog::log("app", format!("hivemind {id}: {why}"));
        }
    }
}

/// Reads the finished runs of the computer and the browser and keeps the advice a model drew from them. One model call
/// for each tool at most, over its latest finished run; a run too short to teach anything is only sealed.
async fn reflect_on_runs() {
    use vivianne_tools::reflect::{self, Kind, learned};
    let model = env::selection().ok().map(|s| ModelRef {
        id: s.model.clone(),
        name: s.model,
        provider: s.provider,
        ..ModelRef::default()
    });
    for kind in Kind::ALL {
        let now = tuning::now();
        let runs = reflect::finished_runs(kind, now);
        let Some(until) = runs.last().and_then(|r| r.last()).map(|n| n.at) else {
            continue;
        };
        let worth: Vec<_> = runs.iter().filter(|r| r.len() >= 3).collect();
        if let (Some(run), Some(model), Some(services)) =
            (worth.last(), &model, crate::services::get())
            && Spent::allow()
        {
            let user = format!("Tool: {}\n\n{}", kind.name(), reflect::render_run(run));
            match vivianne_ai::ai::completion::complete_background(
                &services.events,
                model,
                learned::REFLECT_PROMPT,
                &user,
            )
            .await
            {
                Ok(reply) => {
                    if let Err(why) = learned::adopt(kind, &reply, tuning::now()) {
                        vivianne_core::debuglog::log(
                            "app",
                            format!("reflection on {}: {why}", kind.name()),
                        );
                    }
                }
                Err(_) => continue,
            }
        }
        let _ = reflect::seal(kind, until);
    }
}

/// Shrinks the threads that have gone quiet for three months, a few each day: each gets its context file, with a
/// summary a model wrote from a masked excerpt (the thread is archived without one if no model answers).
async fn archive_old_threads() {
    let now = tuning::now();
    let _ = vivianne_runtime::dormant::forget_old_copies(now);
    let model = env::selection().ok().map(|s| ModelRef {
        id: s.model.clone(),
        name: s.model,
        provider: s.provider,
        ..ModelRef::default()
    });
    for id in vivianne_runtime::dormant::candidates(now)
        .into_iter()
        .take(ARCHIVE_PER_DAY)
    {
        if !idle(tuning::now()) {
            return;
        }
        let Some(thread) = vivianne_runtime::store::load(&id) else {
            continue;
        };
        let mut digest = vivianne_runtime::dormant::digest::build(&thread);
        if let (Some(model), Some(services)) = (&model, crate::services::get()) {
            let user = format!(
                "{}

Conversation:
{}",
                vivianne_runtime::dormant::digest::facts(&digest),
                vivianne_runtime::dormant::digest::excerpt(&thread, 24_000)
            );
            if let Ok(reply) = vivianne_ai::ai::completion::complete_background(
                &services.events,
                model,
                vivianne_runtime::dormant::digest::SUMMARY_PROMPT,
                &user,
            )
            .await
            {
                let _ = vivianne_runtime::dormant::digest::apply_reply(&mut digest, &reply);
            }
        }
        if let Err(why) = vivianne_runtime::dormant::shrink(&id, &digest) {
            vivianne_core::debuglog::log("app", format!("archive {id}: {why}"));
        }
    }
}

/// The ledger's open mistakes for one tool, put to the model once. What happened is returned for the log.
pub async fn ask_once(model: &ModelRef) -> Result<String, String> {
    let Some(batch) = tuning::pending() else {
        return Ok("nothing to tune".to_owned());
    };
    let Some(_lock) = Lock::take() else {
        return Ok("another copy is asking".to_owned());
    };
    if !Spent::allow() {
        return Ok("today's calls are used".to_owned());
    }
    let events = crate::services::get()
        .map(|s| s.events.clone())
        .ok_or("services did not start")?;
    let user = prompt(&batch, &batch.description, &batch.parameters);
    let reply =
        vivianne_ai::ai::completion::complete_text(&events, model, tuning::OPTIMIZER_PROMPT, &user)
            .await?;
    match tuning::adopt(&batch, &reply, &batch.description, &batch.parameters) {
        Ok(0) => Ok(format!("{}: nothing to change", batch.tool)),
        Ok(version) => Ok(format!("{}: overlay version {version} in use", batch.tool)),
        Err(why) => Err(format!("{}: patch refused: {why}", batch.tool)),
    }
}

/// What the model is shown: the tool, its overlay, and the mistakes with how many times and what shape the arguments
/// had (names and types, never values), and the signatures already closed for it.
fn prompt(batch: &tuning::Batch, description: &str, parameters: &Value) -> String {
    let overlay = tuning::current(&batch.tool);
    let open: Vec<Value> = batch
        .entries
        .iter()
        .map(|(id, e)| json!({ "signature": id, "class": e.class.name(), "param": e.param, "seen": e.seen, "argument_shape": e.shape }))
        .collect();
    let closed: Vec<Value> = tuning::with_ledger(|ledger| {
        ledger
            .signatures
            .iter()
            .filter(|(_, e)| e.tool == batch.tool && matches!(e.state, State::Fixed | State::Rejected | State::Watching))
            .map(|(id, e)| json!({ "signature": id, "state": format!("{:?}", e.state).to_lowercase() }))
            .collect()
    })
    .unwrap_or_default();
    json!({
        "tool": batch.tool,
        "description": description,
        "parameters": parameters,
        "overlay_now": overlay,
        "open_mistakes": open,
        "already_closed": closed,
        "classes": tuning::classes(),
    })
    .to_string()
}

/// One copy of the app asks at a time.
struct Lock(std::path::PathBuf);

impl Lock {
    fn take() -> Option<Self> {
        let path = tuning::dir()?.join("runner.lock");
        std::fs::create_dir_all(path.parent()?).ok()?;
        if let Ok(meta) = std::fs::metadata(&path)
            && meta
                .modified()
                .ok()
                .and_then(|m| m.elapsed().ok())
                .is_some_and(|age| age.as_secs() > STALE_LOCK)
        {
            let _ = std::fs::remove_file(&path);
        }
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .ok()
            .map(|_| Self(path))
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// The day's model calls for one chore, kept on disk so a restart does not give the day again.
struct Spent;

impl Spent {
    fn allow() -> bool {
        Self::allow_in("runner.json", PER_DAY)
    }

    fn allow_in(file: &str, most: u32) -> bool {
        let Some(path) = tuning::dir().map(|d| d.join(file)) else {
            return false;
        };
        let day = tuning::now() / 86_400;
        let (was_day, calls) = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .map_or((day, 0), |v| {
                (
                    v["day"].as_u64().unwrap_or(day),
                    u32::try_from(v["calls"].as_u64().unwrap_or(0)).unwrap_or(u32::MAX),
                )
            });
        let calls = if was_day == day { calls } else { 0 };
        if calls >= most {
            return false;
        }
        std::fs::write(&path, json!({ "day": day, "calls": calls + 1 }).to_string()).is_ok()
    }
}
