//! Notes on how the computer and browser tools were used, so what went wrong once is told to the model next time.
//!
//! Every call that goes through a tool's guard leaves one line: the tool, whether it worked, and for a failure a class
//! from a fixed list. Never an error's text, never the text that was typed, never a page's content, never a full
//! address (only its host). A run is the notes between two long pauses; once a run is over and the app is idle, a model reads it and
//! writes advice (see [`learned`]).

pub mod learned;
pub mod skillfile;
pub mod vendor;

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Write as _;

use crate::pack;

/// Seconds of quiet that end a run.
pub const RUN_GAP: u64 = 600;
/// Most notes a file may hold before the oldest are dropped, so a never-reflected file cannot grow without end.
const MOST_NOTES: usize = 4000;

static FILE: Mutex<()> = Mutex::new(());
static ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Turns note-taking on or off (the setting; on unless the person turned it off).
pub fn set_enabled(on: bool) {
    ENABLED.store(on, std::sync::atomic::Ordering::SeqCst);
}

#[must_use]
pub fn enabled() -> bool {
    ENABLED.load(std::sync::atomic::Ordering::SeqCst)
}

/// Which tool the notes are about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Computer,
    Browser,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Computer, Kind::Browser];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Kind::Computer => "computer",
            Kind::Browser => "browser",
        }
    }

    /// The vendor's own guide, as shipped in this build.
    #[must_use]
    pub fn guide(self) -> &'static str {
        match self {
            Kind::Computer => crate::computer::GUIDE,
            Kind::Browser => crate::browser::GUIDE,
        }
    }

    /// Names what the vendor shipped: changes whenever its guide or its program does, so advice learned against an older
    /// one can be told from advice learned against this one.
    #[must_use]
    pub fn vendor_id(self) -> String {
        use sha2::{Digest, Sha256};
        let program = vendor::version(self);
        let hash = Sha256::digest(format!("{}|{program}", self.guide()).as_bytes());
        pack::hex(&hash[..6])
    }
}

/// One call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub at: u64,
    pub tool: String,
    pub ok: bool,
    /// What went wrong, masked and short; empty when it worked.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
    /// The site a browser call went to, host only.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub host: String,
}

fn folder(kind: Kind) -> Option<PathBuf> {
    Some(
        crate::host::viv_home()
            .ok()?
            .join("agent")
            .join("reflection")
            .join(kind.name()),
    )
}

fn notes_file(kind: Kind) -> Option<PathBuf> {
    Some(folder(kind)?.join("notes.jsonl"))
}

/// The host of an address, and nothing after it.
fn host_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = host.rsplit('@').next().unwrap_or_default();
    host.split(':')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
        .chars()
        .take(80)
        .collect()
}

/// What kind of failure an error text says, from a fixed list. The text itself is never kept.
#[must_use]
pub fn failure_class(error: &str) -> &'static str {
    let lower = error.to_lowercase();
    let any = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    if lower.starts_with("refused") {
        "refused by the guard"
    } else if any(&["timeout", "timed out", "took too long"]) {
        "timed out"
    } else if any(&[
        "not found",
        "no element",
        "no such",
        "could not find",
        "stale",
        "not visible",
        "detached",
    ]) {
        "element not found or gone"
    } else if any(&[
        "navigat",
        "net::",
        "dns",
        "connection",
        "unreachable",
        "err_",
    ]) {
        "navigation or connection failed"
    } else if any(&["permission", "denied", "not allowed", "accessibility"]) {
        "permission denied by the system"
    } else if any(&["not installed", "not running", "not available", "disabled"]) {
        "tool not available"
    } else {
        "failed"
    }
}

pub(crate) fn seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Notes one call that went through a guard.
pub fn note(kind: Kind, tool: &str, args: &Value, result: &Result<String, String>) {
    if !enabled() {
        return;
    }
    // Only what kind of failure it was: the words of an error can hold a page's or an app's own text.
    let detail = match result {
        Ok(_) => String::new(),
        Err(why) => failure_class(why).to_owned(),
    };
    let host = if kind == Kind::Browser {
        args.get("url")
            .and_then(Value::as_str)
            .map(host_of)
            .unwrap_or_default()
    } else {
        String::new()
    };
    let line = Note {
        at: seconds(),
        tool: tool.to_owned(),
        ok: result.is_ok(),
        detail,
        host,
    };
    let (Some(file), Ok(text)) = (notes_file(kind), serde_json::to_string(&line)) else {
        return;
    };
    let _held = FILE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(parent) = file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(mut out) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
    {
        let _ = writeln!(out, "{text}");
    }
}

/// The notes on disk, oldest first. A line that cannot be read is skipped.
#[must_use]
pub fn notes(kind: Kind) -> Vec<Note> {
    let Some(text) = notes_file(kind).and_then(|f| std::fs::read_to_string(f).ok()) else {
        return Vec::new();
    };
    let mut all: Vec<Note> = text
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    if all.len() > MOST_NOTES {
        all.drain(..all.len() - MOST_NOTES);
    }
    all
}

/// The notes split into runs (a pause of [`RUN_GAP`] ends one). Only runs that are over at `at` are returned.
#[must_use]
pub fn finished_runs(kind: Kind, at: u64) -> Vec<Vec<Note>> {
    let mut runs: Vec<Vec<Note>> = Vec::new();
    for note in notes(kind) {
        match runs.last_mut() {
            Some(run) if note.at.saturating_sub(run.last().map_or(0, |n| n.at)) < RUN_GAP => {
                run.push(note);
            }
            _ => runs.push(vec![note]),
        }
    }
    runs.retain(|run| at.saturating_sub(run.last().map_or(0, |n| n.at)) >= RUN_GAP);
    runs
}

/// What a model is shown of a run: one line per call.
#[must_use]
pub fn render_run(run: &[Note]) -> String {
    run.iter()
        .take(200)
        .map(|n| {
            let site = if n.host.is_empty() {
                String::new()
            } else {
                format!(" [{}]", n.host)
            };
            if n.ok {
                format!("ok {}{site}", n.tool)
            } else {
                format!("FAILED {}{site}: {}", n.tool, n.detail)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The runs up to `until` have been reflected on: their notes are sealed into a compressed file and leave the live one.
///
/// # Errors
/// When the sealed file could not be written; the notes then stay as they are.
pub fn seal(kind: Kind, until: u64) -> Result<usize, String> {
    let (Some(file), Some(dir)) = (notes_file(kind), folder(kind)) else {
        return Ok(0);
    };
    let _held = FILE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    let (done, keep): (Vec<&str>, Vec<&str>) = text
        .lines()
        .partition(|l| serde_json::from_str::<Note>(l).is_ok_and(|n| n.at <= until));
    if done.is_empty() {
        return Ok(0);
    }
    let sealed = dir.join("sealed").join(format!("{until}.jsonl.zst"));
    pack::write_file(&sealed, &pack::pack(done.join("\n").as_bytes())?)?;
    let rest = if keep.is_empty() {
        String::new()
    } else {
        format!("{}\n", keep.join("\n"))
    };
    pack::write_file(&file, rest.as_bytes())?;
    Ok(done.len())
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
