//! The memory crate's answers, shaped for the Memory page. The page itself lives in ui-settings and sees only plain data.

use std::path::Path;
use std::rc::Rc;

use vivianne_memory::MemoryStatus;
use vivianne_memory::hindsight::{self, Shown};
use vivianne_memory::pages::PageDef;
use vivianne_memory::sleep::{self, SleepReport};
use vivianne_ui_settings::{
    HindsightSettings, MemoryFacts, MemoryHit, MemoryPage, MemoryPort, Port, Work,
};

/// What the Memory page shows for a project, from its saved state and counts.
pub fn facts_from_status(status: &MemoryStatus) -> MemoryFacts {
    let state = &status.state;
    MemoryFacts {
        remember: state.enabled,
        tidy: state.auto_consolidate,
        extract: state.extraction_enabled,
        refuse_secrets: state.block_secrets,
        entries: u32::try_from(status.entry_count).unwrap_or(u32::MAX),
        tokens: u32::try_from(status.estimated_tokens).unwrap_or(u32::MAX),
        megabytes: status.bytes as f32 / BYTES_PER_MB,
        pages: state.pages.iter().map(page_of).collect(),
    }
}

fn page_of(page: &PageDef) -> MemoryPage {
    MemoryPage {
        name: page.name.clone(),
        question: page.question.clone(),
    }
}

/// What a tidy-up did, in one sentence.
pub fn describe_tidy(report: &SleepReport) -> String {
    let counted = [
        (report.episodes, "session summary written", "session summaries written"),
        (report.merged, "duplicate merged", "duplicates merged"),
        (report.archived, "unused fact set aside", "unused facts set aside"),
        (report.observations, "belief updated", "beliefs updated"),
        (report.pages, "page refreshed", "pages refreshed"),
        (report.reembedded, "memory indexed again", "memories indexed again"),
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

const BYTES_PER_MB: f32 = 1024.0 * 1024.0;

/// The memory of the project at `workspace`, the same store the chat's turns use (keyed by the folder's path).
pub fn port(workspace: &Path) -> Port {
    Some(Rc::new(ProjectMemory {
        root: workspace.display().to_string(),
    }))
}

struct ProjectMemory {
    root: String,
}

impl MemoryPort for ProjectMemory {
    fn facts(&self) -> Work<MemoryFacts> {
        let root = self.root.clone();
        Box::pin(async move { Ok(facts_from_status(&vivianne_memory::status(&root).await)) })
    }

    fn set_remember(&self, on: bool) -> Work<()> {
        let root = self.root.clone();
        Box::pin(async move {
            if on {
                vivianne_memory::enable(&root).await
            } else {
                vivianne_memory::disable(&root).await
            }
            .map(|_| ())
        })
    }

    fn set_tidy(&self, on: bool) -> Work<()> {
        let root = self.root.clone();
        Box::pin(async move { vivianne_memory::configure(&root, Some(on)).await.map(|_| ()) })
    }

    fn set_extract(&self, on: bool) -> Work<()> {
        let root = self.root.clone();
        Box::pin(async move { vivianne_memory::configure_extraction(&root, on).await.map(|_| ()) })
    }

    fn set_refuse_secrets(&self, on: bool) -> Work<()> {
        let root = self.root.clone();
        Box::pin(async move { vivianne_memory::configure_defense(&root, on).await.map(|_| ()) })
    }

    fn hindsight(&self) -> Work<HindsightSettings> {
        Box::pin(async move { Ok(hindsight_view(hindsight::cmd_hindsight_get().await?)) })
    }

    fn save_hindsight(&self, settings: HindsightSettings, key: Option<String>) -> Work<HindsightSettings> {
        Box::pin(async move {
            let saved = hindsight::cmd_hindsight_set(hindsight_config(&settings), key).await?;
            Ok(hindsight_view(saved))
        })
    }

    fn test_hindsight(&self, settings: HindsightSettings) -> Work<String> {
        Box::pin(async move { hindsight::cmd_hindsight_test(hindsight_config(&settings)).await })
    }

    fn save_pages(&self, pages: Vec<MemoryPage>) -> Work<Vec<MemoryPage>> {
        let root = self.root.clone();
        Box::pin(async move {
            let defs = pages
                .into_iter()
                .map(|p| PageDef {
                    name: p.name,
                    question: p.question,
                })
                .collect();
            let state = vivianne_memory::configure_pages(&root, defs).await?;
            Ok(state.pages.iter().map(page_of).collect())
        })
    }

    fn tidy_now(&self) -> Work<String> {
        let root = self.root.clone();
        Box::pin(async move {
            let events = crate::backend::get()
                .map(|b| b.events.clone())
                .ok_or("The services are not running yet.")?;
            Ok(describe_tidy(&sleep::sleep_now(&events, &root).await))
        })
    }

    fn purge(&self) -> Work<()> {
        let root = self.root.clone();
        Box::pin(async move { vivianne_memory::purge(&root).await.map(|_| ()) })
    }

    fn search(&self, query: String) -> Work<Vec<MemoryHit>> {
        let root = self.root.clone();
        Box::pin(async move {
            let hits = vivianne_memory::recall(&root, &query, None, None).await;
            Ok(hits
                .into_iter()
                .map(|e| MemoryHit {
                    text: e.text,
                    date: utc_date(e.created_at),
                })
                .collect())
        })
    }
}

/// The UTC calendar date of a time in milliseconds since the Unix epoch, as `YYYY-MM-DD`.
pub fn utc_date(ms: u64) -> String {
    let z = (ms / 86_400_000) as i64 + 719_468;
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
#[path = "memory_settings_tests.rs"]
mod tests;

fn hindsight_config(settings: &HindsightSettings) -> hindsight::Config {
    hindsight::Config {
        enabled: settings.enabled,
        url: settings.url.clone(),
        bank: settings.bank.clone(),
        retain: settings.retain,
    }
}

fn hindsight_view(shown: Shown) -> HindsightSettings {
    HindsightSettings {
        enabled: shown.config.enabled,
        url: shown.config.url,
        bank: shown.config.bank,
        retain: shown.config.retain,
        has_key: shown.has_key,
    }
}
