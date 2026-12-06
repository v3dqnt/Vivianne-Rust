//! What a project remembers: its numbers and switches, its pages, searching, tidying and erasing it.

pub mod engine;
pub mod hindsight;

use serde::{Deserialize, Serialize};
use vivianne_memory::MemoryStatus;
use vivianne_memory::pages::PageDef;
use vivianne_memory::sleep::{self, SleepReport};

const BYTES_PER_MB: f32 = 1024.0 * 1024.0;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryPage {
    pub name: String,
    pub question: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MemoryHit {
    pub text: String,
    /// The UTC day it was written, `YYYY-MM-DD`.
    pub date: String,
}

/// The numbers and switches, as the store has them.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryFacts {
    pub remember: bool,
    pub tidy: bool,
    pub extract: bool,
    pub refuse_secrets: bool,
    pub entries: u32,
    pub tokens: u32,
    pub megabytes: f32,
    pub pages: Vec<MemoryPage>,
}

fn page_of(page: &PageDef) -> MemoryPage {
    MemoryPage {
        name: page.name.clone(),
        question: page.question.clone(),
    }
}

#[must_use]
pub fn facts_from_status(status: &MemoryStatus) -> MemoryFacts {
    let state = &status.state;
    #[allow(clippy::cast_precision_loss)] // shown to one decimal
    let megabytes = status.bytes as f32 / BYTES_PER_MB;
    MemoryFacts {
        remember: state.enabled,
        tidy: state.auto_consolidate,
        extract: state.extraction_enabled,
        refuse_secrets: state.block_secrets,
        entries: u32::try_from(status.entry_count).unwrap_or(u32::MAX),
        tokens: u32::try_from(status.estimated_tokens).unwrap_or(u32::MAX),
        megabytes,
        pages: state.pages.iter().map(page_of).collect(),
    }
}

pub async fn facts(root: &str) -> MemoryFacts {
    facts_from_status(&vivianne_memory::status(root).await)
}

/// # Errors
/// When the store could not be written.
pub async fn set_remember(root: &str, on: bool) -> Result<(), String> {
    if on {
        vivianne_memory::enable(root).await.map(|_| ())
    } else {
        vivianne_memory::disable(root).await.map(|_| ())
    }
}

/// # Errors
/// When the store could not be written.
pub async fn set_tidy(root: &str, on: bool) -> Result<(), String> {
    vivianne_memory::configure(root, Some(on)).await.map(|_| ())
}

/// # Errors
/// When the store could not be written.
pub async fn set_extract(root: &str, on: bool) -> Result<(), String> {
    vivianne_memory::configure_extraction(root, on)
        .await
        .map(|_| ())
}

/// # Errors
/// When the store could not be written.
pub async fn set_refuse_secrets(root: &str, on: bool) -> Result<(), String> {
    vivianne_memory::configure_defense(root, on)
        .await
        .map(|_| ())
}

/// One of the switches by name: `remember`, `tidy`, `extract` or `refuseSecrets`.
///
/// # Errors
/// An unknown name, or a store that could not be written.
pub async fn set_switch(root: &str, which: &str, on: bool) -> Result<(), String> {
    match which {
        "remember" => set_remember(root, on).await,
        "tidy" => set_tidy(root, on).await,
        "extract" => set_extract(root, on).await,
        "refuseSecrets" => set_refuse_secrets(root, on).await,
        _ => Err(format!("There is no memory switch called {which}.")),
    }
}

/// Replaces the project's pages, leaving blank rows out; answers with them as the store cleaned them.
///
/// # Errors
/// Pages the store refuses, or a failed write.
pub async fn save_pages(root: &str, pages: Vec<MemoryPage>) -> Result<Vec<MemoryPage>, String> {
    let defs = pages
        .into_iter()
        .filter(|p| !p.name.trim().is_empty() || !p.question.trim().is_empty())
        .map(|p| PageDef {
            name: p.name,
            question: p.question,
        })
        .collect();
    let state = vivianne_memory::configure_pages(root, defs).await?;
    Ok(state.pages.iter().map(page_of).collect())
}

pub async fn search(root: &str, query: &str) -> Vec<MemoryHit> {
    // With sign-in at hand the search is by meaning as well as by words.
    let auth = crate::services::get()
        .and_then(|s| {
            s.events
                .try_state::<std::sync::Arc<vivianne_ai::ai::auth::AuthState>>()
        })
        .map(|state| (*state).clone());
    vivianne_memory::recall(root, query, auth.as_ref(), None)
        .await
        .into_iter()
        .map(|e| MemoryHit {
            text: e.text,
            date: utc_date(e.created_at),
        })
        .collect()
}

/// A tidy-up pass now; answers with what it did, in words.
///
/// # Errors
/// When the services are not running.
pub async fn tidy_now(root: &str) -> Result<String, String> {
    let events = crate::services::get()
        .map(|s| s.events.clone())
        .ok_or("The services are not running yet.")?;
    Ok(describe_tidy(&sleep::sleep_now(&events, root).await))
}

/// Erases everything the project remembers. The interface asks first.
///
/// # Errors
/// When it could not be erased.
pub async fn purge(root: &str) -> Result<(), String> {
    vivianne_memory::purge(root).await.map(|_| ())
}

#[must_use]
pub fn describe_tidy(report: &SleepReport) -> String {
    let counted = [
        (
            report.episodes,
            "session summary written",
            "session summaries written",
        ),
        (report.merged, "duplicate merged", "duplicates merged"),
        (
            report.archived,
            "unused fact set aside",
            "unused facts set aside",
        ),
        (report.observations, "belief updated", "beliefs updated"),
        (report.pages, "page refreshed", "pages refreshed"),
        (
            report.reembedded,
            "memory indexed again",
            "memories indexed again",
        ),
    ];
    let done: Vec<String> = counted
        .iter()
        .filter(|(n, _, _)| *n > 0)
        .map(|(n, one, many)| format!("{n} {}", if *n == 1 { one } else { many }))
        .collect();
    if done.is_empty() {
        "Already tidy.".to_owned()
    } else {
        format!("{}.", done.join(", "))
    }
}

/// The UTC calendar date of a time in milliseconds since the Unix epoch, as `YYYY-MM-DD`.
#[must_use]
pub fn utc_date(ms: u64) -> String {
    let z = i64::try_from(ms / 86_400_000).unwrap_or(0) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests;
