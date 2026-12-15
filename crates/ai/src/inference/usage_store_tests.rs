//! Tests for `usage_store.rs`.

use super::*;

fn usage(input: u32, output: u32) -> crate::ai::types::Usage {
    crate::ai::types::Usage {
        input,
        output,
        cache_read: 0,
        cache_write: 0,
        total_tokens: input + output,
        cost: None,
    }
}

fn temp_files() -> (PathBuf, Files) {
    let dir = std::env::temp_dir().join(format!("vivianne_usage_test_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let files = Files::in_dir(&dir);
    (dir, files)
}

fn one(day: &str, key: &str, input: u32) -> UsageBySource {
    let mut map: UsageBySource = BTreeMap::new();
    map.entry(day.to_string())
        .or_default()
        .entry(key.to_string())
        .or_default()
        .accumulate(&usage(input, 1), Some(0.01));
    map
}

#[test]
fn accumulate_sums_across_multiple_requests() {
    let mut day = DayUsage::default();
    day.accumulate(&usage(100, 50), Some(0.01));
    day.accumulate(&usage(200, 75), Some(0.02));
    assert_eq!(day.input, 300);
    assert_eq!(day.output, 125);
    assert_eq!(day.requests, 2);
    assert!((day.cost - 0.03).abs() < 1e-9);
    assert!(!day.has_unknown_cost, "both requests had a known cost");
}

#[test]
fn an_unknown_priced_request_taints_the_whole_day() {
    let mut day = DayUsage::default();
    day.accumulate(&usage(100, 50), Some(0.01));
    day.accumulate(&usage(200, 75), None); // model with no known price
    assert!(
        day.has_unknown_cost,
        "one unknown-priced request makes the day's total partial"
    );
    assert!(
        (day.cost - 0.01).abs() < 1e-9,
        "the known-cost request's contribution is still counted"
    );
}

#[test]
fn a_reported_cost_wins_over_the_price_table() {
    let mut with_cost = usage(10, 10);
    with_cost.cost = Some(crate::ai::types::CostBreakdown {
        total: 0.25,
        ..Default::default()
    });
    assert_eq!(cost_of(&with_cost, "harness", "claude-code"), Some(0.25));
    assert_eq!(
        cost_of(&usage(10, 10), "harness", "claude-code"),
        None,
        "no price and no report is unknown, not zero"
    );
}

#[test]
fn a_thread_total_sums_its_own_main_and_task_tags_across_days() {
    let mut history = one("2026-10-10", "main:thread-1", 100);
    merge_nested(&mut history, &one("2026-10-11", "main:thread-1", 200));
    merge_nested(&mut history, &one("2026-10-11", "task:thread-1", 50));
    merge_nested(&mut history, &one("2026-10-11", "main:thread-10", 9_999));
    merge_nested(&mut history, &one("2026-10-11", "main:thread-2", 7_777));

    let total = sum_thread(&history, "thread-1");
    assert_eq!(total.input, 350, "thread-10 and thread-2 are other threads");
    assert_eq!(total.requests, 3);
    assert!((total.cost - 0.03).abs() < 1e-9);
    assert!(!total.has_unknown_cost);

    let none = sum_thread(&history, "thread-3");
    assert_eq!(none.requests, 0);
}

#[test]
fn a_thread_with_an_unpriced_call_says_its_cost_is_partial() {
    let mut history: UsageBySource = BTreeMap::new();
    history
        .entry("2026-10-11".into())
        .or_default()
        .entry("main:t".into())
        .or_default()
        .accumulate(&usage(5, 5), None);
    assert!(sum_thread(&history, "t").has_unknown_cost);
}

#[test]
fn per_model_totals_keep_models_apart_and_respect_the_range() {
    let mut history: UsageBySource = BTreeMap::new();
    let mut put = |day: &str, model: &str, input: u32, cost: Option<f64>| {
        history
            .entry(day.to_string())
            .or_default()
            .entry(model.to_string())
            .or_default()
            .accumulate(&usage(input, 10), cost);
    };
    put(
        "2026-10-10",
        "nebius/nvidia/nemotron-3-ultra",
        1000,
        Some(0.50),
    );
    put(
        "2026-10-11",
        "nebius/nvidia/nemotron-3-ultra",
        500,
        Some(0.25),
    );
    put("2026-10-11", "nebius/nvidia/nemotron-3-nano", 4000, None);

    let all = fold_by_model(&history, None);
    assert_eq!(all.len(), 2);
    assert_eq!(all["nebius/nvidia/nemotron-3-ultra"].input, 1500);
    assert_eq!(all["nebius/nvidia/nemotron-3-ultra"].requests, 2);
    assert!((all["nebius/nvidia/nemotron-3-ultra"].cost - 0.75).abs() < 1e-9);
    assert!(
        all["nebius/nvidia/nemotron-3-nano"].has_unknown_cost,
        "an unpriced model is flagged, not shown as free"
    );

    // A range keeps only the later day.
    let recent = fold_by_model(&history, Some("2026-10-11"));
    assert_eq!(recent["nebius/nvidia/nemotron-3-ultra"].input, 500);
}

#[test]
fn zero_usage_is_not_recorded() {
    assert!(is_empty(&usage(0, 0)));
    assert!(!is_empty(&usage(1, 0)));
}

#[tokio::test]
async fn a_flush_writes_every_file_merges_with_what_is_there_and_empties_the_buffer() {
    let (dir, files) = temp_files();
    let mut state = BufferState::new();
    state
        .days
        .entry("2026-11-01".into())
        .or_default()
        .accumulate(&usage(10, 5), Some(0.001));
    state.by_source = one("2026-11-01", "main:t", 10);
    state.by_model = one("2026-11-01", "p/m", 10);
    flush_to(&mut state, &files, "test").await;
    assert!(state.is_empty(), "written buffers are cleared");

    state
        .days
        .entry("2026-11-01".into())
        .or_default()
        .accumulate(&usage(20, 10), Some(0.002));
    state.by_source = one("2026-11-01", "main:t", 20);
    flush_to(&mut state, &files, "test").await;

    let days = read_all_from(&files.days).await;
    assert_eq!(
        (days["2026-11-01"].input, days["2026-11-01"].requests),
        (30, 2)
    );
    let by_source = read_all_by_source_from(&files.by_source).await;
    assert_eq!(by_source["2026-11-01"]["main:t"].input, 30);
    assert!(read_all_by_source_from(&files.by_model)
        .await
        .contains_key("2026-11-01"));
    let leftovers: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "tmp"))
        .collect();
    assert!(
        leftovers.is_empty(),
        "the temp file was renamed over the real one"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn by_source_forgets_old_days_but_by_model_keeps_everything() {
    let (dir, files) = temp_files();
    let mut state = BufferState::new();
    state.by_source = one("2020-01-01", "main:old", 1);
    merge_nested(&mut state.by_source, &one(&today_key(), "main:new", 1));
    state.by_model = one("2020-01-01", "p/old", 1);
    merge_nested(&mut state.by_model, &one(&today_key(), "p/new", 1));
    flush_to(&mut state, &files, "test").await;

    let by_source = read_all_by_source_from(&files.by_source).await;
    assert!(
        !by_source.contains_key("2020-01-01"),
        "by-source keeps a rolling window"
    );
    assert!(by_source.contains_key(&today_key()));
    let by_model = read_all_by_source_from(&files.by_model).await;
    assert!(by_model.contains_key("2020-01-01"), "by-model is all time");
    assert_eq!(fold_by_model(&by_model, None).len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_failed_write_keeps_the_buffer_for_the_next_flush() {
    let (dir, mut files) = temp_files();
    // A folder where the file should be: the rename cannot succeed.
    files.days = dir.join("blocked");
    std::fs::create_dir_all(files.days.join("inner")).unwrap();
    let mut state = BufferState::new();
    state
        .days
        .entry("2026-11-01".into())
        .or_default()
        .accumulate(&usage(1, 1), Some(0.0));
    flush_to(&mut state, &files, "test").await;
    assert!(
        !state.days.is_empty(),
        "nothing is dropped when the write fails"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
