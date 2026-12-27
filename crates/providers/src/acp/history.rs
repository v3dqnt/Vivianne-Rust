//! An agent's own earlier sessions: listing them, and reading one back to bring it into Vivianne.

use std::collections::HashSet;
use std::sync::PoisonError;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::sync::mpsc;
use vivianne_core::{Message, Role, ToolCall};

use super::conn::{Conn, Incoming};

const TIMEOUT: Duration = Duration::from_mins(2);
/// A listing is paged by the agent; this many pages is more than anyone picks from.
const PAGES: usize = 10;

/// One session the agent remembers.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSession {
    pub id: String,
    pub title: String,
    pub cwd: String,
    /// As the agent wrote it (usually an ISO 8601 time); empty when it did not say.
    pub updated_at: String,
}

fn can_list(conn: &Conn) -> bool {
    if conn.speaks_v2() {
        conn.flag("/capabilities/session")
    } else {
        conn.flag("/agentCapabilities/sessionCapabilities/list")
    }
}

/// Whether a session's folder is the project's. Agents that do not say are believed to have filtered.
pub(super) fn same_folder(theirs: &str, ours: &str) -> bool {
    let plain = |path: &str| path.replace('\\', "/").trim_end_matches('/').to_lowercase();
    theirs.is_empty() || plain(theirs) == plain(ours)
}

fn can_load(conn: &Conn) -> bool {
    if conn.speaks_v2() {
        conn.flag("/capabilities/session")
    } else {
        conn.flag("/agentCapabilities/loadSession")
    }
}

/// The agent's sessions in `cwd`; all of them when it is empty (the protocol's `cwd` is only a filter).
pub(super) async fn list(conn: &Conn, cwd: &str) -> Result<Vec<AgentSession>, String> {
    if !can_list(conn) {
        return Err("this agent cannot list its earlier sessions".to_owned());
    }
    // A list nothing can be imported from would only mislead.
    if !can_load(conn) {
        return Err(
            "this agent cannot replay an earlier session, so none can be imported".to_owned(),
        );
    }
    let mut found = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..PAGES {
        let mut params = json!({});
        if !cwd.is_empty() {
            params["cwd"] = json!(cwd);
        }
        if let Some(cursor) = &cursor {
            params["cursor"] = json!(cursor);
        }
        let page = conn
            .request("session/list", params, Some(TIMEOUT))
            .await
            .map_err(|e| e.message)?;
        for one in page["sessions"].as_array().into_iter().flatten() {
            let text = |key: &str| one[key].as_str().unwrap_or_default().to_owned();
            let id = text("sessionId");
            if !id.is_empty() {
                found.push(AgentSession {
                    id,
                    title: text("title"),
                    cwd: text("cwd"),
                    updated_at: text("updatedAt"),
                });
            }
        }
        cursor = page["nextCursor"].as_str().map(str::to_owned);
        if cursor.is_none() {
            break;
        }
    }
    Ok(found)
}

/// The words of an update: a chunk has one block, a v2 whole message a list of them.
fn words(update: &Value) -> Option<String> {
    let content = &update["content"];
    match content.as_array() {
        Some(blocks) => Some(
            blocks
                .iter()
                .filter_map(|b| b["text"].as_str())
                .collect::<String>(),
        ),
        None => content["text"].as_str().map(str::to_owned),
    }
    .filter(|text| !text.is_empty())
}

/// Adds one replayed update to the conversation: words join the message of the same speaker, and a tool call is
/// kept as a call with an empty result, so the thread draws it as a tool row (its inputs and outputs stay with the
/// agent). v2 tells of a call several times over, so each is noted once.
fn add(history: &mut Vec<Message>, calls: &mut HashSet<String>, update: &Value) {
    let (role, piece) = match update["sessionUpdate"].as_str().unwrap_or_default() {
        "user_message_chunk" | "user_message" => (Role::User, words(update)),
        "agent_message_chunk" | "agent_message" => (Role::Assistant, words(update)),
        "tool_call" | "tool_call_update" => {
            let id = update["toolCallId"].as_str().unwrap_or_default();
            if let Some(title) = update["title"].as_str()
                && calls.insert(id.to_owned())
            {
                called(history, id, title);
            }
            return;
        }
        _ => return,
    };
    let Some(piece) = piece else { return };
    match history.last_mut() {
        Some(last) if last.role == role => last.text.push_str(&piece),
        _ => history.push(Message::new(role, piece)),
    }
}

fn called(history: &mut Vec<Message>, id: &str, title: &str) {
    let mut message = Message::new(Role::Assistant, "");
    message.tool_calls.push(ToolCall {
        id: id.to_owned(),
        name: title.to_owned(),
        args: json!({}),
    });
    history.push(message);
    history.push(Message::tool_result(id, ""));
}

/// Loads session `id` and returns what the agent replays of it.
pub(super) async fn load(conn: &Conn, id: &str, cwd: &str) -> Result<Vec<Message>, String> {
    if !can_load(conn) {
        return Err("this agent cannot replay an earlier session".to_owned());
    }
    let (send, mut updates) = mpsc::unbounded_channel();
    *conn.sink.lock().unwrap_or_else(PoisonError::into_inner) = Some(send);
    let mut params = json!({ "sessionId": id, "cwd": cwd, "mcpServers": [] });
    // v2 has no `session/load`: it resumes, and replays only when asked to.
    let method = if conn.speaks_v2() {
        params["replayFrom"] = json!({ "type": "start" });
        "session/resume"
    } else {
        "session/load"
    };
    let answered = conn.request(method, params, Some(TIMEOUT)).await;
    *conn.sink.lock().unwrap_or_else(PoisonError::into_inner) = None;
    answered.map_err(|e| e.message)?;
    // The replay is sent before the answer, so all of it is waiting here.
    let mut history = Vec::new();
    let mut calls = HashSet::new();
    while let Ok(incoming) = updates.try_recv() {
        if let Incoming::Update(params) = incoming {
            add(&mut history, &mut calls, &params["update"]);
        }
    }
    if history.is_empty() {
        return Err("the agent replayed nothing for that session".to_owned());
    }
    Ok(history)
}

#[cfg(test)]
mod tests {
    use super::super::conn::testing::{harness, peer};
    use super::*;

    async fn start(caps: Value) -> (std::sync::Arc<Conn>, super::super::conn::testing::Peer) {
        let (conn, mut agent) = peer("mock");
        let asked = tokio::spawn({
            let conn = conn.clone();
            async move { super::super::conn::handshake(&conn, &harness("a")).await }
        });
        agent.hello_version(1, caps, json!([])).await;
        assert!(asked.await.is_ok_and(|r| r.is_ok()));
        (conn, agent)
    }

    #[tokio::test]
    async fn sessions_are_listed_across_pages_and_an_agent_that_cannot_list_says_so() {
        let (conn, mut agent) =
            start(json!({"loadSession": true, "sessionCapabilities": {"list": {}}})).await;
        let listed = tokio::spawn({
            let conn = conn.clone();
            async move { list(&conn, "/p").await }
        });
        let first = agent.recv().await;
        assert_eq!(first["method"], "session/list");
        agent
            .answer(&first["id"], json!({"sessions": [{"sessionId": "s1", "title": "Fix it", "cwd": "/p"}], "nextCursor": "c"}))
            .await;
        let second = agent.recv().await;
        assert_eq!(second["params"]["cursor"], "c");
        agent
            .answer(&second["id"], json!({"sessions": [{"sessionId": "s2"}]}))
            .await;
        let found = listed.await.unwrap_or(Ok(Vec::new())).unwrap_or_default();
        assert_eq!(
            found.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            ["s1", "s2"]
        );

        // With no folder, none is named: the agent lists every one.
        let (conn, mut agent) =
            start(json!({"loadSession": true, "sessionCapabilities": {"list": {}}})).await;
        let listed = tokio::spawn({
            let conn = conn.clone();
            async move { list(&conn, "").await }
        });
        let asked = agent.recv().await;
        assert!(asked["params"].get("cwd").is_none());
        agent.answer(&asked["id"], json!({"sessions": []})).await;
        assert!(listed.await.is_ok_and(|r| r.is_ok()));

        let (conn, _agent) = start(json!({})).await;
        assert!(
            list(&conn, "/p")
                .await
                .is_err_and(|e| e.contains("cannot list"))
        );
    }

    /// Asks the agents set up on this computer, so it is run by hand: `cargo test -p vivianne-providers
    /// against_installed_agents -- --ignored --nocapture`. Neither call reaches a model.
    #[tokio::test]
    #[ignore = "needs installed agents"]
    #[allow(clippy::semicolon_if_nothing_returned)]
    async fn against_installed_agents() {
        let cwd = std::env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let folder = std::env::var("VIV_PROBE_CWD").unwrap_or(cwd);
        for agent in super::super::registry::harnesses()
            .await
            .into_iter()
            .filter(|h| h.ready)
        {
            let conn = match super::super::conn::spawn(&agent, &folder).await {
                Ok(conn) => conn,
                Err(why) => {
                    println!("{}: did not start: {why}", agent.id);
                    continue;
                }
            };
            match list(&conn, &folder).await {
                Ok(found) => {
                    println!("{}: {} sessions", agent.id, found.len());
                    if let Some(first) = found.first() {
                        match load(&conn, &first.id, &folder).await {
                            Ok(history) => {
                                println!("{}: loaded {} messages", agent.id, history.len())
                            }
                            Err(why) => println!("{}: load failed: {why}", agent.id),
                        }
                    }
                }
                Err(why) => println!("{}: {why}", agent.id),
            }
        }
    }

    #[test]
    fn a_session_belongs_to_a_project_whichever_way_the_slashes_go() {
        assert!(same_folder("C:\\Work\\App\\", "c:/work/app") && same_folder("", "/p"));
        assert!(!same_folder("/p/other", "/p"));
    }

    #[tokio::test]
    async fn a_v2_agent_replays_through_resume() {
        let (conn, mut agent) = peer("mock");
        let asked = tokio::spawn({
            let conn = conn.clone();
            async move { super::super::conn::handshake(&conn, &harness("a")).await }
        });
        agent
            .hello_version(2, json!({"session": {}}), json!([]))
            .await;
        assert!(asked.await.is_ok_and(|r| r.is_ok()));
        let loaded = tokio::spawn({
            let conn = conn.clone();
            async move { load(&conn, "s1", "/p").await }
        });
        let asked = agent.recv().await;
        assert_eq!(
            (
                asked["method"].as_str(),
                asked["params"]["replayFrom"]["type"].as_str()
            ),
            (Some("session/resume"), Some("start"))
        );
        agent.update("s1", json!({"sessionUpdate": "user_message", "content": [{"type": "text", "text": "hi"}]})).await;
        for _ in 0..2 {
            agent.update("s1", json!({"sessionUpdate": "tool_call_update", "toolCallId": "t", "title": "Read"})).await;
        }
        agent.answer(&asked["id"], json!({})).await;
        let history = loaded.await.unwrap_or(Ok(Vec::new())).unwrap_or_default();
        assert_eq!(
            history.iter().map(|m| m.text.as_str()).collect::<Vec<_>>(),
            ["hi", "", ""]
        );
        assert_eq!(history[1].tool_calls[0].name, "Read");
    }

    #[tokio::test]
    async fn a_loaded_session_becomes_messages_in_order() {
        let (conn, mut agent) = start(json!({"loadSession": true})).await;
        let loaded = tokio::spawn({
            let conn = conn.clone();
            async move { load(&conn, "s1", "/p").await }
        });
        let asked = agent.recv().await;
        assert_eq!(asked["method"], "session/load");
        for (kind, text) in [
            ("user_message_chunk", "add a "),
            ("user_message_chunk", "test"),
            ("agent_message_chunk", "Done."),
        ] {
            agent
                .update(
                    "s1",
                    json!({"sessionUpdate": kind, "content": {"text": text}}),
                )
                .await;
        }
        agent
            .update(
                "s1",
                json!({"sessionUpdate": "tool_call", "title": "Run tests"}),
            )
            .await;
        agent.answer(&asked["id"], json!({})).await;
        let history = loaded.await.unwrap_or(Ok(Vec::new())).unwrap_or_default();
        assert_eq!(history.len(), 4);
        assert_eq!(
            (history[0].role, history[0].text.as_str()),
            (Role::User, "add a test")
        );
        assert_eq!(history[1].text, "Done.");
        assert_eq!(history[2].tool_calls[0].name, "Run tests");
    }
}
