//! What an order's mode and sort of work hold a job to.

use super::*;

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

#[test]
fn the_superbots_work_has_a_folder_of_its_own_and_asks_before_it_reads_elsewhere() {
    if !in_own_home() {
        return;
    }
    let outside = vivianne_ai::paths::viv_home().unwrap().join("auth.json");
    std::fs::write(&outside, "{}").unwrap();
    let read = Once("read", json!({ "path": outside }));
    let (asks, _) = asked(json!({ "kind": "superbot" }), read);
    assert_eq!(asks.len(), 1, "{asks:?}");
    let folder = crate::superbot::jobs().join("chat-1");
    assert!(crate::superbot::is_job(&folder) && folder.join("out").is_dir());
    let agent =
        crate::chat::setup::build_agent(Arc::new(write()), "m", &folder, Vec::new(), None, None);
    let offered = agent.tool_names();
    assert!(offered.iter().any(|n| n == "read"));
    for gone in [
        "task",
        "spawn_thread",
        "ask_thread",
        "run_code",
        "consult_advisor",
    ] {
        assert!(!offered.iter().any(|n| n == gone), "{gone}");
    }
}

#[test]
fn a_coding_agent_is_not_given_what_it_cannot_be_held_to() {
    if !in_own_home() {
        return;
    }
    for more in [
        json!({ "seat": "harness", "model": "claude-acp", "kind": "superbot" }),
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
