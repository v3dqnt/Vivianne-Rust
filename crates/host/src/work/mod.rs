//! Jobs from the person's phone, done on this computer (`docs/plans/phone-jobs.md`). The computer calls out for them;
//! nothing here listens. Being signed in turns it on, the person can turn it off, and nothing is done that a phone
//! signed in to the same account did not sign.

mod carry;
mod find;
mod folder;
mod going;
mod job;
mod judgement;
mod keys;
pub(crate) mod local;
mod new_project;
mod offer;
mod parcel;
mod pulse;
mod rented;
mod secrets;
mod state;
pub mod status;
mod telling;
#[cfg(test)]
pub(crate) mod tests;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tokio::runtime::Runtime;
use vivianne_hub_client::{Client, Error, Transport};
use vivianne_projects::jobs::{Device, Folder, Model, Next, Seat};
use vivianne_providers::{Provider, acp};

pub use job::MakeAgent;
pub use rented::settle;

use crate::chat::models::{self, ModelChoice};
use state::{State, Switch};

/// How often an idle computer says it is here, and how often for a while after a job, when the next is likeliest.
const IDLE: Duration = Duration::from_secs(15);
const LIVELY: Duration = Duration::from_secs(4);
const LIVELY_FOR: Duration = Duration::from_mins(10);
/// How often the models are looked up again, and how long that may take.
const MODELS_EVERY: Duration = Duration::from_mins(5);
/// How often the account's key and this computer's are compared.
const KEYS_EVERY: Duration = Duration::from_secs(30);

/// `~/.viv/superbot`.
fn home() -> Result<PathBuf, String> {
    let dir = vivianne_ai::paths::viv_home()?.join("superbot");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir)
}

/// Whether a conversation's folder is one a job from the phone was given.
pub(crate) fn is_job_folder(folder: &str) -> bool {
    home().is_ok_and(|home| std::path::Path::new(folder).starts_with(home.join("jobs")))
}

#[must_use]
pub fn is_on() -> bool {
    !Switch::load().off
}

/// # Errors
/// The switch cannot be written.
pub fn turn(on: bool) -> Result<(), String> {
    let mut switch = Switch::load();
    switch.off = !on;
    switch.save()
}

/// This computer's id to the service, made the first time.
pub(crate) fn id() -> Result<String, String> {
    // The page, sync and the worker ask at once on a first run; each would make up its own.
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _one = ONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut switch = Switch::load();
    if switch.id.is_empty() {
        switch.id = secrets::settle_id("", secrets::kept_id, secrets::keep_id)?;
        switch.save()?;
    }
    Ok(switch.id)
}

pub(crate) fn computer_name() -> String {
    ["COMPUTERNAME", "HOSTNAME"]
        .iter()
        .find_map(|k| std::env::var(k).ok())
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
        .map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "My computer".to_owned())
}

/// What the phone's picker shows: one entry for each provider with a key, then the coding agents.
fn seats_of(choices: &[ModelChoice], ready: &[String], confined: bool) -> Vec<Seat> {
    let mut seats: Vec<Seat> = Vec::new();
    for choice in choices {
        if choice.is_agent() && !ready.contains(&choice.id) {
            continue;
        }
        let (kind, name) = if choice.is_agent() {
            ("agent", "Coding agents".to_owned())
        } else {
            (
                "api",
                crate::settings::providers::provider_name(&choice.provider),
            )
        };
        let model = Model {
            id: choice.id.clone(),
            name: choice.name.clone(),
            children: choice
                .agent_models
                .iter()
                .map(|m| Model {
                    id: m.id.clone(),
                    name: m.name.clone(),
                    children: Vec::new(),
                    thinking: Vec::new(),
                    modes: None,
                })
                .collect(),
            thinking: offer::levels(!choice.is_agent()),
            modes: choice.is_agent().then(|| offer::agent_modes(&choice.id)),
        };
        match seats.iter_mut().find(|s| s.id == choice.provider) {
            Some(seat) => seat.models.push(model),
            None => seats.push(Seat {
                modes: Some(offer::seat_modes(choice.is_agent(), confined)),
                id: choice.provider.clone(),
                name,
                kind: kind.to_owned(),
                models: vec![model],
            }),
        }
    }
    seats
}

pub(crate) async fn seats() -> Vec<Seat> {
    let (choices, agents) = tokio::join!(models::discover(), acp::harnesses());
    let ready: Vec<String> = agents
        .into_iter()
        .filter(|a| a.available && !a.needs_setup())
        .map(|a| a.id)
        .collect();
    let confined = tokio::task::spawn_blocking(vivianne_tools::confinement::enforceable)
        .await
        .unwrap_or(false);
    seats_of(&choices, &ready, confined)
}

/// How a worker runs.
pub struct Setup {
    pub runtime: Arc<Runtime>,
    /// A cloud machine: it takes only what no computer of the person's that is on could do, and is sent its keys.
    pub cloud: bool,
    /// A machine rented for one person ends after this long with nothing to do. It has its keys already.
    pub leave_after: Option<Duration>,
    pub make: MakeAgent,
    /// The window's app, so an open conversation shows what the phone added to it.
    pub app: Option<Arc<crate::app::App>>,
    /// The models, when they are not to be looked up.
    pub seats: Option<Vec<Seat>>,
    /// As [`job::Bench::held`].
    pub held: Option<bool>,
    /// As [`job::Bench::judge`].
    pub judge: Option<Arc<dyn Provider>>,
    /// Asked before each call; `false` ends it.
    pub go_on: Box<dyn Fn() -> bool + Send + Sync>,
    /// What the person should see on its console.
    pub say: Box<dyn Fn(&str) + Send + Sync>,
}

impl std::fmt::Debug for Setup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Setup")
            .field("cloud", &self.cloud)
            .finish_non_exhaustive()
    }
}

impl Setup {
    #[must_use]
    pub fn new(runtime: Arc<Runtime>, cloud: bool) -> Self {
        Self {
            runtime,
            cloud,
            leave_after: None,
            make: Arc::new(job::chosen_agent),
            app: None,
            seats: None,
            held: None,
            judge: None,
            go_on: Box::new(|| true),
            say: Box::new(|text| vivianne_core::debuglog::log("work", text)),
        }
    }
}

/// The most jobs held for phones waiting for their yes.
const MOST_PARKED: usize = 5;

/// Does jobs until it is told not to go on.
///
/// # Errors
/// Another Vivianne on this computer is doing them, or nobody is signed in any more.
pub async fn run<T: Transport + Clone + 'static>(
    client: Client<T>,
    setup: Setup,
) -> Result<(), String> {
    let _one = vivianne_runtime::store::lease("superbot-worker")
        .map_err(|_| "Another Vivianne on this computer does the jobs already.".to_owned())?;
    // One job is done at a time; those waiting for a phone to be allowed are held beside them.
    let turn = Arc::new(tokio::sync::Mutex::new(()));
    let mut parked = tokio::task::JoinSet::new();
    let (worker, name, mut lease) = (
        id()?,
        computer_name(),
        uuid::Uuid::new_v4().simple().to_string(),
    );
    let lock = (setup.cloud && setup.leave_after.is_none())
        .then(parcel::Lock::of_this_machine)
        .transpose()?;
    if let Some(lock) = &lock {
        (setup.say)(&format!(
            "To let this machine work for you, run this on your own computer:\n  viv work share-keys {}",
            lock.shown()
        ));
    }
    let (mut sent, mut looked): (Option<Vec<Seat>>, Option<Instant>) = (None, None);
    let newer = Arc::new(AtomicBool::new(false));
    let mut told: Option<Vec<Folder>> = None;
    let mut fresh: Option<Vec<Seat>> = setup.seats.clone();
    let mut busy_at: Option<Instant> = None;
    let began = Instant::now();
    // Looked up beside the loop: a provider that is slow to answer must not make this computer look off.
    let (found, mut finding) = tokio::sync::mpsc::unbounded_channel();
    let mut away = false;
    let mut touched = false;
    let mut comparing: Option<(Instant, tokio::task::JoinHandle<()>)> = None;
    while (setup.go_on)()
        && setup
            .leave_after
            .is_none_or(|most| busy_at.unwrap_or(began).elapsed() < most)
    {
        if setup.seats.is_none() && looked.is_none_or(|at| at.elapsed() >= MODELS_EVERY) {
            let found = found.clone();
            tokio::spawn(async move { found.send(seats().await) });
            looked = Some(Instant::now());
        }
        // One at a time. A rented machine was given its key and has none to share.
        if setup.seats.is_none()
            && setup.leave_after.is_none()
            && comparing
                .as_ref()
                .is_none_or(|(at, task)| at.elapsed() >= KEYS_EVERY && task.is_finished())
        {
            let (found, client) = (found.clone(), client.clone());
            let task = tokio::spawn(async move {
                // A service that keeps no keys, or is away, changes nothing here.
                match keys::take(&client).await {
                    Ok(true) => {
                        vivianne_ai::host::discover_models(true).await;
                        let _ = found.send(seats().await);
                    }
                    Ok(false) => {}
                    Err(why) => vivianne_core::debuglog::log("work", why),
                }
            });
            comparing = Some((Instant::now(), task));
        }
        while let Ok(list) = finding.try_recv() {
            fresh = Some(list);
        }
        let supports = offer::supports(newer.load(Ordering::Relaxed));
        // A rented machine has none of the person's projects.
        let projects: Option<Vec<Folder>> = (!supports.is_empty()).then(|| {
            if setup.cloud {
                Vec::new()
            } else {
                offer::projects(&worker)
                    .into_iter()
                    .map(|(f, _)| f)
                    .collect()
            }
        });
        let next = Next {
            projects: projects.clone().filter(|list| told.as_ref() != Some(list)),
            supports,
            name: name.clone(),
            cloud: setup.cloud,
            lease: lease.clone(),
            seats: fresh.clone().filter(|list| sent.as_ref() != Some(list)),
            key: lock.as_ref().map(parcel::Lock::public_text),
            ..Next::default()
        };
        // Held by the service until there is a job, so one starts at once. Dropped to say something newer, or to stop.
        let asked = Instant::now();
        let mut held = false;
        // The first call, and the first after being out of touch, asks for no wait: it says at once how things are.
        let answered = tokio::select! {
            answered = async {
                if touched {
                    client.work_next_waiting(&worker, &next).await
                } else {
                    client.work_next(&worker, &next).await
                }
            } => answered,
            Some(list) = finding.recv() => {
                fresh = Some(list);
                continue;
            }
            () = async {
                while (setup.go_on)() {
                    tokio::time::sleep(pulse::AT_LEAST).await;
                }
            } => break,
        };
        match answered {
            Ok(reply) => {
                // A computer with no model to offer is never held, so it keeps its own pace.
                held = !touched || (reply.waited && !reply.want_seats);
                touched = true;
                status::answered(true);
                if away {
                    (setup.say)("Back in touch with the service.");
                }
                away = false;
                newer.store(!reply.takes.is_empty(), Ordering::Relaxed);
                if reply.want_seats {
                    told = None;
                } else if projects.is_some() {
                    told = projects;
                }
                sent = fresh
                    .clone()
                    .filter(|list| !reply.want_seats || list.is_empty());
                if let Some(lock) = &lock
                    && reply.parcel_at > State::load().parcel_at
                {
                    (setup.say)(
                        &match take_keys(&client, &worker, lock, reply.parcel_at).await {
                            Ok(n) => format!("Took {n} provider keys."),
                            Err(why) => why,
                        },
                    );
                    looked = None;
                    continue;
                }
                if let Some(new) = reply.job {
                    let bench = Arc::new(job::Bench {
                        client: client.clone(),
                        worker: worker.clone(),
                        name: name.clone(),
                        cloud: setup.cloud,
                        lease: lease.clone(),
                        newer: newer.clone(),
                        app: setup.app.clone(),
                        runtime: setup.runtime.clone(),
                        make: setup.make.clone(),
                        held: setup.held,
                        judge: setup.judge.clone(),
                        local: None,
                    });
                    while parked.try_join_next().is_some() {}
                    if parked.len() < MOST_PARKED && bench.waits(&new, &reply.devices) {
                        parked.spawn(bench.park(new, reply.devices.clone(), turn.clone()));
                        // The held job keeps its lease; with the same one it would be handed out again.
                        lease = uuid::Uuid::new_v4().simple().to_string();
                        continue;
                    }
                    let one = turn.lock().await;
                    let _doing = status::Doing::of(&new.order);
                    bench.work(&new, &reply.devices).await;
                    drop(one);
                    busy_at = Some(Instant::now());
                    // An agent that ran for the first time has said which models it has.
                    looked = None;
                    continue;
                }
            }
            // Put back to a service that refuses what it does not know: said again without.
            Err(Error::Refused(_)) if newer.swap(false, Ordering::Relaxed) => {
                (sent, told) = (None, None);
                continue;
            }
            Err(Error::SignedOut) => return Err(Error::SignedOut.to_string()),
            Err(Error::NotFound) => {
                return Err("The service does not take jobs from the phone yet.".to_owned());
            }
            Err(why) => {
                touched = false;
                status::answered(false);
                if !away {
                    (setup.say)(&why.to_string());
                }
                away = true;
            }
        }
        let lively = busy_at.is_some_and(|at| at.elapsed() < LIVELY_FOR);
        tokio::select! {
            () = tokio::time::sleep(match (held, lively && !away) {
                (true, _) => pulse::AT_LEAST.saturating_sub(asked.elapsed()),
                (false, true) => LIVELY,
                (false, false) => IDLE,
            }) => {}
            Some(list) = finding.recv() => fresh = Some(list),
        }
    }
    Ok(())
}

async fn take_keys<T: Transport>(
    client: &Client<T>,
    worker: &str,
    lock: &parcel::Lock,
    at: u64,
) -> Result<usize, String> {
    let sealed = client.parcel(worker).await.map_err(|e| e.to_string())?;
    // Looked at once, whatever comes of it.
    let mut state = State::load();
    state.parcel_at = at;
    state.save()?;
    let contents = lock.open(&sealed)?;
    parcel::unpack(&contents).await?;
    Ok(contents.keys.len())
}

/// Seals this computer's provider keys for the cloud machine that printed `typed`. What was shared.
///
/// # Errors
/// No such machine is there, there are no keys, or the service refused.
pub async fn share_keys<T: Transport>(
    client: &Client<T>,
    typed: &str,
) -> Result<(String, Vec<String>), String> {
    let typed = parcel::Typed::read(typed)?;
    let machine = client
        .workers()
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|w| w.cloud && typed.is_for(&w.key))
        .ok_or(
            "No cloud machine with that key has signed in to your account. Check what it printed.",
        )?;
    let mut providers: Vec<String> = models::discover()
        .await
        .into_iter()
        .filter(|m| !m.is_agent())
        .map(|m| m.provider)
        .collect();
    providers.dedup();
    let keys = parcel::saved_keys(&providers).await;
    if keys.is_empty() {
        return Err("There are no provider keys saved on this computer to share.".to_owned());
    }
    let names = keys.keys().cloned().collect();
    let sealed = typed.seal(&machine.key, &parcel::Contents { keys })?;
    client
        .put_parcel(&machine.id, &machine.key, &sealed)
        .await
        .map_err(|e| e.to_string())?;
    Ok((machine.name, names))
}

/// The phones that sent work and wait for a yes here: id and name.
#[must_use]
pub fn waiting_phones() -> Vec<(String, String)> {
    let asking = State::load().asking;
    asking.into_iter().map(|(id, a)| (id, a.name)).collect()
}

/// The person's yes, given on this computer, to a phone that is waiting.
///
/// # Errors
/// No such phone is waiting, or it cannot be written.
pub fn allow_phone(id: &str) -> Result<(), String> {
    let mut state = State::load();
    if !state.allow(id) {
        return Err("No phone with that id is waiting.".to_owned());
    }
    state.save()
}

/// [`allow_phone`] for a phone that is on the account's list and may not have asked yet (every phone, on a computer
/// just set up again). One that is asking is allowed with the key it asked with.
///
/// # Errors
/// No such phone, or it cannot be written.
pub(crate) fn allow_listed(devices: &[Device], id: &str) -> Result<(), String> {
    let mut state = State::load();
    if !state.allow(id) {
        let phone = devices.iter().find(|d| d.id == id);
        state.allow_listed(phone.ok_or("That phone is not on your account any more.")?);
    }
    state.save()
}

/// The account's phones as this computer treats each: whether it may start work here, and what it waits to start.
pub(crate) fn phones_here(devices: &[Device]) -> Vec<(&Device, bool, Option<String>)> {
    let state = State::load();
    devices
        .iter()
        .map(|device| {
            let wants = state.asking.get(&device.id).map(|a| a.wants.clone());
            (device, state.allows(device), wants)
        })
        .collect()
}

/// This computer's yes to a phone, and its asking, go.
pub(crate) fn drop_phone(id: &str) -> Result<(), String> {
    let mut state = State::load();
    state.drop_phone(id);
    state.save()
}

/// The person's projects whose folders are there, under the ids the phone knows them by.
pub(crate) fn projects_of(
    worker: &str,
) -> Vec<(vivianne_projects::jobs::Folder, std::path::PathBuf)> {
    offer::projects(worker)
}

/// Somebody signed out here: what their account put on this computer goes.
pub(crate) async fn signed_out() {
    crate::account::forget();
    if let Err(why) = keys::leave().await {
        vivianne_core::debuglog::log("work", why);
    }
}

/// The phones that may give this computer work: every one signed in to the account that was not removed.
///
/// # Errors
/// The service refused or did not answer.
pub async fn phones<T: Transport>(client: &Client<T>) -> Result<Vec<Device>, String> {
    client.devices().await.map_err(|e| e.to_string())
}

/// Does jobs while the switch is on, for as long as the app runs.
pub fn start(app: &Arc<crate::app::App>) {
    local::recover(app);
    // An install from before the name was kept outside `~/.viv` keeps it now.
    let id = Switch::load().id;
    if !id.is_empty()
        && secrets::kept_id().is_ok_and(|kept| kept.as_deref() != Some(&id))
        && let Err(why) = secrets::keep_id(&id)
    {
        vivianne_core::debuglog::log("work", why);
    }
    let (runtime, app) = (app.runtime(), app.clone());
    runtime.clone().spawn(async move {
        let mut told = String::new();
        loop {
            if is_on() {
                let done = match crate::sync::client().await {
                    Ok(client) => {
                        let mut setup = Setup::new(runtime.clone(), false);
                        setup.go_on = Box::new(is_on);
                        setup.app = Some(app.clone());
                        run(client, setup).await
                    }
                    Err(why) => Err(why),
                };
                if let Err(why) = done {
                    // Nobody signed in is the usual one, and is said once.
                    if told != why {
                        vivianne_core::debuglog::log("work", &why);
                        told = why;
                    }
                    tokio::time::sleep(Duration::from_mins(1)).await;
                }
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    });
}
