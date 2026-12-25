//! Plays conversations through a real chat with a coding agent, with memory on. See `README.md`.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::pedantic)] // a tool run by hand

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::runtime::Runtime;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use vivianne_core::Thinking;
use vivianne_host::chat::controller::{Chat, ChatUpdate, Message};
use vivianne_host::chat::items::Item;
use vivianne_host::chat::models::ModelChoice;
use vivianne_host::chat::setup::new_session;
use vivianne_host::services;
use vivianne_providers::acp::{PROVIDER, current_model_id};

const TURN: Duration = Duration::from_secs(240);

struct Talk {
    chat: Arc<Chat>,
    updates: UnboundedReceiver<ChatUpdate>,
}

fn begin(runtime: &Arc<Runtime>, folder: PathBuf, agent: &str, model: &str) -> Talk {
    // The app's own way to begin: the offline provider, until the agent is picked.
    let (session, selection) = new_session(runtime, &folder).expect("VIV_DEMO=1");
    let (tx, updates) = unbounded_channel();
    let chat = Chat::new(session, selection, folder, tx);
    // To see that the conversations play, without a model.
    if agent == "demo" {
        return Talk { chat, updates };
    }
    let choice = ModelChoice::new(PROVIDER, agent, agent);
    chat.set_models(vec![choice]);
    chat.select_model_with(PROVIDER, agent, Some(model));
    let since = Instant::now();
    while chat.model().1 != agent {
        assert!(since.elapsed() < TURN, "{:?}", chat.items());
        std::thread::sleep(Duration::from_millis(50));
    }
    Talk { chat, updates }
}

/// Sends the words and waits for the reply. Vivianne's own tools are allowed when asked for, and nothing else is.
fn say(talk: &mut Talk, words: &str) -> Vec<Value> {
    let before = talk.chat.items().len();
    talk.chat
        .send_typed(Message::words(words, Thinking::default()));
    let until = Instant::now() + TURN;
    let mut asked = Vec::new();
    loop {
        match talk.updates.try_recv() {
            Ok(ChatUpdate::Running(false)) => break,
            Ok(ChatUpdate::Appended(Item::Approval { id, title, .. })) => {
                let ours = title.contains("vivianne");
                asked.push(json!({ "asked": title, "allowed": ours }));
                talk.chat.answer(&id, ours);
            }
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
        if Instant::now() > until {
            talk.chat.cancel();
            asked.push(json!({ "stopped": "it took too long" }));
            break;
        }
    }
    let items = talk.chat.items();
    let mut out: Vec<Value> = items[before..]
        .iter()
        .filter_map(|item| match item {
            Item::Assistant(text) => Some(json!({ "said": text })),
            Item::Tool(tool) => Some(
                json!({ "tool": tool.name, "args": tool.args, "output": tool.output, "error": tool.is_error }),
            ),
            Item::Alert(_, text) => Some(json!({ "alert": text })),
            _ => None,
        })
        .collect();
    out.extend(asked);
    out
}

fn main() {
    let mut args = std::env::args().skip(1);
    let talks: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(args.next().unwrap()).unwrap()).unwrap();
    let (agent, model) = (args.next().unwrap(), args.next().unwrap());
    let home = PathBuf::from(std::env::var_os("VIV_HOME").expect("a VIV_HOME of its own"));
    let runtime = Arc::new(Runtime::new().unwrap());
    services::init(&runtime);
    let _entered = runtime.enter();
    for talk in &talks {
        let name = talk["name"].as_str().unwrap();
        runtime
            .block_on(vivianne_memory::purge(vivianne_memory::USER_ROOT))
            .unwrap();
        let mut current: Option<Talk> = None;
        let mut folders: Vec<String> = Vec::new();
        for step in talk["steps"].as_array().unwrap() {
            let folder = home
                .join("projects-of-talks")
                .join(name)
                .join(step["in"].as_str().unwrap());
            std::fs::create_dir_all(&folder).unwrap();
            let root = folder.display().to_string();
            for (file, text) in step["files"].as_object().into_iter().flatten() {
                std::fs::write(folder.join(file), text.as_str().unwrap()).unwrap();
            }
            if !folders.contains(&root) {
                runtime.block_on(vivianne_memory::enable(&root)).unwrap();
                folders.push(root);
            }
            if step["same"] != true {
                current = Some(begin(&runtime, folder, &agent, &model));
            }
            let on = current.as_mut().expect("the first step begins one");
            let words = step["say"].as_str().unwrap();
            let started = Instant::now();
            let happened = say(on, words);
            let info = services::get()
                .unwrap()
                .acp
                .session_info(&on.chat.thread_id(), &agent);
            println!(
                "{}",
                json!({
                    "talk": name, "in": step["in"], "say": words, "same": step["same"] == true,
                    "seconds": started.elapsed().as_secs(), "happened": happened,
                    "model": info.as_ref().and_then(current_model_id),
                })
            );
        }
        let mut held = Vec::new();
        for root in &folders {
            for line in runtime.block_on(vivianne_memory::search::search(root, "")) {
                if !held.contains(&line) {
                    held.push(line);
                }
            }
        }
        let held: Vec<Value> = held
            .iter()
            .map(|l| json!({ "from": l.from, "text": l.text }))
            .collect();
        println!("{}", json!({ "talk": name, "held": held }));
        services::get().unwrap().acp.reset();
    }
    runtime.block_on(services::shutdown());
}
