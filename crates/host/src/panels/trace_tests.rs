//! The Trace page against temporary files.

use super::*;

#[test]
fn durations_read_as_a_person_would_say_them() {
    assert_eq!(duration(0), "0 ms");
    assert_eq!(duration(999), "999 ms");
    assert_eq!(duration(2_450), "2.4 s");
    assert_eq!(duration(125_000), "2m 5s");
}

#[test]
fn a_thread_never_saved_is_an_empty_trace_and_an_unchanged_one_is_not_read_again() {
    let dir = std::env::temp_dir().join(format!("viv-trace-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let query = Query::new(&dir);
    assert!(matches!(read(&query, "none", false, None), Some((None, Ok(r))) if r.is_empty()));
    let file = dir.join("t.json");
    std::fs::write(&file, "not a conversation").expect("written");
    let (stamp, got) = read(&query, "t", false, None).expect("read");
    assert!(got.is_err());
    assert!(read(&query, "t", false, stamp).is_none());
    assert!(
        read(&query, "t", true, stamp).is_some(),
        "a run starting changes what is shown"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_conversation_that_cannot_be_read_says_why_once() {
    let dir = std::env::temp_dir().join(format!("viv-trace-bad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    std::fs::write(dir.join("t.json"), "not a conversation").expect("written");
    let trace = Trace::of(Query::new(&dir), "t");
    assert!(trace.refresh(false).await);
    assert!(!trace.refresh(false).await);
    let view = trace.view(&Ask::default());
    assert!(view.problem.is_some());
    assert_eq!((view.records, view.rows.len()), (0, 0));
    assert!(trace.detail(0).is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_thread_saved_as_a_log_is_read() {
    let dir = std::env::temp_dir().join(format!("viv-trace-log-{}", std::process::id()));
    let thread = vivianne_runtime::store::SavedThread {
        id: "t".to_owned(),
        workspace: "/w".to_owned(),
        title: "t".to_owned(),
        title_source: "auto".to_owned(),
        provider: "p".to_owned(),
        model: "m".to_owned(),
        mode: vivianne_core::Mode::Ask,
        updated_at: 1,
        history: vec![vivianne_core::Message::new(
            vivianne_core::Role::User,
            "hello",
        )],
        parent: None,
    };
    vivianne_runtime::log::write(&dir, &thread).expect("saved");
    let (stamp, got) = read(&Query::new(&dir), "t", false, None).expect("read");
    assert!(stamp.is_some());
    assert_eq!(got.expect("records").len(), 1);
    let _ = std::fs::remove_dir_all(dir);
}
