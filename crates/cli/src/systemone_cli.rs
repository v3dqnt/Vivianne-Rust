//! `viv systemone`: a page for trying Laya on every decision Vivianne asks System One to make.
//!
//! It serves `systemone.html` on 127.0.0.1 at a random port, behind a random path, so neither another machine nor a
//! web page in the browser can use it. Each decision's questions come from the code that asks them, so the page always
//! shows what Vivianne really sends. A query is sent to the local Laya exactly as Vivianne sends it; nothing leaves this
//! computer.

use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const PAGE: &str = include_str!("systemone.html");
/// The largest request the page sends.
const MOST_BYTES: usize = 64 * 1024;

/// Every place Vivianne asks System One for a decision, with the questions it sends and example inputs.
fn decisions() -> Value {
    let condition =
        |c: &str| json!({ "type": "noul", "instructions": format!("Is this request about: {c}?") });
    json!([
        {
            "id": "difficulty",
            "title": "How hard is this request?",
            "where": "crates/ai/src/inference/difficulty.rs",
            "what": "Model routing: an easy request can go to a cheaper model, a hard one to the strongest.",
            "questions": vivianne_ai::inference::difficulty::questions(),
            "examples": [
                "thanks, that's perfect",
                "rename the variable usr to user in main.py",
                "add a dark mode toggle to the settings page and remember the choice",
                "build a full multiplayer chess website with accounts, matchmaking and ratings"
            ]
        },
        {
            "id": "profiler",
            "title": "What kind of request is this?",
            "where": "crates/runtime/src/profiler/mod.rs",
            "what": "The profiler: the category picks which tools are hidden and which nudges and checks the agent gets.",
            "questions": vivianne_runtime::profiler::laya_questions(),
            "examples": [
                "the export button crashes with a null pointer, fix it",
                "migrate the backend from Express to Hono",
                "make a 10 slide pitch deck about our Q3 results",
                "email the signed contract to the client and cc finance",
                "post this invoice in Odoo and mark it paid",
                "prove that the sum of the first n odd numbers is n squared"
            ]
        },
        {
            "id": "conditions",
            "title": "Does a request meet a routing rule?",
            "where": "crates/ai/src/inference/routing.rs and difficulty.rs",
            "what": "Your model rules (for example 'anything about the database uses model X'): each condition is one yes/no.",
            "questions": {
                "c0": condition("databases or SQL"),
                "c1": condition("front-end design or CSS"),
                "c2": condition("writing documentation")
            },
            "examples": [
                "the orders query takes 4 seconds, add an index",
                "the hero section looks cramped on phones",
                "write a README for the CLI"
            ]
        }
    ])
}

/// Every category's tool profile: what it hides, and the guidance the agent gets at the start.
fn profiles() -> Value {
    use vivianne_runtime::profiler::{CATEGORIES, Moment, hidden_families, library};
    let lib = library::shared();
    let facts = library::Facts {
        done: &[],
        reply: "",
        tools: &[],
        claimed: false,
        linter: true,
    };
    Value::Array(
        CATEGORIES
            .iter()
            .map(|c| {
                let say = |m: Moment| -> Vec<String> {
                    lib.select(c, m, "", &facts)
                        .into_iter()
                        .take(library::PER_MESSAGE)
                        .map(|e| e.say.clone())
                        .collect()
                };
                json!({
                    "id": c.id,
                    "group": c.group.id(),
                    "hides": hidden_families(c),
                    "start": if c.id == "general" { Vec::new() } else { say(Moment::Start) },
                    "finish": if c.id == "general" { Vec::new() } else { say(Moment::Finish) },
                })
            })
            .collect(),
    )
}

fn moment_name(m: vivianne_runtime::profiler::library::Moment) -> &'static str {
    use vivianne_runtime::profiler::library::Moment;
    match m {
        Moment::Start => "start",
        Moment::Edit => "edit",
        Moment::Fail => "fail",
        Moment::Commit => "commit",
        Moment::Finish => "finish",
    }
}

/// Every nudge and check in the library, with when it can speak, in words.
fn nudge_library() -> Value {
    use vivianne_runtime::profiler::library;
    let lib = library::shared();
    let entries: Vec<Value> = lib
        .entries()
        .iter()
        .map(|e| {
            json!({
                "id": e.id,
                "file": e.file,
                "for": e.for_,
                "on": moment_name(e.on),
                "say": e.say,
                "weight": e.weight,
                "words": e.words,
                "if": e.if_.iter().map(library::Check::describe).collect::<Vec<_>>(),
                "unless": e.unless.iter().map(library::Check::describe).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "entries": entries,
        "problems": lib.problems,
        // The quality checks' one System One question: whether the reply claims the work is done.
        "claims": { "q": { "type": "noul", "instructions": vivianne_runtime::watch::CLAIMS_DONE } },
    })
}

/// What the library says at each moment of a scripted run: the request's category (from the rules, or as given), the
/// calls it made, and its last reply. Every entry that would speak, in the order the agent would get them.
fn simulate(body: &[u8]) -> Value {
    use vivianne_runtime::profiler::{CATEGORIES, by_rules, library};
    let Ok(v) = serde_json::from_slice::<Value>(body) else {
        return json!({ "error": "not JSON" });
    };
    let request = v["request"].as_str().unwrap_or_default();
    let category = v["category"]
        .as_str()
        .and_then(|id| CATEGORIES.iter().find(|c| c.id == id))
        .unwrap_or_else(|| by_rules(request).0);
    let done: Vec<(String, String, bool)> = v["done"]
        .as_array()
        .map(|calls| {
            calls
                .iter()
                .map(|c| {
                    (
                        c["name"].as_str().unwrap_or_default().to_owned(),
                        c["args"].to_string(),
                        c["failed"].as_bool().unwrap_or(false),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let tools: Vec<String> = v["tools"]
        .as_array()
        .map(|t| {
            t.iter()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let facts = library::Facts {
        done: &done,
        reply: v["reply"].as_str().unwrap_or_default(),
        tools: &tools,
        claimed: v["claimed"].as_bool().unwrap_or(false),
        linter: v["linter"].as_bool().unwrap_or(true),
    };
    let lib = library::shared();
    let moments = [
        library::Moment::Start,
        library::Moment::Edit,
        library::Moment::Fail,
        library::Moment::Commit,
        library::Moment::Finish,
    ];
    let at: serde_json::Map<String, Value> = moments
        .into_iter()
        .map(|m| {
            let fired: Vec<Value> = lib
                .select(category, m, request, &facts)
                .into_iter()
                .filter(|e| !e.is_advice())
                .enumerate()
                .map(|(i, e)| json!({ "id": e.id, "say": e.say, "file": e.file, "sent": i < library::PER_MESSAGE }))
                .collect();
            (moment_name(m).to_owned(), Value::Array(fired))
        })
        .collect();
    json!({ "category": category.id, "group": category.group.id(), "at": at, "per_message": library::PER_MESSAGE })
}

fn respond(status: &str, kind: &str, body: &[u8]) -> Vec<u8> {
    let mut out = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .into_bytes();
    out.extend_from_slice(body);
    out
}

fn json_response(v: &Value) -> Vec<u8> {
    respond("200 OK", "application/json", v.to_string().as_bytes())
}

async fn status() -> Value {
    // Never waits on Laya's start: the warm-up holds its start lock while the model loads.
    let installed = vivianne_ai::ai::laya::installed();
    json!({ "installed": installed, "enabled": installed && vivianne_ai::ai::laya::enabled().await })
}

async fn ask(body: &[u8]) -> Value {
    let Ok(req) = serde_json::from_slice::<Value>(body) else {
        return json!({ "error": "the request was not JSON" });
    };
    let text = req["text"].as_str().unwrap_or("");
    if text.trim().is_empty() {
        return json!({ "error": "type something to ask about" });
    }
    if !vivianne_ai::ai::laya::installed() {
        return json!({ "error": "Laya isn't installed. Install it from Settings, then try again." });
    }
    // The first ask after a start loads the model; wait for it here, which an agent never does.
    if !vivianne_ai::ai::laya::ensure_running(Duration::from_secs(180)).await {
        return json!({ "error": "Laya didn't start. It may still be downloading its model; try again in a minute." });
    }
    let started = Instant::now();
    match vivianne_ai::ai::laya::ask(text, req["questions"].clone(), Duration::from_secs(30)).await
    {
        Some(answers) => {
            let (rule, sure) = vivianne_runtime::profiler::by_rules(text);
            json!({ "answers": answers, "ms": started.elapsed().as_millis(), "rules": { "category": rule.id, "confidence": sure } })
        }
        None => {
            json!({ "error": "Laya didn't answer. Check the questions are valid JSON in Laya's format." })
        }
    }
}

async fn serve_one(mut stream: tokio::net::TcpStream, secret: &str) -> std::io::Result<()> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    let head_end = loop {
        let n = tokio::time::timeout(Duration::from_secs(10), stream.read(&mut chunk))
            .await
            .map_err(|_| std::io::ErrorKind::TimedOut)??;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        if buf.len() > MOST_BYTES {
            return stream
                .write_all(&respond("413 Too Large", "text/plain", b"too large"))
                .await;
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut lines = head.lines();
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let (method, path) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let header = |name: &str| {
        head.lines().find_map(|l| {
            l.split_once(':')
                .filter(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.trim().to_owned())
        })
    };
    // Only this machine's own name for the server: a page elsewhere that rebinds a name to 127.0.0.1 is refused.
    if !header("host").is_some_and(|h| h.starts_with("127.0.0.1:")) {
        return stream
            .write_all(&respond("403 Forbidden", "text/plain", b"forbidden"))
            .await;
    }
    let Some(route) = path.strip_prefix(&format!("/{secret}")) else {
        return stream
            .write_all(&respond("404 Not Found", "text/plain", b"not found"))
            .await;
    };
    let length: usize = header("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if length > MOST_BYTES {
        return stream
            .write_all(&respond("413 Too Large", "text/plain", b"too large"))
            .await;
    }
    while buf.len() < head_end + length {
        let n = stream.read(&mut chunk).await?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let body = &buf[head_end..(head_end + length).min(buf.len())];
    let out = match (method, route) {
        ("GET", "/" | "") => respond("200 OK", "text/html; charset=utf-8", PAGE.as_bytes()),
        ("GET", "/decisions") => json_response(&decisions()),
        ("GET", "/profiles") => json_response(&profiles()),
        ("GET", "/library") => json_response(&nudge_library()),
        ("POST", "/simulate")
            if header("content-type").is_some_and(|c| c.starts_with("application/json")) =>
        {
            json_response(&simulate(body))
        }
        ("GET", "/status") => json_response(&status().await),
        // A JSON body is required: a plain form post from another page can't send one.
        ("POST", "/ask")
            if header("content-type").is_some_and(|c| c.starts_with("application/json")) =>
        {
            json_response(&ask(body).await)
        }
        _ => respond("404 Not Found", "text/plain", b"not found"),
    };
    stream.write_all(&out).await
}

/// # Errors
/// The port could not be opened.
pub async fn systemone(args: Vec<String>) -> Result<(), String> {
    if !args.is_empty() {
        return Err("viv systemone takes no arguments".to_owned());
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let secret = uuid::Uuid::new_v4().simple().to_string();
    let url = format!("http://127.0.0.1:{port}/{secret}/");
    println!("System One playground: {url}\nPress Ctrl+C to stop.");
    if vivianne_ai::ai::laya::installed() {
        vivianne_ai::ai::laya::warm();
    } else {
        println!("Laya isn't installed: install it from Settings > Models to get answers.");
    }
    let _ = open::that_detached(&url);
    let secret = std::sync::Arc::new(secret);
    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                vivianne_ai::ai::laya::stop();
                return Ok(());
            }
            accepted = listener.accept() => {
                let Ok((stream, _)) = accepted else { continue };
                let secret = secret.clone();
                tokio::spawn(async move { let _ = serve_one(stream, &secret).await; });
            }
        }
    }
}
