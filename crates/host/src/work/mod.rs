//! Jobs from the person's phone, done on this computer (`docs/plans/phone-jobs.md`). The computer calls out for them;
//! nothing here listens. Off until the person turns it on, and nothing is done for a phone without the pairing code.

mod folder;
mod job;
mod parcel;
mod secrets;
mod state;
mod telling;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::runtime::Runtime;
use vivianne_hub_client::{Client, Error, Transport};
use vivianne_projects::jobs::{Model, Next, Seat};
use vivianne_providers::acp;

pub use job::MakeAgent;
pub use secrets::{code, keep, new_code, shown};

use crate::chat::models::{self, ModelChoice};
use state::{State, Switch};

/// How often an idle computer says it is here, and how often for a while after a job, when the next is likeliest.
const IDLE: Duration = Duration::from_secs(15);
const LIVELY: Duration = Duration::from_secs(4);
const LIVELY_FOR: Duration = Duration::from_mins(10);
/// How often the models are looked up again, and how long that may take.
const MODELS_EVERY: Duration = Duration::from_mins(5);

/// `~/.viv/superbot`.
fn home() -> Result<PathBuf, String> {
    let dir = vivianne_ai::paths::viv_home()?.join("superbot");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir)
}

#[must_use]
pub fn is_on() -> bool {
    Switch::load().on
}

/// # Errors
/// The switch cannot be written.
pub fn turn(on: bool) -> Result<(), String> {
    let mut switch = Switch::load();
    switch.on = on;
    switch.save()
}

/// This computer's id to the service, made the first time.
fn id() -> Result<String, String> {
    let mut switch = Switch::load();
    if switch.id.is_empty() {
        switch.id = uuid::Uuid::new_v4().to_string();
        switch.save()?;
    }
    Ok(switch.id)
}

fn computer_name() -> String {
    ["COMPUTERNAME", "HOSTNAME"]
        .iter()
        .find_map(|k| std::env::var(k).ok())
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
        .map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "My computer".to_owned())
}

/// What the phone's picker shows: one entry for each provider with a key, then the coding agents.
fn seats_of(choices: &[ModelChoice], ready: &[String]) -> Vec<Seat> {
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
                })
                .collect(),
        };
        match seats.iter_mut().find(|s| s.id == choice.provider) {
            Some(seat) => seat.models.push(model),
            None => seats.push(Seat {
                id: choice.provider.clone(),
                name,
                kind: kind.to_owned(),
                models: vec![model],
            }),
        }
    }
    seats
}

async fn seats() -> Vec<Seat> {
    let (choices, agents) = tokio::join!(models::discover(), acp::harnesses());
    let ready: Vec<String> = agents
        .into_iter()
        .filter(|a| a.available && !a.needs_setup())
        .map(|a| a.id)
        .collect();
    seats_of(&choices, &ready)
}

/// How a worker runs.
pub struct Setup {
    pub runtime: Arc<Runtime>,
    /// A cloud machine: it takes only what no computer of the person's that is on could do, and is sent its keys.
    pub cloud: bool,
    pub make: MakeAgent,
    /// The models, when they are not to be looked up.
    pub seats: Option<Vec<Seat>>,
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
            make: Arc::new(job::chosen_agent),
            seats: None,
            go_on: Box::new(|| true),
            say: Box::new(|text| vivianne_core::debuglog::log("work", text)),
        }
    }
}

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
    let (worker, name, lease) = (
        id()?,
        computer_name(),
        uuid::Uuid::new_v4().simple().to_string(),
    );
    let lock = setup
        .cloud
        .then(parcel::Lock::of_this_machine)
        .transpose()?;
    if let Some(lock) = &lock {
        (setup.say)(&format!(
            "To let this machine work for you, run this on your own computer:\n  viv work share-keys {}",
            lock.shown()
        ));
    }
    let (mut sent, mut looked): (Option<Vec<Seat>>, Option<Instant>) = (None, None);
    let mut fresh: Option<Vec<Seat>> = setup.seats.clone();
    let mut busy_at: Option<Instant> = None;
    // Looked up beside the loop: a provider that is slow to answer must not make this computer look off.
    let (found, mut finding) = tokio::sync::mpsc::unbounded_channel();
    let mut away = false;
    while (setup.go_on)() {
        if setup.seats.is_none() && looked.is_none_or(|at| at.elapsed() >= MODELS_EVERY) {
            let found = found.clone();
            tokio::spawn(async move { found.send(seats().await) });
            looked = Some(Instant::now());
        }
        while let Ok(list) = finding.try_recv() {
            fresh = Some(list);
        }
        let code = code().await;
        let next = Next {
            name: name.clone(),
            cloud: setup.cloud,
            lease: lease.clone(),
            only_here: code.is_none(),
            seats: fresh.clone().filter(|list| sent.as_ref() != Some(list)),
            key: lock.as_ref().map(parcel::Lock::public_text),
            ..Next::default()
        };
        match client.work_next(&worker, &next).await {
            Ok(reply) => {
                if away {
                    (setup.say)("Back in touch with the service.");
                }
                away = false;
                sent = fresh
                    .clone()
                    .filter(|list| !reply.want_seats || list.is_empty());
                if let Some(lock) = &lock
                    && reply.parcel_at > State::load().parcel_at
                {
                    (setup.say)(
                        &match take_keys(&client, &worker, lock, reply.parcel_at).await {
                            Ok(n) => format!("Took {n} provider keys and the pairing code."),
                            Err(why) => why,
                        },
                    );
                    looked = None;
                    continue;
                }
                if let (Some(new), Some(code)) = (reply.job, code) {
                    let bench = Arc::new(job::Bench {
                        client: client.clone(),
                        worker: worker.clone(),
                        name: name.clone(),
                        cloud: setup.cloud,
                        lease: lease.clone(),
                        code,
                        runtime: setup.runtime.clone(),
                        make: setup.make.clone(),
                    });
                    bench.work(&new).await;
                    busy_at = Some(Instant::now());
                    // An agent that ran for the first time has said which models it has.
                    looked = None;
                    continue;
                }
            }
            Err(Error::SignedOut) => return Err(Error::SignedOut.to_string()),
            Err(Error::NotFound) => {
                return Err("The service does not take jobs from the phone yet.".to_owned());
            }
            Err(why) => {
                if !away {
                    (setup.say)(&why.to_string());
                }
                away = true;
            }
        }
        let lively = busy_at.is_some_and(|at| at.elapsed() < LIVELY_FOR);
        tokio::select! {
            () = tokio::time::sleep(if lively && !away { LIVELY } else { IDLE }) => {}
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

/// Seals this computer's provider keys and pairing code for the cloud machine that printed `typed`. What was shared.
///
/// # Errors
/// This computer has no pairing code, no such machine is there, or the service refused.
pub async fn share_keys<T: Transport>(
    client: &Client<T>,
    typed: &str,
) -> Result<(String, Vec<String>), String> {
    let typed = parcel::Typed::read(typed)?;
    let code = code()
        .await
        .ok_or("Pair your phone first: `viv work pair`.")?;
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
    let sealed = typed.seal(&machine.key, &parcel::Contents { code, keys })?;
    client
        .put_parcel(&machine.id, &machine.key, &sealed)
        .await
        .map_err(|e| e.to_string())?;
    Ok((machine.name, names))
}

/// Does jobs while the switch is on, for as long as the app runs.
pub fn start(app: &crate::app::App) {
    let runtime = app.runtime();
    runtime.clone().spawn(async move {
        loop {
            if is_on() {
                let done = match crate::sync::client().await {
                    Ok(client) => {
                        let mut setup = Setup::new(runtime.clone(), false);
                        setup.go_on = Box::new(is_on);
                        run(client, setup).await
                    }
                    Err(why) => Err(why),
                };
                if let Err(why) = done {
                    vivianne_core::debuglog::log("work", why);
                    tokio::time::sleep(Duration::from_mins(1)).await;
                }
            }
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    });
}
