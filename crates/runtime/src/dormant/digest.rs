//! What is kept of a thread that has gone quiet: a context file. Everything a person or a model needs to pick the
//! work up again is here, and nothing else: no tool results, no file contents.
//!
//! The mechanical part (folders, files, commands, tools, failures) is read from the tool calls and needs no model, so
//! it is always there and can be tested. The prose part (summary, what was finished, what is still planned, what was
//! decided) is written by a model from a masked excerpt, and a thread is still archived if that fails.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use vivianne_core::{Message, Role};

use crate::store::SavedThread;

/// Text with secrets and personal details hidden: the usual key masking, then the same scrubber the training records
/// go through (addresses, numbers, cards, names in git settings, home folders).
fn mask(text: &str) -> String {
    crate::hivemind::scrub::scrub(&crate::secrets::mask(text), "").0
}

/// Ends the message of a shrunk thread, where a person does not see it.
pub const MARK: &str = "<!-- viv-archived-thread -->";
const LIST: usize = 40;
const SAMPLES: usize = 4;
const TEXT: usize = 600;
const ITEM: usize = 240;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counted {
    pub name: String,
    pub count: u32,
}

/// The context file of one thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Digest {
    pub v: u8,
    pub id: String,
    /// The thread's name, which stays what it was.
    pub title: String,
    pub workspace: String,
    pub provider: String,
    pub model: String,
    /// Seconds since 1970: the first message, and the last time the thread was touched.
    pub first_at: u64,
    pub last_at: u64,
    pub turns: usize,
    pub messages: usize,
    pub asked: String,
    pub last_asked: String,
    /// Folders the work was in, relative to the project folder where it can be told.
    pub directories: Vec<String>,
    pub edited: Vec<Counted>,
    pub read: Vec<Counted>,
    pub commands: Vec<Counted>,
    pub tools: Vec<Counted>,
    pub failures: u32,
    pub failure_samples: Vec<String>,
    pub summary: String,
    pub completed: Vec<String>,
    /// Plans and next steps that were still open.
    pub open: Vec<String>,
    pub decisions: Vec<String>,
    /// Whether the prose part was written by a model (otherwise it is the first request, as it was asked).
    pub written_by_model: bool,
}

fn clip(text: &str, max: usize) -> String {
    let one: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= max {
        one
    } else {
        let mut cut: String = one.chars().take(max.saturating_sub(1)).collect();
        cut.push('…');
        cut
    }
}

fn top(counts: BTreeMap<String, u32>) -> Vec<Counted> {
    let mut all: Vec<Counted> = counts
        .into_iter()
        .map(|(name, count)| Counted { name, count })
        .collect();
    all.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    all.truncate(LIST);
    all
}

/// A path as the digest keeps it: inside the project folder it is relative to it, and a path outside keeps only its
/// last two parts, so a home folder's name is not carried along.
fn tidy(path: &str, workspace: &str) -> String {
    let path = path.replace('\\', "/");
    let root = workspace.replace('\\', "/");
    if let Some(rest) = path.strip_prefix(root.trim_end_matches('/')) {
        return rest.trim_start_matches('/').to_owned();
    }
    if path.starts_with('/') || path.chars().nth(1) == Some(':') {
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        let from = parts.len().saturating_sub(2);
        return format!(".../{}", parts[from..].join("/"));
    }
    path
}

fn folder(path: &str) -> String {
    match path.rsplit_once('/') {
        Some((dir, _)) if !dir.is_empty() => dir.to_owned(),
        _ => ".".to_owned(),
    }
}

fn first_word(command: &str) -> String {
    let mut words = command.split_whitespace();
    let first = words.next().unwrap_or_default();
    match words.next() {
        Some(second) if !second.starts_with('-') && first.len() <= 6 => format!("{first} {second}"),
        _ => first.to_owned(),
    }
}

fn path_arg(args: &Value) -> Option<&str> {
    ["path", "file_path", "file"]
        .iter()
        .find_map(|k| args.get(*k).and_then(Value::as_str))
}

/// Whether a message is something the person typed (and not the app's own addition).
fn typed(m: &Message) -> bool {
    m.role == Role::User && m.context.is_none() && !m.text.trim().is_empty()
}

/// The mechanical part of the context file, read from the thread. The prose part is left as the first request.
#[must_use]
pub fn build(thread: &SavedThread) -> Digest {
    let (mut dirs, mut edited, mut read, mut commands, mut tools) = (
        BTreeMap::new(),
        BTreeMap::new(),
        BTreeMap::new(),
        BTreeMap::new(),
        BTreeMap::new(),
    );
    let (mut failures, mut samples) = (0_u32, Vec::new());
    for message in &thread.history {
        for call in &message.tool_calls {
            *tools.entry(call.name.clone()).or_insert(0_u32) += 1;
            if let Some(path) = path_arg(&call.args).map(|p| tidy(p, &thread.workspace)) {
                *dirs.entry(folder(&path)).or_insert(0_u32) += 1;
                match call.name.as_str() {
                    "write" | "edit" | "apply_patch" => *edited.entry(path).or_insert(0_u32) += 1,
                    "read" => *read.entry(path).or_insert(0_u32) += 1,
                    _ => {}
                }
            }
            if call.name == "shell"
                && let Some(command) = call.args.get("command").and_then(Value::as_str)
            {
                *commands.entry(first_word(command)).or_insert(0_u32) += 1;
            }
        }
        if message.role == Role::Tool && message.text.trim_start().starts_with("Error:") {
            failures += 1;
            if samples.len() < SAMPLES {
                samples.push(clip(&mask(&message.text), ITEM));
            }
        }
    }
    let typed_messages: Vec<&Message> = thread.history.iter().filter(|m| typed(m)).collect();
    let asked = typed_messages
        .first()
        .map(|m| clip(&mask(&m.text), TEXT))
        .unwrap_or_default();
    let last_asked = typed_messages
        .last()
        .map(|m| clip(&mask(&m.text), TEXT))
        .unwrap_or_default();
    let first_at = thread
        .history
        .iter()
        .find_map(|m| m.at)
        .map_or(thread.updated_at, |ms| ms / 1000);
    Digest {
        v: 1,
        id: thread.id.clone(),
        title: thread.title.clone(),
        workspace: thread.workspace.clone(),
        provider: thread.provider.clone(),
        model: thread.model.clone(),
        first_at,
        last_at: thread.updated_at,
        turns: typed_messages.len(),
        messages: thread.history.len(),
        summary: asked.clone(),
        asked,
        last_asked,
        directories: top(dirs).into_iter().map(|c| c.name).collect(),
        edited: top(edited),
        read: top(read),
        commands: top(commands),
        tools: top(tools),
        failures,
        failure_samples: samples,
        completed: Vec::new(),
        open: Vec::new(),
        decisions: Vec::new(),
        written_by_model: false,
    }
}

/// What the model is told when it writes the prose part.
pub const SUMMARY_PROMPT: &str = "You write the context file for a conversation between a person and a coding \
agent that has gone quiet. You get the conversation's requests and the agent's replies, shortened, and facts read from \
its tool calls. Reply with one JSON object and nothing else: {\"summary\": \"two to four sentences on what was asked \
and what was done\", \"completed\": [\"finished tasks\"], \"open\": [\"plans or next steps still open\"], \
\"decisions\": [\"choices made and why\"]}. At most eight short items in a list. Say only what the conversation says. \
Never write a secret, a password, a key, an address, a name of a person or a card or account number; leave it out.";

/// The conversation shortened for the model, secrets hidden: what was asked and what the agent said, never a tool's
/// output, within `max` characters (the start and the end are kept when it is longer).
#[must_use]
pub fn excerpt(thread: &SavedThread, max: usize) -> String {
    let mut lines = Vec::new();
    for message in &thread.history {
        let who = match message.role {
            Role::User if message.context.is_none() => "person",
            Role::Assistant => "agent",
            _ => continue,
        };
        if message.text.trim().is_empty() {
            continue;
        }
        lines.push(format!("{who}: {}", clip(&mask(&message.text), 700)));
    }
    let all = lines.join("\n");
    if all.chars().count() <= max {
        return all;
    }
    let head: String = all.chars().take(max / 2).collect();
    let tail: String = all.chars().skip(all.chars().count() - max / 2).collect();
    format!("{head}\n[...]\n{tail}")
}

/// The facts as text for the model that writes the prose.
#[must_use]
pub fn facts(digest: &Digest) -> String {
    let names = |list: &[Counted]| {
        list.iter()
            .take(12)
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "Folders: {}\nFiles edited: {}\nCommands: {}\nFailed tool calls: {}",
        digest
            .directories
            .iter()
            .take(12)
            .cloned()
            .collect::<Vec<_>>()
            .join(", "),
        names(&digest.edited),
        names(&digest.commands),
        digest.failures,
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Prose {
    summary: String,
    #[serde(default)]
    completed: Vec<String>,
    #[serde(default)]
    open: Vec<String>,
    #[serde(default)]
    decisions: Vec<String>,
}

/// Puts the model's reply into the digest, masked and cut to size. A reply that is not exactly the object asked for
/// changes nothing.
///
/// # Errors
/// Why the reply was not used.
pub fn apply_reply(digest: &mut Digest, reply: &str) -> Result<(), String> {
    let text = reply.trim();
    let text = text
        .strip_prefix("```json")
        .or_else(|| text.strip_prefix("```"))
        .unwrap_or(text);
    let text = text.strip_suffix("```").unwrap_or(text).trim();
    let prose: Prose = serde_json::from_str(text)
        .map_err(|e| format!("the summary is not what was asked: {e}"))?;
    if prose.summary.trim().is_empty() {
        return Err("the summary is empty".to_owned());
    }
    let items = |list: Vec<String>| -> Vec<String> {
        list.into_iter()
            .map(|s| clip(&mask(&s), ITEM))
            .filter(|s| !s.is_empty())
            .take(8)
            .collect()
    };
    digest.summary = clip(&mask(&prose.summary), TEXT);
    digest.completed = items(prose.completed);
    digest.open = items(prose.open);
    digest.decisions = items(prose.decisions);
    digest.written_by_model = true;
    Ok(())
}

/// The context file as text, for the model that reopens the thread and for a person reading it.
#[must_use]
#[allow(clippy::format_push_string)]
pub fn render(digest: &Digest) -> String {
    let list = |title: &str, items: &[String]| -> String {
        if items.is_empty() {
            String::new()
        } else {
            format!(
                "\n{title}:\n{}",
                items
                    .iter()
                    .map(|i| format!("- {i}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        }
    };
    let counted = |c: &[Counted]| {
        c.iter()
            .map(|c| {
                if c.count > 1 {
                    format!("{} (x{})", c.name, c.count)
                } else {
                    c.name.clone()
                }
            })
            .collect::<Vec<_>>()
    };
    let mut out = format!(
        "**Archived conversation.** It went quiet and was shrunk to this context file. Its messages and tool results are \
gone; what follows is what is known. Use it to pick the work up again, and check the files before relying on them.\n\n\
Name: {}\nProject folder: {}\nModel: {}/{}\nTurns: {}\nFirst request: {}\nLast request: {}\n\nSummary: {}",
        digest.title,
        digest.workspace,
        digest.provider,
        digest.model,
        digest.turns,
        digest.asked,
        digest.last_asked,
        digest.summary
    );
    out.push_str(&list("Done", &digest.completed));
    out.push_str(&list("Still open", &digest.open));
    out.push_str(&list("Decisions", &digest.decisions));
    out.push_str(&list("Folders worked in", &digest.directories));
    out.push_str(&list("Files edited", &counted(&digest.edited)));
    out.push_str(&list(
        "Files read",
        &counted(&digest.read.iter().take(15).cloned().collect::<Vec<_>>()),
    ));
    out.push_str(&list("Commands run", &counted(&digest.commands)));
    if digest.failures > 0 {
        out.push_str(&format!("\nTool calls that failed: {}", digest.failures));
        out.push_str(&list("Examples", &digest.failure_samples));
    }
    out.push('\n');
    out.push_str(MARK);
    out
}
