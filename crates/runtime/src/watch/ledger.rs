//! Every judgement the watch makes, kept as training data for a Vivianne model of its own: which check, what it saw
//! (secrets masked), who answered, the answer, and whether a nudge went out. Off until the person turns it on; one
//! JSON line per judgement in `~/.viv/agent/watch/<year>-<month>.jsonl`.

use std::io::Write as _;
use std::sync::atomic::{AtomicBool, Ordering};

use super::judge::Verdict;

static ON: AtomicBool = AtomicBool::new(false);

/// Whether judgements are kept (the `watchLedger` setting).
pub fn set_enabled(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// The most of what was seen that is kept per line.
const MOST_SEEN: usize = 4_000;

/// Keeps one judgement, if keeping is on. Failing to write is not the run's problem: it is logged and dropped.
pub fn keep(check: &str, seen: &str, verdict: Verdict, nudged: bool) {
    if !ON.load(Ordering::Relaxed) || cfg!(test) {
        return;
    }
    let seen: String = crate::secrets::mask(seen).chars().take(MOST_SEEN).collect();
    let line = serde_json::json!({
        "at": crate::workspace_context::now_ms(),
        "check": check,
        "seen": seen,
        "by": verdict.by,
        "yes": verdict.yes,
        "confidence": verdict.confidence,
        "nudged": nudged,
    });
    let month = chrono::Utc::now().format("%Y-%m").to_string();
    let path = vivianne_ai::paths::viv_home_path(&["agent", "watch", &format!("{month}.jsonl")]);
    let written = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| {
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
        })
        .and_then(|mut f| writeln!(f, "{line}"));
    if let Err(e) = written {
        eprintln!("[watch] could not keep a judgement: {e}");
    }
}
