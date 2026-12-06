//! The Memory page's numbers and switches come from the memory crate's own state. These check the mapping with a
//! store that is built in the test, so nothing is read from `~/.viv`.

use vivianne_memory::pages::PageDef;
use vivianne_memory::{MemoryState, MemoryStatus};

use super::{describe_tidy, facts_from_status, utc_date};

fn status(state: MemoryState, entries: usize, tokens: usize, bytes: usize) -> MemoryStatus {
    MemoryStatus {
        root: "/projects/example".to_owned(),
        state,
        entry_count: entries,
        estimated_tokens: tokens,
        bytes,
        preview: String::new(),
    }
}

#[test]
fn a_new_store_shows_the_crates_own_defaults() {
    let facts = facts_from_status(&status(MemoryState::default(), 0, 0, 0));
    assert!(
        !facts.remember,
        "remember across sessions is off by default"
    );
    assert!(facts.tidy, "tidy up is on by default");
    assert!(!facts.extract, "picking up facts is off by default");
    assert!(
        !facts.refuse_secrets,
        "secrets are hidden, not refused, by default"
    );
}

#[test]
fn the_counts_and_size_are_the_stores_real_numbers() {
    let facts = facts_from_status(&status(MemoryState::default(), 3, 7, 2 * 1024 * 1024));
    assert_eq!(facts.entries, 3);
    assert_eq!(facts.tokens, 7);
    assert!((facts.megabytes - 2.0).abs() < f32::EPSILON);
}

#[test]
fn the_switches_follow_the_saved_state() {
    let state = MemoryState {
        enabled: true,
        auto_consolidate: false,
        extraction_enabled: true,
        block_secrets: true,
        ..MemoryState::default()
    };
    let facts = facts_from_status(&status(state, 0, 0, 0));
    assert!(facts.remember);
    assert!(!facts.tidy);
    assert!(facts.extract);
    assert!(facts.refuse_secrets);
}

#[test]
fn the_pages_are_listed_as_they_are_saved() {
    let state = MemoryState {
        pages: vec![PageDef {
            name: "Stack".to_owned(),
            question: "Which tools does the project use?".to_owned(),
        }],
        ..MemoryState::default()
    };
    let facts = facts_from_status(&status(state, 0, 0, 0));
    assert_eq!(facts.pages.len(), 1);
    assert_eq!(facts.pages[0].name, "Stack");
    assert_eq!(facts.pages[0].question, "Which tools does the project use?");
}

#[test]
fn dates_are_utc_calendar_days() {
    assert_eq!(utc_date(0), "1970-01-01");
    assert_eq!(utc_date(1_700_000_000_000), "2023-11-14");
    assert_eq!(utc_date(1_709_164_800_000), "2024-02-29");
}

#[test]
fn a_tidy_up_says_what_it_did() {
    use vivianne_memory::sleep::SleepReport;
    assert_eq!(describe_tidy(&SleepReport::default()), "Already tidy.");
    let report = SleepReport {
        merged: 2,
        archived: 1,
        ..SleepReport::default()
    };
    assert_eq!(
        describe_tidy(&report),
        "2 duplicates merged, 1 unused fact set aside."
    );
}
