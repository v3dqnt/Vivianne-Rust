//! What an order's mode and sort of work hold a job to.

use std::sync::Mutex;

use vivianne_projects::jobs::Order;

use super::*;
use crate::work::offer;

/// Makes one call, then says what came of it.
#[derive(Debug)]
struct Once(&'static str, Value);

#[async_trait]
impl Provider for Once {
    fn id(&self) -> &'static str {
        "openai"
    }

    async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
        let result = request.messages.iter().rfind(|m| m.role == Role::Tool);
        let event = match result {
            Some(result) => ChatEvent::Text(result.text.clone()),
            None => ChatEvent::ToolCall(ToolCall {
                id: "call-1".to_owned(),
                name: self.0.to_owned(),
                args: self.1.clone(),
            }),
        };
        Ok(Box::pin(stream::iter([Ok(event), Ok(ChatEvent::Done)])))
    }
}

/// Does one job whose order has `more`, refusing whatever is asked. What was asked about, and how it ended.
fn asked(more: Value, call: Once) -> (Vec<String>, Value) {
    let mut text: Value = json!({
        "id": "j1", "chat": "chat-1", "text": "Do it", "seat": "openai", "model": "gpt-test",
        "files": [], "at": now(),
    });
    for (k, v) in more.as_object().unwrap() {
        text[k] = v.clone();
    }
    let text = text.to_string();
    let mac = sign("p", 7, &vivianne_projects::jobs::order_words(&text));
    let service = Service::default();
    {
        let mut kept = service.0.lock().unwrap();
        kept.say.insert("q1".to_owned(), "refuse");
        kept.jobs.push_back(json!({ "order": text, "mac": mac }));
    }
    work_until(&service, 1, Arc::new(call));
    let kept = service.0.lock().unwrap();
    let asks = kept
        .events
        .iter()
        .filter(|(mark, _)| mark.starts_with("ask:"))
        .map(|(_, body)| body["detail"].as_str().unwrap_or_default().to_owned())
        .collect();
    (asks, kept.ends[0].clone())
}

fn write() -> Once {
    Once("write", json!({ "path": "new.txt", "content": "x" }))
}

fn written(under: &str) -> bool {
    let home = vivianne_ai::paths::viv_home().unwrap();
    home.join(under).join("new.txt").exists()
}

#[test]
fn a_plan_job_changes_nothing_and_asks_nothing() {
    if !in_own_home() {
        return;
    }
    let (asks, end) = asked(json!({ "mode": "plan" }), write());
    assert_eq!(end["status"], "done", "{end}");
    assert!(
        asks.is_empty() && !written("superbot/jobs/chat-1"),
        "{asks:?}"
    );
}

#[test]
fn an_ask_job_asks_even_before_what_only_looks() {
    if !in_own_home() {
        return;
    }
    let look = Once("shell", json!({ "command": "ls" }));
    let (asks, end) = asked(json!({ "mode": "ask" }), look);
    assert_eq!(
        (asks, &end["status"]),
        (vec!["ls".to_owned()], &json!("done"))
    );
}

fn holds() {
    HELD.store(true, std::sync::atomic::Ordering::Relaxed);
}

fn superbot() -> Value {
    json!({ "kind": "superbot" })
}

#[test]
fn work_apart_runs_by_itself_and_sends_back_what_it_made_wherever_it_put_it() {
    if !in_own_home() {
        return;
    }
    holds();
    let call = Once("write", json!({ "path": "report/new.txt", "content": "x" }));
    let (asks, end) = asked(superbot(), call);
    assert!(asks.is_empty(), "{asks:?}");
    assert_eq!(
        (&end["status"], &end["parts"]),
        (&json!("done"), &json!(1)),
        "{end}"
    );
    let folder = crate::superbot::jobs().join("j1");
    assert!(crate::superbot::is_job(&folder) && folder.join("report/new.txt").exists());
}

#[test]
fn work_apart_still_asks_before_it_reaches_past_its_folder() {
    if !in_own_home() {
        return;
    }
    holds();
    let home = vivianne_ai::paths::viv_home().unwrap();
    for call in [
        Once("shell", json!({ "command": "git push" })),
        Once("read", json!({ "path": home.join("auth.json") })),
    ] {
        let _ = std::fs::remove_file(home.join("superbot/state.json"));
        let name = call.0;
        let (asks, _) = asked(superbot(), call);
        assert_eq!(asks.len(), 1, "{name} {asks:?}");
    }
    // Writing elsewhere is refused outright, and takes a wider sandbox mode, which is asked for.
    let _ = std::fs::remove_file(home.join("superbot/state.json"));
    let plain = Once(
        "write",
        json!({ "path": home.join("new.txt"), "content": "x" }),
    );
    let (_, end) = asked(superbot(), plain);
    assert_eq!(end["status"], "done", "{end}");
    let _ = std::fs::remove_file(home.join("superbot/state.json"));
    // A command asks for the wider mode it needs; the file tools are simply refused.
    let wider = json!({ "command": "echo x",
        "sandbox_permissions": "danger-full-access", "justification": "to put it there" });
    let (asks, _) = asked(superbot(), Once("shell", wider));
    assert_eq!(asks.len(), 1, "{asks:?}");
    assert!(!written(""));
}

#[test]
fn work_apart_reads_an_ordinary_file_elsewhere_without_asking() {
    if !in_own_home() {
        return;
    }
    holds();
    let file = std::env::temp_dir().join(format!("note-{}.txt", std::process::id()));
    std::fs::write(&file, "x").unwrap();
    let (asks, end) = asked(superbot(), Once("read", json!({ "path": file })));
    assert!(asks.is_empty() && end["status"] == "done", "{asks:?} {end}");
}

#[test]
fn a_task_that_needs_a_project_stops_there_and_says_so() {
    if !in_own_home() {
        return;
    }
    holds();
    let service = Service::default();
    let order = json!({
        "id": "j1", "chat": "chat-1", "text": "Fix it", "seat": "openai", "model": "gpt-test",
        "files": [], "at": now(), "kind": "superbot",
    })
    .to_string();
    let mac = sign("p", 7, &vivianne_projects::jobs::order_words(&order));
    let job = json!({ "order": order, "mac": mac });
    service.0.lock().unwrap().jobs.push_back(job);
    let call = Once("needs_project", json!({ "why": "a fix in shop" }));
    work_until(&service, 1, Arc::new(call));
    let kept = service.0.lock().unwrap();
    let told: Vec<&Value> = kept.events.iter().map(|(_, body)| body).collect();
    assert_eq!(
        told.iter().filter(|b| b["why"] == "a fix in shop").count(),
        1,
        "{told:?}"
    );
    assert!(told.iter().all(|b| b.get("ask").is_none()), "{told:?}");
    assert_eq!(kept.ends[0]["status"], "done", "{:?}", kept.ends);
}

/// Calls `task` once; the subagent reads the file it is told to, and what it read is kept.
#[derive(Debug)]
struct Delegates(Value, Arc<Mutex<Vec<String>>>);

#[async_trait]
impl Provider for Delegates {
    fn id(&self) -> &'static str {
        "openai"
    }

    async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
        let child = request
            .messages
            .iter()
            .any(|m| m.text.contains("CHILD-TASK"));
        let result = request.messages.iter().rfind(|m| m.role == Role::Tool);
        let event = match result {
            Some(result) => {
                if child {
                    self.1.lock().unwrap().push(result.text.clone());
                }
                ChatEvent::Text("done".to_owned())
            }
            None => ChatEvent::ToolCall(ToolCall {
                id: "call-1".to_owned(),
                name: if child { "read" } else { "task" }.to_owned(),
                args: if child {
                    self.0.clone()
                } else {
                    json!({ "description": "d", "prompt": "CHILD-TASK", "run_in_background": false })
                },
            }),
        };
        Ok(Box::pin(stream::iter([Ok(event), Ok(ChatEvent::Done)])))
    }
}

#[test]
fn a_subagent_of_work_apart_is_held_the_same() {
    if !in_own_home() {
        return;
    }
    holds();
    let home = vivianne_ai::paths::viv_home().unwrap();
    for (id, name, seen) in [("j1", "plain.txt", true), ("j2", "auth.json", false)] {
        std::fs::write(home.join(name), "MARKER").unwrap();
        let service = Service::default();
        let order = json!({
            "id": id, "chat": "chat-1", "text": "Do it", "seat": "openai", "model": "gpt-test",
            "files": [], "at": now(), "kind": "superbot",
        })
        .to_string();
        let mac = sign("p", 7, &vivianne_projects::jobs::order_words(&order));
        let job = json!({ "order": order, "mac": mac });
        service.0.lock().unwrap().jobs.push_back(job);
        let read = Arc::new(Mutex::new(Vec::new()));
        let _ = std::fs::remove_file(home.join("superbot/state.json"));
        let model = Delegates(json!({ "path": home.join(name) }), read.clone());
        work_until(&service, 1, Arc::new(model));
        let read = read.lock().unwrap();
        assert_eq!(read.len(), 1, "{name} {read:?}");
        assert_eq!(read[0].contains("MARKER"), seen, "{name} {read:?}");
    }
}

#[test]
fn without_a_sarvam_key_the_task_says_so_instead_of_using_another_model() {
    let folder = crate::superbot::jobs().join("j1");
    let order = json!({
        "id": "j1", "chat": "c", "text": "t", "seat": "sarvam", "model": "m", "files": [], "at": 0,
    });
    let order: Order = serde_json::from_value(order).unwrap();
    let why = offer::no_key(&order, &folder, "PC", false).unwrap_err();
    assert!(
        why.starts_with("Add your Sarvam key in Vivianne on PC."),
        "{why}"
    );
    assert!(offer::no_key(&order, &folder, "PC", true).is_ok());
}

#[test]
fn an_order_for_code_never_runs_where_everything_runs_by_itself() {
    let folder = crate::superbot::jobs().join("j1");
    for (more, ok) in [
        (json!({}), true),
        (json!({ "kind": "superbot" }), true),
        (json!({ "kind": "code" }), false),
        (json!({ "mode": "plan" }), false),
        (json!({ "mode": "ask" }), false),
    ] {
        let mut order = json!({
            "id": "j2", "chat": "c", "text": "t", "seat": "openai", "model": "m", "files": [], "at": 0,
        });
        for (k, v) in more.as_object().unwrap() {
            order[k] = v.clone();
        }
        let order: Order = serde_json::from_value(order).unwrap();
        let kept = offer::can_keep(&order, &folder, true, "PC");
        assert_eq!(kept.is_ok(), ok, "{more} {kept:?}");
    }
}

#[test]
fn work_apart_is_not_done_where_its_writes_cannot_be_held() {
    if !in_own_home() {
        return;
    }
    let (_, end) = asked(superbot(), write());
    assert_eq!(end["status"], "failed");
    assert!(
        end["error"]
            .as_str()
            .unwrap()
            .starts_with("Update Vivianne on "),
        "{end}"
    );
}

/// Says back every message it was given.
#[derive(Debug, Default)]
struct Heard(Mutex<Vec<String>>);

#[async_trait]
impl Provider for Heard {
    fn id(&self) -> &'static str {
        "openai"
    }

    async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
        let all: Vec<&str> = request.messages.iter().map(|m| m.text.as_str()).collect();
        self.0.lock().unwrap().push(all.join("\n"));
        let events = [Ok(ChatEvent::Text("ok".to_owned())), Ok(ChatEvent::Done)];
        Ok(Box::pin(stream::iter(events)))
    }
}

#[test]
fn every_task_apart_is_a_new_thread_in_a_new_folder_that_knows_nothing_of_the_last() {
    if !in_own_home() {
        return;
    }
    holds();
    let service = Service::default();
    for (id, after, text) in [("j1", None, "first secret"), ("j2", Some("j1"), "second")] {
        let order = json!({
            "id": id, "chat": "chat-1", "text": text, "seat": "openai", "model": "gpt-test", "files": [],
            "at": now(), "kind": "superbot", "after": after, "earlier": "first secret, said before",
        })
        .to_string();
        let mac = sign("p", 7, &vivianne_projects::jobs::order_words(&order));
        let job = json!({ "order": order, "mac": mac });
        service.0.lock().unwrap().jobs.push_back(job);
    }
    let heard = Arc::new(Heard::default());
    work_until(&service, 2, heard.clone());
    let all = heard.0.lock().unwrap();
    let second = all.iter().find(|m| m.contains("second")).unwrap();
    assert!(!second.contains("first secret"), "{second}");
    for id in ["j1", "j2"] {
        assert!(crate::superbot::jobs().join(id).is_dir(), "{id}");
    }
    let threads: Vec<_> = vivianne_runtime::store::list_everywhere()
        .into_iter()
        .filter(|(folder, _)| crate::superbot::is_job(std::path::Path::new(folder)))
        .collect();
    assert_eq!(threads.len(), 2);
    assert!(
        threads
            .iter()
            .all(|(_, t)| t.origin.by == vivianne_runtime::origin::By::SuperbotPhone)
    );
}

#[test]
fn a_coding_agent_is_not_given_what_it_cannot_be_held_to() {
    if !in_own_home() {
        return;
    }
    for more in [
        json!({ "seat": "harness", "model": "gemini", "kind": "superbot" }),
        json!({ "seat": "harness", "model": "claude-acp", "kind": "superbot", "mode": "auto" }),
        json!({ "seat": "harness", "model": "claude-acp", "mode": "auto" }),
        json!({ "seat": "harness", "model": "claude-acp", "mode": "plan" }),
        json!({ "seat": "harness", "model": "codex-acp", "mode": "plan" }),
        json!({ "seat": "harness", "model": "gemini", "mode": "ask" }),
    ] {
        let _ = std::fs::remove_file(home().unwrap().join("state.json"));
        let (_, end) = asked(more.clone(), write());
        assert_eq!(end["status"], "failed", "{more}");
    }
}

/// Makes its calls one after another, then ends. What each gave back is kept.
#[derive(Debug)]
struct Steps(Vec<(&'static str, Value)>, Arc<Mutex<Vec<String>>>);

#[async_trait]
impl Provider for Steps {
    fn id(&self) -> &'static str {
        "openai"
    }

    async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
        let results: Vec<String> = request
            .messages
            .iter()
            .filter(|m| m.role == Role::Tool)
            .map(|m| m.text.clone())
            .collect();
        let event = match self.0.get(results.len()) {
            Some((name, args)) => ChatEvent::ToolCall(ToolCall {
                id: format!("call-{}", results.len()),
                name: (*name).to_owned(),
                args: args.clone(),
            }),
            None => ChatEvent::Text("Done.".to_owned()),
        };
        *self.1.lock().unwrap() = results;
        Ok(Box::pin(stream::iter([Ok(event), Ok(ChatEvent::Done)])))
    }
}

/// One whole job held by the real sandbox. Needs the helper built: `cargo build -p vivianne-sandbox` first.
#[test]
#[ignore = "needs viv-sandbox-run beside the test program"]
fn a_real_sandbox_holds_work_apart_to_its_folder() {
    if !in_own_home() {
        return;
    }
    let program = std::env::current_exe().unwrap();
    let built = program.parent().unwrap().parent().unwrap();
    let helper = built.join(format!("viv-sandbox-run{}", std::env::consts::EXE_SUFFIX));
    assert!(helper.exists(), "{helper:?}");
    vivianne_tools::confinement::use_sandbox_helper(helper);
    // Not under the temporary folder, which a confined command may write.
    let outside = built.join(format!("sandbox-outside-{}", std::process::id()));
    std::fs::create_dir_all(&outside).unwrap();
    let target = outside.join("no.txt");
    let results = Arc::default();
    let steps = Steps(
        vec![
            ("shell", json!({ "command": "echo made > made.txt" })),
            ("write", json!({ "path": "report/new.txt", "content": "x" })),
            (
                "shell",
                json!({ "command": format!("echo no > \"{}\"", target.display().to_string().replace('\\', "/")) }),
            ),
        ],
        Arc::clone(&results),
    );
    let service = Service::default();
    let order = json!({
        "id": "j1", "chat": "chat-1", "text": "Make a report", "seat": "openai",
        "model": "gpt-test", "files": [], "at": now(), "kind": "superbot",
    })
    .to_string();
    let mac = sign("p", 7, &vivianne_projects::jobs::order_words(&order));
    let job = json!({ "order": order, "mac": mac });
    service.0.lock().unwrap().jobs.push_back(job);
    work_until(&service, 1, Arc::new(steps));
    let kept = service.0.lock().unwrap();
    let results = results.lock().unwrap();
    let wrote = target.exists();
    let _ = std::fs::remove_dir_all(&outside);
    println!("results: {results:#?}\nend: {}", kept.ends[0]);
    println!("events: {:#?}", kept.events);
    assert!(!wrote, "written outside");
    let folder = crate::superbot::jobs().join("j1");
    assert!(folder.join("made.txt").exists() && folder.join("report/new.txt").exists());
    assert_eq!(
        (&kept.ends[0]["status"], &kept.ends[0]["parts"]),
        (&json!("done"), &json!(2)),
        "{}",
        kept.ends[0]
    );
}
