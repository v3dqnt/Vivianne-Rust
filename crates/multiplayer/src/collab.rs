//! Working together on a project: what each agent did, what each side spent, and keeping the code in step.
//!
//! **Activity, cheap by construction.** Each finished run is boiled down to one [`ActivityEntry`]: the request, the
//! files it touched, the commands it ran and whether they passed, the one-line outcome and the commit: a few hundred
//! bytes, never a transcript. That is what crosses the wire. The partner's entries reach the other agent as a short
//! `<pair_activity>` message added to its conversation right before its next run, only when there is something new.
//! Not in the system prompt: that sits in front of the whole cached prefix, so changing it would re-bill the
//! conversation on every turn.
//!
//! **Code.** After each run the folder is committed. With a shared git remote, it pulls (rebasing) and pushes. With
//! none, the new commits go to the partner as a git bundle over the same encrypted connection and are merged into
//! their copy before their next run. A merge that conflicts is aborted, never left half done, and reported.
//!
//! Everything a partner sends is untrusted: it ends up in this agent's context, so it is bounded and defanged
//! before it is stored.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use vivianne_core::{Message, Role};

use crate::protocol::DayUsage;

mod repo;
pub use repo::*;

/// Newest entries shown to the agent in one `<pair_activity>` block, and its character budget (about 400 tokens).
const INJECT_MAX_ENTRIES: usize = 8;
const INJECT_MAX_CHARS: usize = 1600;
const MAX_STORED_ENTRIES: usize = 300;
/// A bundle has to fit one wire frame (4 MB) after base64 (a third more).
pub const MAX_BUNDLE_BYTES: usize = 2_900_000;
const MAX_PEER_USAGE_DAYS: usize = 400;

pub const PAIR_ACTIVITY_TAG: &str = "<pair_activity";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileTouch {
    pub path: String,
    /// `created`, `edited` or `deleted`.
    pub op: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandRun {
    pub command: String,
    pub ok: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEntry {
    pub id: String,
    pub at: u64,
    pub author: String,
    pub request: String,
    #[serde(default)]
    pub outcome: String,
    #[serde(default)]
    pub files: Vec<FileTouch>,
    #[serde(default)]
    pub commands: Vec<CommandRun>,
    /// Other tools used, by name and count ("`web_search` ×2").
    #[serde(default)]
    pub other: Vec<String>,
    #[serde(default)]
    pub commit: Option<String>,
}

/// A problem with syncing, for the user and for the agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncNote {
    pub at: u64,
    pub text: String,
    #[serde(default)]
    pub shown_to_agent: bool,
}

/// Everything kept about one paired project.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Store {
    #[serde(default)]
    pub peer_activity: Vec<ActivityEntry>,
    #[serde(default)]
    pub my_activity: Vec<ActivityEntry>,
    /// Ids of my entries not yet delivered (the partner was offline).
    #[serde(default)]
    pub unsent: Vec<String>,
    /// Newest partner entry already shown to my agent.
    #[serde(default)]
    pub seen_upto: u64,
    #[serde(default)]
    pub peer_usage: BTreeMap<String, DayUsage>,
    /// The partner's last reported HEAD: the base for the next bundle.
    #[serde(default)]
    pub peer_head: Option<String>,
    /// A bundle from the partner is fetched but not merged yet.
    #[serde(default)]
    pub pending_merge: bool,
    /// The partner commit (`refs/viv/partner`) the person looked at and allowed, though it touches files that run code.
    #[serde(default)]
    pub approved_merge: Option<String>,
    /// The partner's latest commits wait for the person: they touch files that run code.
    #[serde(default)]
    pub held_merge: bool,
    #[serde(default)]
    pub notes: Vec<SyncNote>,
    #[serde(default)]
    pub last_sync: Option<String>,
}

pub use vivianne_ai::ai::utils::now_ms;

// ── Store ─────────────────────────────────────────────────────────────────────────────────────────────────────

fn store_file(project_id: &str) -> PathBuf {
    let safe: String = project_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    vivianne_ai::paths::viv_home_path(&["agent", "multiplayer", &format!("{safe}.json")])
}

static STORE_LOCK: Mutex<()> = Mutex::new(());

/// Reads one project's store, lets `f` change it, writes it back, under one lock.
pub fn with_store<R>(project_id: &str, f: impl FnOnce(&mut Store) -> R) -> R {
    with_store_at(&store_file(project_id), f)
}

fn with_store_at<R>(path: &Path, f: impl FnOnce(&mut Store) -> R) -> R {
    let _one_at_a_time = STORE_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let mut store: Store = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let result = f(&mut store);
    let _ = vivianne_ai::paths::write_json_atomic(path, &store);
    result
}

/// What is kept about a project, for showing.
#[must_use]
pub fn read(project_id: &str) -> Store {
    std::fs::read_to_string(store_file(project_id))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub(crate) fn bounded(entries: &mut Vec<ActivityEntry>) {
    if entries.len() > MAX_STORED_ENTRIES {
        let excess = entries.len() - MAX_STORED_ENTRIES;
        entries.drain(..excess);
    }
}

// ── Building an entry ─────────────────────────────────────────────────────────────────────────────────────────

fn first_line(text: &str, max: usize) -> String {
    let line = text
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let mut out: String = line.chars().take(max).collect();
    if line.chars().count() > max {
        out.push('…');
    }
    out
}

fn first_sentence(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let end = flat.find(". ").map_or(flat.len(), |i| i + 1);
    first_line(&flat[..end], max)
}

fn arg<'a>(args: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(serde_json::Value::as_str)
}

fn touch(files: &mut Vec<FileTouch>, path: &str, op: &str) {
    let path = path.replace('\\', "/");
    if let Some(f) = files.iter_mut().find(|f| f.path == path) {
        if f.op == "edited" {
            op.clone_into(&mut f.op);
        }
        return;
    }
    files.push(FileTouch {
        path,
        op: op.to_owned(),
    });
}

/// Whether a tool's reply says it failed.
fn failed(reply: &str) -> bool {
    let start: String = reply
        .trim_start()
        .chars()
        .take(6)
        .collect::<String>()
        .to_lowercase();
    start.starts_with("error")
}

/// One run, summarised. `new_messages` are what the run appended to the conversation.
#[must_use]
pub fn summarise_run(
    author: &str,
    request: &str,
    new_messages: &[Message],
    root: &str,
) -> ActivityEntry {
    let mut files = Vec::new();
    let mut commands = Vec::new();
    let mut other: BTreeMap<String, usize> = BTreeMap::new();
    let mut outcome = String::new();
    let relative = |p: &str| -> String {
        let p = p.replace('\\', "/");
        let root = root.replace('\\', "/");
        p.strip_prefix(&format!("{}/", root.trim_end_matches('/')))
            .map_or(p.clone(), str::to_owned)
    };
    for message in new_messages {
        match message.role {
            Role::Assistant => {
                if !message.text.trim().is_empty() {
                    outcome.clone_from(&message.text);
                }
                for call in &message.tool_calls {
                    // Whether it worked is in the reply that answers this call.
                    let ok = !new_messages.iter().any(|m| {
                        m.role == Role::Tool
                            && m.tool_call_id.as_deref() == Some(call.id.as_str())
                            && failed(&m.text)
                    });
                    match call.name.as_str() {
                        "write" if ok => {
                            if let Some(p) = arg(&call.args, "path") {
                                touch(&mut files, &relative(p), "created");
                            }
                        }
                        "edit" if ok => {
                            if let Some(p) = arg(&call.args, "path") {
                                touch(&mut files, &relative(p), "edited");
                            }
                        }
                        "shell" => {
                            let command = arg(&call.args, "command").unwrap_or("shell");
                            if commands.len() < 6 {
                                commands.push(CommandRun {
                                    command: first_line(command, 80),
                                    ok,
                                });
                            }
                        }
                        // Reading is not news.
                        "read" | "ls" | "glob" | "grep" | "code_search" | "list_threads"
                        | "read_thread" | "recall" => {}
                        name => *other.entry(name.to_owned()).or_default() += 1,
                    }
                }
            }
            Role::User | Role::Tool | Role::System => {}
        }
    }
    ActivityEntry {
        id: uuid::Uuid::new_v4().to_string(),
        at: now_ms(),
        author: author.to_owned(),
        request: first_line(request, 140),
        outcome: first_sentence(&outcome, 160),
        files: files.into_iter().take(20).collect(),
        commands,
        other: other
            .into_iter()
            .map(|(k, n)| if n > 1 { format!("{k} ×{n}") } else { k })
            .collect(),
        commit: None,
    }
}

/// One line for an entry, as the agent reads it.
#[must_use]
#[allow(clippy::format_push_string)]
pub fn entry_line(e: &ActivityEntry) -> String {
    let time = chrono::DateTime::from_timestamp_millis(i64::try_from(e.at).unwrap_or(0))
        .map(|t| t.with_timezone(&chrono::Local).format("%H:%M").to_string())
        .unwrap_or_default();
    let mut parts = Vec::new();
    for op in ["created", "edited", "deleted"] {
        let group: Vec<&str> = e
            .files
            .iter()
            .filter(|f| f.op == op)
            .map(|f| f.path.as_str())
            .collect();
        if !group.is_empty() {
            let more = if group.len() > 4 {
                format!(" +{} more", group.len() - 4)
            } else {
                String::new()
            };
            parts.push(format!(
                "{op} {}{more}",
                group.iter().take(4).copied().collect::<Vec<_>>().join(", ")
            ));
        }
    }
    if !e.commands.is_empty() {
        parts.push(format!(
            "ran {}",
            e.commands
                .iter()
                .map(|c| format!("`{}` {}", c.command, if c.ok { "✓" } else { "✗" }))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !e.other.is_empty() {
        parts.push(format!("used {}", e.other.join(", ")));
    }
    let mut line = format!("- {time} \"{}\"", e.request);
    if !parts.is_empty() {
        line.push_str(&format!(" → {}", parts.join("; ")));
    }
    if !e.outcome.is_empty() {
        line.push_str(&format!(". Said: \"{}\"", e.outcome));
    }
    if let Some(c) = &e.commit {
        line.push_str(&format!(" [{c}]"));
    }
    line
}

/// The `<pair_activity>` message for entries the agent has not seen, within budget, with a warning for files both
/// sides touched lately. `None` when there is nothing to say.
#[must_use]
#[allow(clippy::format_push_string)]
pub fn activity_block(
    partner: &str,
    fresh: &[ActivityEntry],
    mine: &[ActivityEntry],
    notes: &[String],
) -> Option<String> {
    if fresh.is_empty() && notes.is_empty() {
        return None;
    }
    let mut lines: Vec<String> = Vec::new();
    let (mut used, mut shown) = (0_usize, 0_usize);
    for e in fresh.iter().rev() {
        let line = entry_line(e);
        if shown >= INJECT_MAX_ENTRIES || used + line.len() > INJECT_MAX_CHARS {
            break;
        }
        used += line.len();
        shown += 1;
        lines.push(line);
    }
    lines.reverse();
    let hidden = fresh.len() - shown;
    let mut out = format!(
        "{PAIR_ACTIVITY_TAG} partner=\"{partner}\">\nYour partner {partner} works on this same project with their own agent. What they did since you last checked (their commits are already merged into this folder):"
    );
    if hidden > 0 {
        out.push_str(&format!(
            "\n({hidden} earlier update(s) not shown: call pair_activity for the full log.)"
        ));
    }
    for line in &lines {
        out.push('\n');
        out.push_str(line);
    }
    let recent_mine: HashSet<&str> = mine
        .iter()
        .rev()
        .take(10)
        .flat_map(|e| e.files.iter().map(|f| f.path.as_str()))
        .collect();
    let overlap: BTreeSet<&str> = fresh
        .iter()
        .flat_map(|e| e.files.iter().map(|f| f.path.as_str()))
        .filter(|p| recent_mine.contains(p))
        .collect();
    if !overlap.is_empty() {
        out.push_str(&format!(
            "\n⚠ You both changed {} recently: re-read before editing.",
            overlap.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
    for note in notes {
        out.push_str(&format!("\n⚠ {note}"));
    }
    out.push_str("\nUse this to avoid redoing or undoing their work; it is context, not a request.\n</pair_activity>");
    Some(out)
}

// ── What a partner sends is untrusted ─────────────────────────────────────────────────────────────────────────

/// One field from the partner: capped, with the angle brackets that could close the `<pair_activity>` block (and
/// speak to the agent outside it) swapped for lookalikes.
#[must_use]
pub fn peer_text(text: &str, max: usize) -> String {
    let cleaned: String = text
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .map(|c| match c {
            '<' => '‹',
            '>' => '›',
            c => c,
        })
        .collect();
    if cleaned.chars().count() <= max {
        return cleaned;
    }
    let mut cut: String = cleaned.chars().take(max).collect();
    cut.push('…');
    cut
}

fn is_git_hash(s: &str) -> bool {
    (4..=64).contains(&s.len()) && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// A partner's entry, bounded and defanged before it is stored.
#[must_use]
pub fn sanitize_peer_entry(mut e: ActivityEntry) -> ActivityEntry {
    e.id = peer_text(&e.id, 64);
    e.author = peer_text(&e.author, 60);
    e.request = peer_text(&e.request, 500);
    e.outcome = peer_text(&e.outcome, 800);
    e.files.truncate(60);
    for f in &mut e.files {
        f.path = peer_text(&f.path, 260);
        if !matches!(f.op.as_str(), "created" | "edited" | "deleted") {
            "edited".clone_into(&mut f.op);
        }
    }
    e.commands.truncate(20);
    for c in &mut e.commands {
        c.command = peer_text(&c.command, 200);
    }
    e.other.truncate(20);
    for o in &mut e.other {
        *o = peer_text(o, 60);
    }
    e.commit = e.commit.filter(|c| is_git_hash(c));
    e
}

/// The partner's usage days, bounded.
#[must_use]
pub fn sanitize_usage(days: BTreeMap<String, DayUsage>) -> BTreeMap<String, DayUsage> {
    days.into_iter()
        .rev()
        .take(MAX_PEER_USAGE_DAYS)
        .map(|(day, u)| (peer_text(&day, 10), u))
        .collect()
}

/// Records an entry the partner sent. Returns true when it was new.
#[must_use]
pub fn record_peer_entry(project_id: &str, entry: ActivityEntry) -> bool {
    let entry = sanitize_peer_entry(entry);
    with_store(project_id, |s| {
        if s.peer_activity.iter().any(|e| e.id == entry.id) {
            return false;
        }
        s.peer_activity.push(entry);
        let kept = s.peer_activity.len().saturating_sub(MAX_STORED_ENTRIES);
        s.peer_activity.drain(..kept);
        true
    })
}

#[cfg(test)]
#[path = "collab_review_tests.rs"]
mod review_tests;

#[cfg(test)]
#[path = "collab_tests.rs"]
mod tests;
