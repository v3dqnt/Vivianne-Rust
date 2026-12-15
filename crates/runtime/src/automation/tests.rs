//! Tests for `mod.rs`.

use super::*;

fn scratch() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("viv-automations-{}.json", uuid::Uuid::new_v4()))
}

#[test]
fn five_and_six_field_cron_is_accepted_and_garbage_is_not() {
    for ok in ["0 9 * * *", "*/15 * * * *", "0 0 9 * * *"] {
        assert!(is_valid_cron(ok), "{ok}");
    }
    for bad in ["not a cron", "99 99 99 99 99", ""] {
        assert!(!is_valid_cron(bad), "{bad}");
    }
}

#[test]
fn a_weekday_in_five_field_cron_is_the_standard_one() {
    use chrono::{Datelike as _, Timelike as _, Weekday};
    // "1" is Monday in cron, whatever the day the search starts on, and the time is the user's own.
    let start: DateTime<Utc> = "2026-05-03T00:00:00Z".parse().expect("time");
    for (expression, day) in [
        ("0 12 * * 1", Weekday::Mon),
        ("0 12 * * 0", Weekday::Sun),
        ("0 12 * * 5", Weekday::Fri),
    ] {
        let next = next_run_after(expression, start).expect("valid");
        let local = DateTime::from_timestamp_millis(i64::try_from(next).expect("fits"))
            .expect("time")
            .with_timezone(&Local);
        assert_eq!((local.weekday(), local.hour()), (day, 12), "{expression}");
    }
}

#[test]
fn a_glob_matches_names_ignoring_case() {
    assert!(
        glob_match("*.pdf", "Report.PDF")
            && glob_match("scan-??.png", "scan-07.png")
            && glob_match("*", "anything")
    );
    assert!(!glob_match("*.pdf", "report.pdf.txt"));
}

#[test]
fn a_folder_fires_once_per_new_or_changed_file() {
    let now = 1_000_000;
    let mut seen = None;
    let old = vec![("a.txt".to_owned(), 10_u64)];
    assert!(
        changed_files(&old, &mut seen, None, now).is_empty(),
        "the first look only records"
    );
    assert!(changed_files(&old, &mut seen, None, now).is_empty());
    let with_new = vec![("a.txt".to_owned(), 10), ("b.txt".to_owned(), 500_000)];
    assert_eq!(changed_files(&with_new, &mut seen, None, now), ["b.txt"]);
    assert!(changed_files(&with_new, &mut seen, None, now).is_empty());
    let changed = vec![("a.txt".to_owned(), 600_000), ("c.log".to_owned(), 600_000)];
    assert_eq!(
        changed_files(&changed, &mut seen, Some("*.txt"), now),
        ["a.txt"]
    );
    let fresh = vec![("d.txt".to_owned(), now - 500)];
    assert!(
        changed_files(&fresh, &mut seen, None, now).is_empty(),
        "still being written"
    );
    assert_eq!(
        changed_files(&fresh, &mut seen, None, now + 5_000),
        ["d.txt"]
    );
}

#[test]
fn a_file_that_cannot_be_read_is_kept_aside_and_not_replaced_by_an_empty_list() {
    let dir = std::env::temp_dir().join(format!("viv-auto-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("automations.json");
    std::fs::write(&path, "{ this is not json, but it was somebody's work").unwrap();
    let made = create_in(
        &path,
        New {
            name: "n".to_owned(),
            prompt: "p".to_owned(),
            folder: Some(dir.display().to_string()),
            ..New::default()
        },
    );
    assert!(made.is_ok(), "{made:?}");
    assert_eq!(read(&path).len(), 1);
    let aside: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().contains(".bad-"))
        .collect();
    assert_eq!(aside.len(), 1, "{aside:?}");
    assert!(
        std::fs::read_to_string(&aside[0])
            .unwrap()
            .contains("somebody's work")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_old_apps_automations_still_load() {
    let json = r#"{"id":"1","name":"n","prompt":"p","cron":"0 9 * * *","enabled":true,"lastRun":null,"nextRun":5,"createdAt":1}"#;
    let a: Automation = serde_json::from_str(json).expect("loads");
    assert!(a.steps.is_empty() && a.folder.is_none() && a.seen.is_none());
}

#[test]
fn the_next_run_is_in_the_future() {
    let now = Utc::now();
    assert!(
        next_run_after("*/5 * * * *", now)
            .is_some_and(|next| i64::try_from(next).unwrap_or(0) > now.timestamp_millis())
    );
}

#[test]
fn an_automation_fires_when_its_time_comes_and_not_again() {
    let file = scratch();
    let made = create_in(
        &file,
        New {
            name: "n".into(),
            prompt: "p".into(),
            cron: "*/5 * * * *".into(),
            ..New::default()
        },
    )
    .expect("creates");
    assert!(due_in(&file, now_ms()).is_empty(), "not yet");
    // Its time arrives.
    change(&file, |items| items[0].next_run = Some(1)).expect("saves");
    let fired = due_in(&file, now_ms());
    assert_eq!(
        fired
            .iter()
            .map(|f| f.automation.id.as_str())
            .collect::<Vec<_>>(),
        [made.id.as_str()]
    );
    assert!(due_in(&file, now_ms()).is_empty(), "its clock moved on");
    let _ = std::fs::remove_file(file);
}

#[test]
#[allow(clippy::manual_string_new)]
fn a_bad_automation_is_refused() {
    let file = scratch();
    assert!(
        create_in(
            &file,
            New {
                name: "".into(),
                prompt: "p".into(),
                cron: "0 9 * * *".into(),
                ..New::default()
            }
        )
        .is_err()
    );
    assert!(
        create_in(
            &file,
            New {
                name: "n".into(),
                prompt: "p".into(),
                cron: "nope".into(),
                ..New::default()
            }
        )
        .is_err()
    );
    assert!(
        create_in(
            &file,
            New {
                name: "n".into(),
                prompt: "p".into(),
                folder: Some("/no/such/folder".into()),
                ..New::default()
            }
        )
        .is_err()
    );
    assert!(list_in_test(&file).is_empty());
}

fn list_in_test(path: &std::path::Path) -> Vec<Automation> {
    read(path)
}
