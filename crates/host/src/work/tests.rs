//! Whole jobs against a service in memory that keeps what it was sent.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use futures::stream;
use serde_json::{Value, json};
use vivianne_core::{Role, ToolCall};
use vivianne_providers::{ChatEvent, ChatRequest, EventStream, Provider, ProviderError};

use super::folder::sha256;
use super::secrets::tests::{phone, sign};
use super::*;

const CHILD: &str = "VIV_WORK_TEST_CHILD";

fn in_own_home() -> bool {
    let current = std::thread::current();
    let test = current.name().unwrap();
    if std::env::var_os(CHILD).is_some() {
        return true;
    }
    let home = std::env::temp_dir().join(format!(
        "viv-{}-{}",
        test.replace(':', "-"),
        std::process::id()
    ));
    std::fs::create_dir_all(&home).unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env(CHILD, "1")
        .env("VIV_HOME", &home)
        // For the window of one test. Nothing is asked of it.
        .env("VIV_PROVIDER", "openai")
        .env("VIV_MODEL", "none")
        .env("OPENAI_API_KEY", "none")
        .status()
        .unwrap();
    let _ = std::fs::remove_dir_all(&home);
    assert!(status.success(), "{test} failed in its own home");
    false
}

#[derive(Default)]
struct Kept {
    jobs: VecDeque<Value>,
    /// Which question is answered how. The mac is made from what was shown.
    say: HashMap<String, &'static str>,
    answers: Vec<Value>,
    events: Vec<(String, Value)>,
    parts: HashMap<String, Vec<u8>>,
    ends: Vec<Value>,
    /// Whether the service is one that reads the newer parts of a call, and what each call said it knows.
    newer: bool,
    said: Vec<Value>,
    /// Put back: it refuses them now.
    back: bool,
}

#[derive(Clone, Default)]
struct Service(Arc<Mutex<Kept>>);

#[async_trait]
impl Transport for Service {
    async fn send(
        &self,
        request: &vivianne_hub_client::Request,
        _: Option<&str>,
    ) -> Result<(u16, Value), String> {
        let mut kept = self.0.lock().unwrap();
        let body = request.body.clone().unwrap_or_default();
        let path = request.path.as_str();
        let reply = if path.ends_with("/next") {
            kept.said.push(body["supports"].clone());
            if kept.back && !body["supports"].is_null() {
                kept.newer = false;
                return Ok((
                    400,
                    json!({ "error": "the request body is not what this call takes" }),
                ));
            }
            let working = body["working"].is_string();
            let read = body["read"].as_u64().unwrap();
            let new: Vec<_> = kept
                .answers
                .iter()
                .filter(|a| a["seq"].as_u64().unwrap() > read)
                .cloned()
                .collect();
            let job = if working { None } else { kept.jobs.pop_front() };
            let takes = if kept.newer {
                vec!["project"]
            } else {
                Vec::new()
            };
            json!({ "job": job, "held": working, "answers": new, "devices": [phone("p", 7)], "takes": takes })
        } else if path.ends_with("/events") {
            let mark = body["mark"].as_str().unwrap().to_owned();
            if body["kind"] == "ask" {
                let ask: vivianne_projects::jobs::Ask =
                    serde_json::from_value(body["body"].clone()).unwrap();
                let job = path.split('/').nth(3).unwrap();
                if let Some(say) = kept.say.get(&ask.ask).copied() {
                    let words =
                        vivianne_projects::jobs::answer_words(job, &ask.ask, say, &ask.shown());
                    let answer = json!({ "ask": ask.ask, "say": say, "mac": sign("p", 7, &words) });
                    let seq = kept.answers.len() + 1;
                    kept.answers
                        .push(json!({ "seq": seq, "kind": "answer", "body": answer }));
                }
            }
            kept.events.push((mark, body["body"].clone()));
            json!({})
        } else if path.ends_with("/finish") {
            kept.ends.push(body);
            json!({})
        } else if path == "/v1/devices" {
            json!({ "devices": [phone("p", 7)] })
        } else if request.method == "PUT" {
            let bytes = STANDARD.decode(body["body"].as_str().unwrap()).unwrap();
            kept.parts.insert(path.to_owned(), bytes);
            json!({})
        } else {
            json!({ "body": STANDARD.encode(&kept.parts[path]) })
        };
        Ok((200, reply))
    }
}

/// Copies the file it was sent into `out/`, asking first, and says which messages it saw.
#[derive(Debug)]
struct Copies;

#[async_trait]
impl Provider for Copies {
    fn id(&self) -> &'static str {
        "openai"
    }

    async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
        // The engine adds messages of its own, so the person's are told by their words.
        let of = |role| request.messages.iter().filter(move |m| m.role == role);
        let asked = of(Role::User)
            .filter(|m| m.text.contains("Copy the note"))
            .count();
        let event = if of(Role::Tool).count() >= asked {
            ChatEvent::Text(format!("Done with {} on turn {asked}.", request.model))
        } else {
            let found = std::fs::read_to_string(home().unwrap().join("jobs/chat-1/in/note.txt"));
            ChatEvent::ToolCall(ToolCall {
                id: format!("call-{}", request.messages.len()),
                name: "write".to_owned(),
                args: json!({ "path": "out/copy.txt", "content": found.unwrap() }),
            })
        };
        Ok(Box::pin(stream::iter([Ok(event), Ok(ChatEvent::Done)])))
    }
}

fn now() -> u64 {
    let since = std::time::SystemTime::UNIX_EPOCH.elapsed().unwrap();
    u64::try_from(since.as_millis()).unwrap()
}

fn order(id: &str, after: Option<&str>, file: &[u8]) -> Value {
    let text = json!({
        "id": id, "chat": "chat-1", "text": "Copy the note", "seat": "openai", "model": "gpt-test",
        "after": after, "earlier": "", "at": now(),
        "files": [{ "name": "../note.txt", "size": file.len(), "sha256": sha256(file) }],
    })
    .to_string();
    let mac = sign("p", 7, &vivianne_projects::jobs::order_words(&text));
    json!({ "order": text, "mac": mac })
}

/// Runs a worker until `ends` jobs are over.
fn work_until(service: &Service, ends: usize, model: Arc<dyn Provider>) {
    work_with(service, ends, model, None);
}

fn work_with(
    service: &Service,
    ends: usize,
    model: Arc<dyn Provider>,
    app: Option<Arc<crate::app::App>>,
) {
    work_as(service, ends, model, app, true);
}

/// `known`: the test's phone gave work here before.
fn work_as(
    service: &Service,
    ends: usize,
    model: Arc<dyn Provider>,
    app: Option<Arc<crate::app::App>>,
    known: bool,
) {
    if known {
        let mut state = super::state::State::load();
        state.known.insert("p".to_owned());
        state.save().unwrap();
    }
    let runtime = Arc::new(Runtime::new().unwrap());
    let mut setup = Setup::new(runtime.clone(), false);
    setup.app = app;
    setup.seats = Some(Vec::new());
    setup.make = Arc::new(move |order, folder, access| {
        Ok(crate::chat::setup::build_agent(
            model.clone(),
            &order.model,
            folder,
            Vec::new(),
            None,
            Some(access),
        ))
    });
    let watched = service.clone();
    setup.go_on = Box::new(move || watched.0.lock().unwrap().ends.len() < ends);
    let client = Client::new(service.clone(), Some("t".to_owned()));
    runtime
        .block_on(async { tokio::time::timeout(Duration::from_secs(40), run(client, setup)).await })
        .unwrap_or_else(|_| {
            let kept = service.0.lock().unwrap();
            panic!("still at it: {:?} {:?}", kept.events, kept.ends)
        })
        .unwrap();
}

#[test]
fn a_file_goes_in_and_the_finished_one_comes_back_and_the_next_message_goes_on() {
    if !in_own_home() {
        return;
    }
    let service = Service::default();
    {
        let mut kept = service.0.lock().unwrap();
        // Each job numbers its own questions. The second would write what is there already.
        kept.say.insert("q1".to_owned(), "allow");
        for id in ["j1", "j2"] {
            let part = format!("/v1/jobs/{id}/parts/in/0/0");
            kept.parts.insert(part, id.as_bytes().to_vec());
        }
        // The second file has the same name; the model goes on reading the first, so nothing new comes back.
        kept.jobs.push_back(order("j1", None, b"j1"));
        kept.jobs.push_back(order("j2", Some("j1"), b"j2"));
    }
    work_until(&service, 2, Arc::new(Copies));
    let kept = service.0.lock().unwrap();
    assert_eq!(kept.ends[0]["status"], "done", "{:?}", kept.ends);
    assert_eq!(kept.ends[0]["parts"], 1);
    assert_eq!(kept.parts["/v1/jobs/j1/parts/out/0/0"], b"j1");
    let file = kept
        .events
        .iter()
        .find(|(mark, _)| mark == "file:0")
        .unwrap();
    assert_eq!(file.1["name"], "copy.txt");
    // The second message went on in the conversation of the first.
    let said = |words: &str| {
        let texts = kept
            .events
            .iter()
            .filter(|(mark, _)| mark.starts_with("text:"));
        texts
            .filter(|(_, body)| body["text"].as_str().unwrap().starts_with(words))
            .count()
    };
    assert_eq!(said("Done with gpt-test on turn 1."), 1);
    assert_eq!(said("Done with gpt-test on turn 2."), 1);
    assert_eq!(kept.ends[1]["parts"], 0);
}

#[test]
fn an_order_that_is_not_the_persons_or_was_done_before_does_nothing() {
    if !in_own_home() {
        return;
    }
    let service = Service::default();
    {
        let mut kept = service.0.lock().unwrap();
        kept.say.insert("q1".to_owned(), "refuse");
        kept.parts
            .insert("/v1/jobs/j1/parts/in/0/0".to_owned(), b"x".to_vec());
        let mut forged = order("j0", None, b"x");
        forged["mac"] = json!(sign("p", 8, forged["order"].as_str().unwrap()));
        // Another text under a real signature.
        let mut changed = order("j0", None, b"x");
        changed["order"] = json!(changed["order"].as_str().unwrap().replace("Copy", "Send"));
        let good = order("j1", None, b"x");
        kept.jobs.extend([forged, changed, good.clone(), good]);
    }
    work_until(&service, 4, Arc::new(Copies));
    let kept = service.0.lock().unwrap();
    let ends: Vec<_> = kept
        .ends
        .iter()
        .map(|e| e["status"].as_str().unwrap())
        .collect();
    assert_eq!(
        ends,
        ["failed", "failed", "done", "failed"],
        "{:?}",
        kept.ends
    );
    assert!(
        kept.ends[0]["error"]
            .as_str()
            .unwrap()
            .contains("not come from a phone")
    );
    // Refused, so nothing was written.
    assert!(!kept.parts.keys().any(|k| k.contains("/out/")));
}

/// Makes a file with a command, then tries to make one outside the job's folder.
#[derive(Debug)]
struct Strays;

#[async_trait]
impl Provider for Strays {
    fn id(&self) -> &'static str {
        "openai"
    }

    async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
        let done = request
            .messages
            .iter()
            .filter(|m| m.role == Role::Tool)
            .count();
        let event = match ["echo made > out/made.txt", "echo no > ../escaped.txt"].get(done) {
            None => ChatEvent::Text("Done.".to_owned()),
            Some(command) => ChatEvent::ToolCall(ToolCall {
                id: format!("call-{done}"),
                name: "shell".to_owned(),
                args: json!({ "command": command }),
            }),
        };
        Ok(Box::pin(stream::iter([Ok(event), Ok(ChatEvent::Done)])))
    }
}

/// With this computer's real shell. Where commands can be held to the folder, the second is; where they cannot, a yes
/// for the whole job was never on offer, so it is asked for and refused.
#[test]
fn a_yes_for_the_whole_job_does_not_let_a_command_out_of_its_folder() {
    if !in_own_home() {
        return;
    }
    let service = Service::default();
    {
        let mut kept = service.0.lock().unwrap();
        let held = vivianne_tools::confinement::enforceable();
        kept.say
            .insert("q1".to_owned(), if held { "always" } else { "allow" });
        kept.say.insert("q2".to_owned(), "refuse");
        kept.parts
            .insert("/v1/jobs/j1/parts/in/0/0".to_owned(), b"x".to_vec());
        kept.jobs.push_back(order("j1", None, b"x"));
    }
    work_until(&service, 1, Arc::new(Strays));
    let kept = service.0.lock().unwrap();
    assert_eq!(kept.ends[0]["status"], "done", "{:?}", kept.ends);
    let file = kept.events.iter().find(|(mark, _)| mark == "file:0");
    assert_eq!(
        file.map(|f| &f.1["name"]),
        Some(&json!("made.txt")),
        "{:?}",
        kept.events
    );
    assert!(!home().unwrap().join("jobs/escaped.txt").exists());
}

/// Says what it was sent last, and with which model.
#[derive(Debug)]
struct Echoes;

#[async_trait]
impl Provider for Echoes {
    fn id(&self) -> &'static str {
        "openai"
    }

    async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
        let mut all = request.messages.iter().rev();
        let last = all
            .find(|m| m.role == Role::User && m.text.contains("Go on"))
            .unwrap();
        let text = format!("{} heard: {}", request.model, last.text);
        Ok(Box::pin(stream::iter([
            Ok(ChatEvent::Text(text)),
            Ok(ChatEvent::Done),
        ])))
    }
}

#[test]
fn a_conversation_of_this_computer_goes_on_where_it_is() {
    use vivianne_runtime::store::{self, SavedThread};
    if !in_own_home() {
        return;
    }
    let project = home().unwrap().join("project");
    std::fs::create_dir_all(&project).unwrap();
    let saved = SavedThread {
        origin: vivianne_runtime::origin::Origin::default(),
        id: "t1".to_owned(),
        workspace: project.display().to_string(),
        title: "The parser".to_owned(),
        title_source: "user".to_owned(),
        provider: "openai".to_owned(),
        model: "gpt-its-own".to_owned(),
        mode: vivianne_core::Mode::Auto,
        updated_at: 1,
        history: vec![
            vivianne_core::Message::new(Role::User, "Fix the parser".to_owned()),
            vivianne_core::Message::new(Role::Assistant, "Fixed.".to_owned()),
        ],
        parent: None,
    };
    store::save(&saved).unwrap();
    let going = |id: &str, thread: &str, worker: &str| {
        let text = json!({
            "id": id, "chat": thread, "thread": thread, "worker": worker, "text": "Go on",
            "seat": "", "model": "", "earlier": "", "at": now(), "files": [],
        })
        .to_string();
        json!({ "mac": sign("p", 7, &vivianne_projects::jobs::order_words(&text)), "order": text })
    };
    // It is on the screen, as it mostly is.
    let (updates, _heard) = tokio::sync::mpsc::unbounded_channel();
    let runtime = Arc::new(Runtime::new().unwrap());
    let app = crate::app::App::new(runtime, project, updates).unwrap();
    let open = app.open_saved("t1").unwrap();
    let mut heard = app.take_updates("t1").unwrap();
    let service = Service::default();
    let me = id().unwrap();
    service.0.lock().unwrap().jobs.extend([
        going("j1", "t1", &me),
        going("j2", "t1", "another"),
        going("j3", "nowhere", &me),
    ]);
    work_with(&service, 3, Arc::new(Echoes), Some(app));
    let kept = service.0.lock().unwrap();
    let ends: Vec<_> = kept
        .ends
        .iter()
        .map(|e| e["status"].as_str().unwrap())
        .collect();
    assert_eq!(ends, ["done", "failed", "failed"], "{:?}", kept.ends);
    // Its own model, in its own words: nothing about phones or folders is added.
    let after = store::load("t1").unwrap();
    assert_eq!(
        (after.title.as_str(), after.mode),
        ("The parser", saved.mode)
    );
    assert_eq!(after.workspace, saved.workspace);
    assert_eq!(after.history[..2], saved.history[..]);
    assert_eq!(
        after.history.last().unwrap().text,
        "gpt-its-own heard: Go on"
    );
    // The window showed it as it happened: the words from the phone, then the reply, then that it was over.
    let seen = std::iter::from_fn(|| heard.try_recv().ok())
        .map(|u| format!("{u:?}"))
        .collect::<Vec<_>>();
    let at = |what: &str| {
        seen.iter()
            .position(|u| u.contains(what))
            .unwrap_or_else(|| panic!("no {what} in {seen:#?}"))
    };
    assert!(at("Appended(User(\"Go on\"))") < at("Running(true)"));
    assert!(at("Running(true)") < at("Appended(Assistant("));
    assert!(at("Appended(Assistant(") < at("Running(false)"));
    // The window has it too, and there is no second copy.
    assert_eq!(open.items().len(), 4);
    assert_eq!(store::list_everywhere().len(), 1);
    // The next one may be said from the window: nothing holds on to it.
    drop(store::lease("t1").unwrap());
}

#[test]
fn a_rented_machine_leaves_when_there_is_nothing_to_do() {
    if !in_own_home() {
        return;
    }
    let runtime = Arc::new(Runtime::new().unwrap());
    let mut setup = Setup::new(runtime.clone(), true);
    setup.seats = Some(Vec::new());
    setup.leave_after = Some(Duration::from_millis(50));
    let given =
        json!({ "worker": "w1", "token": "vivw_x", "address": "https://hub.test", "keys": {} });
    let client = Client::new(Service::default(), Some("t".to_owned()));
    let done = async {
        assert!(super::settle("{}").await.is_err());
        super::settle(&given.to_string()).await.unwrap();
        assert_eq!(super::state::Switch::load().id, "w1");
        tokio::time::timeout(Duration::from_secs(20), run(client, setup)).await
    };
    runtime.block_on(done).expect("it left").unwrap();
}

#[test]
fn a_job_in_a_project_is_a_conversation_of_that_project_and_never_done_anywhere_else() {
    use vivianne_runtime::origin::By;
    use vivianne_runtime::store;
    if !in_own_home() {
        return;
    }
    let project = home().unwrap().join("shop");
    std::fs::create_dir_all(&project).unwrap();
    vivianne_runtime::projects::add_folder(&project).unwrap();
    let me = id().unwrap();
    let id_of = super::offer::projects(&me)[0].0.id.clone();
    let going = |id: &str, project: &str| {
        let text = json!({
            "id": id, "chat": id, "worker": me, "project": project, "title": "Reset link", "thinking": "high",
            "text": "Go on", "seat": "openai", "model": "gpt-asked", "earlier": "", "at": now(), "files": [],
        })
        .to_string();
        json!({ "mac": sign("p", 7, &vivianne_projects::jobs::order_words(&text)), "order": text })
    };
    let service = Service::default();
    service
        .0
        .lock()
        .unwrap()
        .jobs
        .extend([going("j1", &id_of), going("j2", "0000")]);
    work_with(&service, 2, Arc::new(Echoes), None);
    let kept = service.0.lock().unwrap();
    assert_eq!(kept.ends[0]["status"], "done", "{:?}", kept.ends);
    assert_eq!(
        kept.ends[1]["error"],
        "That project is not on this computer any more."
    );
    let all = store::list_everywhere();
    assert_eq!(all.len(), 1);
    let saved = store::load(&all[0].1.id).unwrap();
    assert_eq!(std::path::Path::new(&saved.workspace), project);
    assert_eq!(
        (saved.title.as_str(), saved.origin.by),
        ("Reset link", By::SuperbotPhone)
    );
    assert_eq!(saved.origin.job.as_deref(), Some("j1"));
    assert_eq!(saved.history.last().unwrap().text, "gpt-asked heard: Go on");
}

#[test]
fn newer_parts_are_said_only_to_a_service_that_reads_them_and_dropped_when_it_is_put_back() {
    if !in_own_home() {
        return;
    }
    let service = Service::default();
    service.0.lock().unwrap().newer = true;
    let runtime = Arc::new(Runtime::new().unwrap());
    let mut setup = Setup::new(runtime.clone(), false);
    setup.seats = Some(Vec::new());
    let watched = service.clone();
    // Once it has said what it knows, the service is put back; a few calls later the worker is ended.
    setup.go_on = Box::new(move || {
        let mut kept = watched.0.lock().unwrap();
        kept.back = kept.back || kept.said.iter().any(|s| !s.is_null());
        kept.said.len() < 4
    });
    let client = Client::new(service.clone(), Some("t".to_owned()));
    runtime
        .block_on(async { tokio::time::timeout(Duration::from_secs(60), run(client, setup)).await })
        .expect("it ended")
        .unwrap();
    let said = &service.0.lock().unwrap().said;
    // Without them first, then with them, and without them once they were refused.
    let with: Vec<bool> = said.iter().map(|s| !s.is_null()).collect();
    assert!(
        !with[0] && with.contains(&true) && with.last() == Some(&false),
        "{said:?}"
    );
}

#[test]
fn work_from_a_new_phone_waits_and_starts_once_it_is_allowed_on_the_computer() {
    if !in_own_home() {
        return;
    }
    let service = Service::default();
    {
        let mut kept = service.0.lock().unwrap();
        kept.jobs.push_back(order("job-1", None, b"x"));
        kept.parts
            .insert("/v1/jobs/job-1/parts/in/0/0".to_owned(), b"x".to_vec());
        kept.say.insert("q1".to_owned(), "allow");
    }
    let from_the_computer = service.clone();
    let allowing = std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let noted = from_the_computer
                .0
                .lock()
                .unwrap()
                .events
                .iter()
                .any(|(mark, _)| mark == "note:allow");
            if noted {
                assert!(from_the_computer.0.lock().unwrap().ends.is_empty());
                let waiting = waiting_phones();
                assert_eq!(waiting.len(), 1);
                allow_phone(&waiting[0].0).unwrap();
                return;
            }
        }
    });
    work_as(&service, 1, Arc::new(Copies), None, false);
    allowing.join().unwrap();
    assert_eq!(service.0.lock().unwrap().ends[0]["status"], "done");
}

mod kinds;
