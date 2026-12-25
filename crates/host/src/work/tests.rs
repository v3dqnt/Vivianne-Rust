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
use super::secrets::sign;
use super::*;

const CHILD: &str = "VIV_WORK_TEST_CHILD";
const CODE: &str = "0123456789ABCDEFGHJKMNPQRS";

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
            let working = body["working"].is_string();
            let read = body["read"].as_u64().unwrap();
            let new: Vec<_> = kept
                .answers
                .iter()
                .filter(|a| a["seq"].as_u64().unwrap() > read)
                .cloned()
                .collect();
            let job = if working { None } else { kept.jobs.pop_front() };
            json!({ "job": job, "held": working, "answers": new })
        } else if path.ends_with("/events") {
            let mark = body["mark"].as_str().unwrap().to_owned();
            if body["kind"] == "ask" {
                let ask: vivianne_projects::jobs::Ask =
                    serde_json::from_value(body["body"].clone()).unwrap();
                let job = path.split('/').nth(3).unwrap();
                if let Some(say) = kept.say.get(&ask.ask).copied() {
                    let words =
                        vivianne_projects::jobs::answer_words(job, &ask.ask, say, &ask.shown());
                    let answer = json!({ "ask": ask.ask, "say": say, "mac": sign(CODE, &words) });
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
    let mac = sign(CODE, &vivianne_projects::jobs::order_words(&text));
    json!({ "order": text, "mac": mac })
}

/// Runs a worker until `ends` jobs are over.
fn work_until(service: &Service, ends: usize, model: Arc<dyn Provider>) {
    let runtime = Arc::new(Runtime::new().unwrap());
    runtime.block_on(keep(CODE)).unwrap();
    let mut setup = Setup::new(runtime.clone(), false);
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
        forged["mac"] = json!("0".repeat(64));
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
            .contains("not paired")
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
