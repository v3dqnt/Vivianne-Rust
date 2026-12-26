//! One job from the phone, from its order to its finished files.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::json;
use tokio::runtime::Runtime;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use vivianne_core::Mode;
use vivianne_hub_client::{Client, Error, Transport};
use vivianne_projects::jobs::{
    Answer, Device, Finish, NewEvent, NewJob, Next, Order, PART_BYTES, Status, parts_of,
};
use vivianne_providers::acp;
use vivianne_runtime::{Agent, AgentEvent};
use vivianne_tools::confinement::{Confinement, SandboxMode, enforceable};

use super::folder::{before, free_path, made, sha256};
use super::going::{BUSY_THERE, conversation, message, put_back, remember, resume};
use super::judgement::use_judgement;
use super::offer;
use super::secrets::check;
use super::state::State;
use super::telling::{Said, Telling};
use crate::app::App;
use crate::chat::attachments::AttachedFile;
use crate::chat::controller::{Chat, Here};
use crate::chat::session::Session;

/// How often a working computer says it is still at it. Answers and Stop come back the same way.
const SAY_EVERY: Duration = Duration::from_secs(3);
/// With no word through for this long, the service has given the job up.
const LOST_AFTER: Duration = Duration::from_secs(55);
const TRY_AGAIN: Duration = Duration::from_secs(2);

/// Makes our own agent for a job, in a folder and under a file mode. A test gives one with a model of its own.
pub type MakeAgent = Arc<dyn Fn(&Order, &Path, Confinement) -> Result<Agent, String> + Send + Sync>;

/// The person's own choice, and no other: no fallbacks and no routing.
pub(super) fn chosen_agent(
    order: &Order,
    folder: &Path,
    access: Confinement,
) -> Result<Agent, String> {
    let provider = vivianne_providers::env::provider_for(&order.seat)?;
    Ok(crate::chat::setup::build_agent(
        provider,
        &order.model,
        folder,
        Vec::new(),
        None,
        Some(access),
    ))
}

#[path = "park.rs"]
pub(super) mod park;

/// One turn of a job: what the model is given, and the open conversation that shows it.
struct Turn<'a> {
    fresh: bool,
    files: &'a [PathBuf],
    shown: Option<&'a Arc<Chat>>,
    /// Whether the order's model is the one to use, and not the conversation's own.
    own_model: bool,
}

/// What a job needs of the worker that does it.
pub(super) struct Bench<T> {
    pub client: Client<T>,
    pub worker: String,
    pub name: String,
    pub cloud: bool,
    pub lease: String,
    /// Set once the service has shown it knows the newer parts of a call.
    pub newer: Arc<AtomicBool>,
    pub app: Option<Arc<App>>,
    pub runtime: Arc<Runtime>,
    pub make: MakeAgent,
}

enum Word {
    /// With the devices it may have come from.
    Answer(Answer, Vec<Device>),
    Stop,
    Lost,
}

/// Ends the task it holds when it is dropped.
struct Task(tokio::task::JoinHandle<()>);

impl Drop for Task {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::UNIX_EPOCH
        .elapsed()
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

enum End {
    Done,
    Failed(String),
    Stopped,
    /// It is not this worker's any more: nothing is told, since nobody would listen.
    Lost,
}

impl<T: Transport + Clone + 'static> Bench<T> {
    /// Does one job. Whatever comes of it is told to the service.
    pub async fn work(self: &Arc<Self>, new: &NewJob, devices: &[Device]) {
        // Only to name the job when saying what is wrong with it.
        let Some(id) = serde_json::from_str::<serde_json::Value>(&new.order)
            .ok()
            .and_then(|o| o["id"].as_str().map(str::to_owned))
        else {
            return;
        };
        let (word, mut words) = unbounded_channel();
        let _kept = Task(tokio::spawn(self.clone().keep(id.clone(), word)));
        let (said, to_say) = unbounded_channel();
        let mut sender = Task(tokio::spawn(self.clone().send(id.clone(), to_say)));
        let mut parts = 0;
        let end = match self.start(new, devices, &id) {
            Err(why) => {
                // Nothing will be said, so there is nothing to wait for below.
                drop(said);
                End::Failed(why)
            }
            Ok(order) => self.run(&order, said, &mut words, &mut parts).await,
        };
        let (status, error) = match end {
            End::Lost => return,
            End::Done => (Status::Done, String::new()),
            End::Failed(why) => (Status::Failed, why),
            End::Stopped => (Status::Cancelled, String::new()),
        };
        // Everything said has to be there before the end is. It gives up when the job is no longer ours.
        let _ = tokio::time::timeout(LOST_AFTER, &mut sender.0).await;
        let end = Finish {
            lease: self.lease.clone(),
            status,
            error,
            parts,
        };
        let _ = self
            .insist(|| self.client.job_finish(&id, &end))
            .await
            .inspect_err(|why| vivianne_core::debuglog::log("work", format!("{id}: {why}")));
    }

    fn start(&self, new: &NewJob, devices: &[Device], id: &str) -> Result<Order, String> {
        let (order, from) = check(devices, &self.worker, new)?;
        if order.id != id {
            return Err("The job could not be read.".to_owned());
        }
        let mut state = State::load();
        if !state.admit(from, self.cloud, &park::wants(&order)) {
            // Kept, so this computer can show who is waiting.
            state.save()?;
            return Err(park::refusal(&self.name) + ", then send it again.");
        }
        state.take(&order.id, order.at, now_ms())?;
        if state.known.insert(from.id.clone()) {
            let words = format!(
                "{} gave this computer work for the first time. `viv work status` lists your phones.",
                from.name
            );
            vivianne_core::debuglog::log("work", words);
        }
        // Written before anything happens: a job half done must not be begun again.
        state.save()?;
        Ok(order)
    }

    /// Tries again while the service does not answer. `Err` is its refusal, or that it stayed away too long.
    async fn insist<R, F: Future<Output = Result<R, Error>>>(
        &self,
        call: impl Fn() -> F,
    ) -> Result<R, Error> {
        let began = Instant::now();
        loop {
            match call().await {
                Err(Error::Unreachable(_)) if began.elapsed() < LOST_AFTER => {
                    tokio::time::sleep(TRY_AGAIN).await;
                }
                done => return done,
            }
        }
    }

    /// Keeps the job this worker's while it works, and brings what the person says.
    async fn keep(self: Arc<Self>, job: String, to: UnboundedSender<Word>) {
        let (mut read, mut heard) = (0, Instant::now());
        loop {
            let next = Next {
                name: self.name.clone(),
                cloud: self.cloud,
                lease: self.lease.clone(),
                working: Some(job.clone()),
                read,
                // On every call: a call without it is taken for an older Vivianne's.
                supports: offer::supports(self.newer.load(Ordering::Relaxed)),
                ..Next::default()
            };
            match self.client.work_next(&self.worker, &next).await {
                Ok(reply) if reply.held => {
                    heard = Instant::now();
                    for event in reply.answers {
                        read = read.max(event.seq);
                        if let Ok(answer) = serde_json::from_value(event.body) {
                            let _ = to.send(Word::Answer(answer, reply.devices.clone()));
                        }
                    }
                    if reply.cancel {
                        let _ = to.send(Word::Stop);
                    }
                }
                // The service was put back to one that refuses what it does not know.
                Err(Error::Refused(_)) if self.newer.swap(false, Ordering::Relaxed) => continue,
                Err(_) if heard.elapsed() < LOST_AFTER => {}
                Ok(_) | Err(_) => {
                    let _ = to.send(Word::Lost);
                    return;
                }
            }
            tokio::time::sleep(SAY_EVERY).await;
        }
    }

    /// Sends what is said, in order, until there is no more.
    async fn send(self: Arc<Self>, job: String, mut said: UnboundedReceiver<Said>) {
        while let Some(said) = said.recv().await {
            let event = NewEvent {
                lease: self.lease.clone(),
                mark: said.mark,
                kind: said.kind.to_owned(),
                body: said.body,
            };
            // Refused (the job has said too much, or is not ours): the rest is still tried.
            let _ = self.insist(|| self.client.job_event(&job, &event)).await;
        }
    }

    async fn fetch(&self, order: &Order, folder: &Path) -> Result<Vec<PathBuf>, String> {
        let mut paths = Vec::new();
        for (n, file) in order.files.iter().enumerate() {
            let mut bytes = Vec::new();
            for part in 0..parts_of(file.size) {
                let more = self
                    .insist(|| self.client.job_part(&order.id, n, part))
                    .await
                    .map_err(|e| format!("{} could not be fetched: {e}", file.name))?;
                bytes.extend_from_slice(&more);
                if bytes.len() as u64 > file.size {
                    break;
                }
            }
            if bytes.len() as u64 != file.size || sha256(&bytes) != file.sha256.to_lowercase() {
                return Err(format!("{} did not arrive as it was sent.", file.name));
            }
            let path = free_path(folder, &file.name);
            std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", file.name))?;
            paths.push(path);
        }
        Ok(paths)
    }

    /// Sends the finished files back. How many parts they took.
    async fn deliver(
        &self,
        order: &Order,
        out: &Path,
        then: &std::collections::BTreeMap<String, String>,
        telling: &Telling,
    ) -> Result<u64, String> {
        let (files, left) = made(out, then);
        let mut parts = 0;
        for (n, file) in files.iter().enumerate() {
            let pieces: Vec<&[u8]> = if file.bytes.is_empty() {
                vec![&[]]
            } else {
                file.bytes.chunks(PART_BYTES).collect()
            };
            for (at, piece) in pieces.iter().enumerate() {
                self.insist(|| {
                    self.client
                        .put_job_part(&order.id, &self.lease, n, at, piece)
                })
                .await
                .map_err(|e| format!("{} could not be sent back: {e}", file.name))?;
                parts += 1;
            }
            let body = json!({ "index": n, "name": file.name, "size": file.bytes.len(), "sha256": file.sha256 });
            telling.say(format!("file:{n}"), "file", body);
        }
        if !left.is_empty() {
            telling.note(
                "left",
                &format!(
                    "Too large or too many to send, so still on {}: {}. They are in {}.",
                    self.name,
                    left.join(", "),
                    out.display()
                ),
            );
        }
        Ok(parts)
    }

    async fn run(
        &self,
        order: &Order,
        said: UnboundedSender<Said>,
        words: &mut UnboundedReceiver<Word>,
        parts: &mut u64,
    ) -> End {
        let mut order = order.clone();
        let own_model = order.thread.is_none() || order.switch_model;
        let found = offer::placed(&order, self.cloud)
            .and_then(|()| offer::begin(&order, &self.worker))
            .and_then(|begun| {
                order.thread = begun.or(order.thread.take());
                let saved = conversation(&order, self.cloud, self.app.as_ref())?;
                if let (Some(saved), Some(folder)) =
                    (&saved, offer::folder_of(&order, &self.worker)?)
                    && Path::new(&saved.workspace) != folder
                {
                    return Err("That conversation is not in that project.".to_owned());
                }
                Ok((saved, offer::own_folder(&order)?))
            });
        let (saved, own_folder) = match found {
            Ok(found) => found,
            Err(why) => return End::Failed(why),
        };
        let (inside, out) = (own_folder.join("in"), own_folder.join("out"));
        // The person's own conversation goes on in its folder, with its model unless they chose another.
        let folder = match &saved {
            Some(saved) => {
                if !own_model {
                    (order.seat, order.model) = (saved.provider.clone(), saved.model.clone());
                }
                PathBuf::from(&saved.workspace)
            }
            None => own_folder,
        };
        if let Err(why) = offer::can_keep(&order, &folder) {
            return End::Failed(why);
        }
        let order = &order;
        for dir in [&inside, &out] {
            if let Err(why) = std::fs::create_dir_all(dir) {
                return End::Failed(why.to_string());
            }
        }
        let files = tokio::select! {
            files = self.fetch(order, &inside) => files,
            end = stopped(words) => return end,
        };
        let files = match files {
            Ok(files) => files,
            Err(why) => return End::Failed(why),
        };
        let then = before(&out);

        let access = Confinement::default();
        let held = tokio::task::spawn_blocking(enforceable)
            .await
            .unwrap_or(false);
        if held {
            access.set(SandboxMode::WorkspaceWrite);
        }
        let own = order.seat != acp::PROVIDER;
        let mut telling =
            Telling::new(said, &order.id, folder.clone(), own.then(|| access.clone()));
        telling.refuses = !own && order.mode == Some(Mode::Plan);
        if own && !held {
            telling.note(
                "open",
                "This computer cannot hold commands to the folder, so each one is asked for.",
            );
        }
        // Read again now that its files are here, and held until the turn has taken it over: nothing said meanwhile is lost.
        let mut lease = None;
        let saved = match saved {
            None => None,
            Some(saved) => {
                lease = vivianne_runtime::store::lease(&saved.id).ok();
                match conversation(order, self.cloud, self.app.as_ref()) {
                    Ok(Some(mut saved)) if lease.is_some() => {
                        if order.switch_model {
                            saved.provider.clone_from(&order.seat);
                            saved.model.clone_from(&order.model);
                            // Before the window reads it, which takes the model from there.
                            if let Err(why) = vivianne_runtime::store::save(&saved) {
                                return End::Failed(why);
                            }
                        }
                        Some(saved)
                    }
                    Err(why) => return End::Failed(why),
                    Ok(_) => return End::Failed(BUSY_THERE.to_owned()),
                }
            }
        };
        let mut session = match self.session(order, &folder, access).await {
            Ok(session) => session,
            Err(why) => return End::Failed(why),
        };
        let fresh = match &saved {
            Some(saved) => {
                session.restore(saved.id.clone(), saved.history.clone());
                session.hold(lease.take());
                false
            }
            None => resume(order, &mut session),
        };
        // The person's own conversation shows it as it happens, whether or not it was open.
        let (to, mut here) = unbounded_channel();
        let shown = saved
            .as_ref()
            .zip(self.app.as_ref())
            .and_then(|(saved, app)| app.open_saved(&saved.id).ok())
            .filter(|chat| chat.phone_begins(&order.text, to));
        let turn = Turn {
            fresh,
            files: &files,
            shown: shown.as_ref(),
            own_model,
        };
        let end = self
            .converse(order, &mut session, turn, &mut telling, words, &mut here)
            .await;
        if let Some(saved) = saved {
            // Its files are the person's project: they stay where they are.
            let id = saved.id.clone();
            put_back(saved, &session, self.app.as_ref(), shown.as_ref());
            offer::ended(&id, &order.id, matches!(end, End::Failed(_)), &telling);
            return end;
        }
        remember(order, &session);
        if matches!(end, End::Lost) {
            return end;
        }
        // What was finished before it failed or was stopped is still the person's.
        match self.deliver(order, &out, &then, &telling).await {
            Ok(sent) => *parts = sent,
            Err(why) if matches!(end, End::Done) => return End::Failed(why),
            Err(_) => {}
        }
        end
    }

    async fn session(
        &self,
        order: &Order,
        folder: &Path,
        access: Confinement,
    ) -> Result<Session, String> {
        let (runtime, at) = (self.runtime.clone(), folder.to_path_buf());
        let mut session = if order.seat == acp::PROVIDER {
            acp::usable(&order.model).await?;
            let services = crate::services::get().ok_or("coding agents are not available here")?;
            let agent = crate::chat::setup::placeholder_agent(folder)?;
            let mut session = Session::new(agent, runtime, at.clone());
            session.use_harness(&order.model, services.acp.clone(), at);
            session
        } else {
            let (make, order, place) = (self.make.clone(), order.clone(), folder.to_path_buf());
            // It reads settings and instruction files.
            let agent = tokio::task::spawn_blocking(move || make(&order, &place, access))
                .await
                .map_err(|e| e.to_string())??;
            Session::new(agent, runtime, at)
        };
        offer::hold(&mut session, order.mode);
        Ok(session)
    }

    async fn converse(
        &self,
        order: &Order,
        session: &mut Session,
        turn: Turn<'_>,
        telling: &mut Telling,
        words: &mut UnboundedReceiver<Word>,
        here: &mut UnboundedReceiver<Here>,
    ) -> End {
        let Turn {
            fresh,
            files,
            shown,
            own_model,
        } = turn;
        // A conversation of the person's keeps the model its agent is on, unless they chose another.
        if let (Some(services), true, true) = (
            crate::services::get(),
            order.seat == acp::PROVIDER,
            own_model,
        ) {
            services
                .acp
                .use_model(session.thread_id(), order.sub.as_deref());
        }
        let attached: Vec<AttachedFile> = files
            .iter()
            .filter_map(|f| AttachedFile::from_path(f))
            .collect();
        let (pictures, rest) = match session.attachment_store() {
            Some(store) => crate::chat::pictures::split(&store, &attached),
            None => (Vec::new(), attached),
        };
        let text = message(order, fresh, &rest);
        let Some(mut run) = session.send_with(text, pictures, offer::thinking(order)) else {
            let why = session.take_refusal();
            return End::Failed(why.unwrap_or_else(|| "It could not be started.".to_owned()));
        };
        let mut look = tokio::time::interval(Duration::from_secs(5));
        loop {
            let answers = tokio::select! {
                event = run.events.recv() => match event {
                    None => break,
                    Some(AgentEvent::Question { id, questions }) => {
                        let asked: Vec<&str> = questions.iter().map(|q| q.question.as_str()).collect();
                        telling.note(&format!("asked:{id}"), &format!(
                            "It asked: {} It was told to use its best judgement. Answer in your next message.",
                            asked.join(" ")
                        ));
                        let _ = session.answer_questions(&id, use_judgement(&questions));
                        Vec::new()
                    }
                    Some(event) => {
                        if let Some(chat) = shown {
                            chat.phone_hears(&event);
                        }
                        let wanted = match &event {
                            AgentEvent::Approval { id, .. } => {
                                telling.each_time(id, session.must_ask_each_time(id));
                                session.wanted(id)
                            }
                            _ => None,
                        };
                        telling.hear(&event, wanted).into_iter().collect()
                    }
                },
                word = words.recv() => match word {
                    Some(Word::Answer(answer, devices)) => telling.answered(&answer, &devices),
                    Some(Word::Stop) => {
                        session.cancel();
                        telling.end();
                        return End::Stopped;
                    }
                    Some(Word::Lost) | None => {
                        session.cancel();
                        return End::Lost;
                    }
                },
                Some(did) = here.recv() => match did {
                    Here::Answer(id, allow) if telling.answered_here(&id, allow) => vec![(id, allow)],
                    Here::Answer(..) => Vec::new(),
                    Here::Stop => {
                        session.cancel();
                        telling.end();
                        return End::Stopped;
                    }
                },
                _ = look.tick() => telling.given_up(),
            };
            for (id, allow) in answers {
                if let Some(chat) = shown {
                    chat.phone_answered(&id, allow);
                }
                session.answer(&id, allow);
            }
        }
        telling.end();
        let error = match run.done.await {
            Ok(finished) => session.finish(finished),
            Err(_) => Some(session.lost()),
        };
        error.map_or(End::Done, End::Failed)
    }
}

/// Waits for the person to stop it or for it to be lost.
async fn stopped(words: &mut UnboundedReceiver<Word>) -> End {
    loop {
        match words.recv().await {
            Some(Word::Answer(..)) => {}
            Some(Word::Stop) => return End::Stopped,
            Some(Word::Lost) | None => return End::Lost,
        }
    }
}
