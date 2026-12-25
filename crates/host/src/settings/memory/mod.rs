//! The Memory page: its two switches, how much is remembered, looking through it, forgetting one thing and erasing.

use serde::Serialize;
use vivianne_memory::USER_ROOT;
use vivianne_memory::search::Line;

const BYTES_PER_MB: f32 = 1024.0 * 1024.0;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MemoryHit {
    pub id: String,
    pub text: String,
    /// The UTC day it was learned, `YYYY-MM-DD`.
    pub date: String,
    /// `said`, `read`, `guessed` or `conversation`.
    pub from: &'static str,
}

/// How much one memory holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Amount {
    pub facts: u32,
    pub notes: u32,
    pub megabytes: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct MemoryFacts {
    pub remember: bool,
    pub extract: bool,
    /// What is known of the person and those around them, in every project.
    pub you: Amount,
    pub project: Amount,
}

async fn amount(root: &str) -> Amount {
    let size = vivianne_memory::size(root).await;
    #[allow(clippy::cast_precision_loss)] // shown to one decimal
    let megabytes = size.bytes as f32 / BYTES_PER_MB;
    Amount {
        facts: size.facts,
        notes: size.notes,
        megabytes,
    }
}

pub async fn facts(root: &str) -> MemoryFacts {
    let state = vivianne_memory::state_snapshot(root).await;
    MemoryFacts {
        remember: state.enabled,
        extract: state.extraction_enabled,
        you: amount(USER_ROOT).await,
        project: amount(root).await,
    }
}

/// One of the switches by name: `remember` or `extract`.
///
/// # Errors
/// An unknown name, or a switch that could not be written.
pub async fn set_switch(root: &str, which: &str, on: bool) -> Result<(), String> {
    match (which, on) {
        ("remember", true) => vivianne_memory::enable(root).await,
        ("remember", false) => vivianne_memory::disable(root).await,
        ("extract", on) => vivianne_memory::configure_extraction(root, on).await,
        _ => Err(format!("There is no memory switch called {which}.")),
    }
}

/// What is remembered on `query`, of the person and of the project, or the newest when it is empty.
pub async fn search(root: &str, query: &str) -> Vec<MemoryHit> {
    let hit = |line: Line| MemoryHit {
        id: line.id,
        text: line.text,
        date: utc_date(line.at),
        from: line.from,
    };
    let found = vivianne_memory::search::search(root, query).await;
    found.into_iter().map(hit).collect()
}

/// Forgets one thing the search found.
///
/// # Errors
/// It is gone already, or could not be removed.
pub async fn forget(root: &str, id: &str) -> Result<(), String> {
    vivianne_memory::forget_id(root, id).await.map(drop)
}

/// Erases everything: `you` for the person's own memory, `project` for this project's. The interface asks first.
///
/// # Errors
/// An unknown name, or it could not be erased.
pub async fn erase(root: &str, whose: &str) -> Result<(), String> {
    let root = match whose {
        "you" => USER_ROOT,
        "project" => root,
        _ => return Err(format!("There is no memory called {whose}.")),
    };
    if root == USER_ROOT {
        crate::sync::erase_life().await?;
    }
    vivianne_memory::purge(root).await.map(drop)
}

fn utc_date(ms: i64) -> String {
    vivianne_memory::day(ms)
}
