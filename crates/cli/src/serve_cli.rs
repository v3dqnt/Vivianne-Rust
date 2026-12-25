//! `viv serve`: the app's engine with no window.
//!
//! One JSON instruction a line on standard input, one JSON line out for everything that changes:
//! `{"op":"new"}`, `{"op":"send","text":"..","thread":".."}` (no thread: the newest, or a new one),
//! `{"op":"answer","thread":"..","id":"..","allow":true}`, `{"op":"cancel","thread":".."}`.
//!
//! A thread the person did not start is refused whatever it asks to do, but what needs no approval still runs.
//! Schedules are not started: a bot may not run alone until `vivianne_core::unattended` judges its calls.

use std::collections::HashSet;
use std::io::{BufRead, Write};
use std::sync::{Arc, Mutex, PoisonError};

use serde::Deserialize;
use serde_json::{Value, json};
use tokio::runtime::Runtime;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use vivianne_core::Thinking;
use vivianne_host::app::{App, AppUpdate};
use vivianne_host::chat::controller::{Chat, ChatUpdate, Message};
use vivianne_host::chat::items::Item;
use vivianne_host::services;

static TURN_ENDED: std::sync::LazyLock<Arc<tokio::sync::Notify>> =
    std::sync::LazyLock::new(Arc::default);

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Op {
    New,
    Send {
        text: String,
        thread: Option<String>,
    },
    Answer {
        thread: String,
        id: String,
        allow: bool,
    },
    Cancel {
        thread: String,
    },
}

fn say(value: &Value) {
    // A reader that went away must not take down the task that refuses for it.
    let _ = writeln!(std::io::stdout().lock(), "{value}");
}

/// Prints a thread's updates. One nobody started is also kept from doing or asking anything.
fn follow(app: &Arc<App>, id: &str, unwatched: bool) {
    let (Some(chat), Some(updates)) = (app.thread(id), app.take_updates(id)) else {
        return;
    };
    tokio::spawn(forward(chat, updates, unwatched));
}

async fn forward(chat: Arc<Chat>, mut updates: UnboundedReceiver<ChatUpdate>, unwatched: bool) {
    let thread = chat.thread_id();
    while let Some(update) = updates.recv().await {
        say(&json!({"thread": thread, "update": update}));
        if matches!(update, ChatUpdate::Running(false)) {
            TURN_ENDED.notify_one();
        }
        if !unwatched {
            continue;
        }
        match &update {
            ChatUpdate::Appended(Item::Approval {
                id, answer: None, ..
            }) => {
                chat.answer(id, false);
            }
            ChatUpdate::Appended(Item::Question { answer: None, .. }) => chat.cancel(),
            _ => {}
        }
    }
}

fn open(app: &Arc<App>, seen: &Mutex<HashSet<String>>, id: &str, unwatched: bool) {
    if seen
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(id.to_owned())
    {
        follow(app, id, unwatched);
    }
}

/// Does one instruction. `newest` is the thread a `send` without one goes to.
fn run_op(
    app: &Arc<App>,
    seen: &Mutex<HashSet<String>>,
    newest: &mut Option<String>,
    op: Op,
) -> Result<(), String> {
    let thread = |id: &str| {
        app.thread(id)
            .ok_or_else(|| format!("no open thread: {id}"))
    };
    match op {
        Op::New => {
            let id = app.new_thread()?.thread_id();
            open(app, seen, &id, false);
            say(&json!({"opened": id}));
            *newest = Some(id);
        }
        Op::Send { text, thread: to } => {
            let id = match to.or_else(|| newest.clone()) {
                Some(id) => app.open_saved(&id).map(|chat| chat.thread_id())?,
                None => app.new_thread()?.thread_id(),
            };
            open(app, seen, &id, false);
            thread(&id)?.send(Message::words(&text, Thinking::default()));
            *newest = Some(id);
        }
        Op::Answer {
            thread: to,
            id,
            allow,
        } => {
            if !thread(&to)?.answer(&id, allow) {
                return Err(format!("nothing waits for an answer: {id}"));
            }
        }
        Op::Cancel { thread: to } => thread(&to)?.cancel(),
    }
    Ok(())
}

/// Nobody can answer any more: refuses what waits, until every thread has stayed idle for two looks.
async fn settle(app: &Arc<App>, seen: &Mutex<HashSet<String>>) {
    let mut idle = 0;
    while idle < 2 {
        let threads = seen.lock().unwrap_or_else(PoisonError::into_inner).clone();
        idle += 1;
        for chat in threads.iter().filter_map(|id| app.thread(id)) {
            if !chat.is_running() {
                continue;
            }
            idle = 0;
            for item in chat.items() {
                match item {
                    Item::Approval {
                        id, answer: None, ..
                    } => {
                        chat.answer(&id, false);
                    }
                    Item::Question { answer: None, .. } => chat.cancel(),
                    _ => {}
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

/// Ctrl-C, or the `SIGTERM` a container is stopped with.
pub(crate) async fn stopped() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = term.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

/// Fetches and sends, when sync is on; open threads take what changed elsewhere. Run between instructions, never
/// beside one, and given up on rather than holding anything up.
async fn sync_once(app: &Arc<App>) {
    if !vivianne_host::sync::is_on() {
        return;
    }
    let workspace = app.workspace().display().to_string();
    let wait = std::time::Duration::from_secs(5);
    let sync = vivianne_host::sync::sync_now(workspace, Some(app.clone()), false, true);
    match tokio::time::timeout(wait, sync).await {
        Ok(Ok(_)) => {}
        Ok(Err(why)) => say(&json!({"error": format!("sync: {why}")})),
        Err(_) => say(&json!({"error": "sync: the service is too slow; trying again later"})),
    }
}

async fn serve_on(runtime: Arc<Runtime>) -> Result<(), String> {
    let workspace = std::env::current_dir().map_err(|e| e.to_string())?;
    let (tx, mut updates) = unbounded_channel();
    let app = App::new(runtime, workspace, tx)?;
    let seen = Arc::new(Mutex::new(HashSet::new()));
    {
        let (app, seen) = (app.clone(), seen.clone());
        tokio::spawn(async move {
            while let Some(update) = updates.recv().await {
                if let AppUpdate::Opened(id) | AppUpdate::Show(id) = update {
                    open(&app, &seen, &id, true);
                }
            }
        });
    }
    app.connect_agents();
    say(&json!({"ready": true}));

    let (lines_tx, mut lines) = unbounded_channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if lines_tx.send(line).is_err() {
                break;
            }
        }
    });
    let work = async {
        let mut newest = None;
        // Before anything is asked: a thread sent here may be one another device wrote.
        sync_once(&app).await;
        loop {
            let line = tokio::select! {
                line = lines.recv() => line,
                () = TURN_ENDED.notified() => {
                    sync_once(&app).await;
                    continue;
                }
            };
            let Some(line) = line else { break };
            if line.trim().is_empty() {
                continue;
            }
            let op = serde_json::from_str::<Op>(&line).map_err(|e| e.to_string());
            // Another device may have gone on with it since.
            if matches!(op, Ok(Op::Send { .. })) {
                sync_once(&app).await;
            }
            let done = op.and_then(|op| run_op(&app, &seen, &mut newest, op));
            if let Err(why) = done {
                say(&json!({"error": why}));
            }
        }
        // Piped input closes at once: let what was sent finish.
        settle(&app, &seen).await;
    };
    tokio::select! {
        () = work => {}
        () = stopped() => {}
    }
    sync_once(&app).await;
    Ok(())
}

/// Runs on a runtime of its own, as the desktop app does: the engine blocks on it while starting.
pub(crate) fn serve(args: &[String]) -> Result<(), String> {
    if !args.is_empty() {
        return Err("usage: viv serve".to_owned());
    }
    std::thread::spawn(|| {
        let runtime = Arc::new(Runtime::new().map_err(|e| e.to_string())?);
        services::init_headless(&runtime);
        let served = runtime.block_on(serve_on(runtime.clone()));
        runtime.block_on(services::shutdown());
        served
    })
    .join()
    .map_err(|_| "the engine stopped unexpectedly".to_owned())?
}
