use super::*;

fn content(hash: &str) -> Content {
    Content::Stored {
        hash: hash.to_owned(),
        size: 1,
    }
}

fn entry(
    seq: u64,
    minute: u64,
    thread: Option<&str>,
    turn: u64,
    path: &str,
    from: &str,
    to: &str,
) -> Entry {
    Entry {
        seq,
        at_ms: minute * 60_000,
        path: path.to_owned(),
        before: content(from),
        after: content(to),
        source: if thread.is_some() {
            Source::Tool
        } else {
            Source::Outside
        },
        origin: Origin {
            thread: thread.map(str::to_owned),
            turn: thread.map(|_| turn),
            prompt: thread.map(|_| format!("turn {turn}")),
        },
    }
}

#[test]
fn a_messages_changes_are_one_moment_with_each_file_from_start_to_end() {
    let made = moments(&[
        entry(1, 0, Some("t"), 1, "a", "0", "1"),
        entry(2, 1, Some("t"), 1, "b", "0", "1"),
        entry(3, 2, Some("t"), 1, "a", "1", "2"),
        entry(4, 3, Some("t"), 2, "a", "2", "3"),
    ]);
    assert_eq!(made.len(), 2);
    assert_eq!(made[0].origin.turn, Some(2), "newest first");
    let first = &made[1];
    assert_eq!(first.files.len(), 2);
    assert_eq!(
        (&first.files[0].before, &first.files[0].after),
        (&content("0"), &content("2"))
    );
}

#[test]
fn outside_changes_group_by_closeness_and_a_change_undone_is_left_out() {
    let made = moments(&[
        entry(1, 0, None, 0, "a", "0", "1"),
        entry(2, 5, None, 0, "b", "0", "1"),
        entry(3, 40, None, 0, "a", "1", "2"),
        entry(4, 41, None, 0, "a", "2", "1"),
    ]);
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(made[0].files.len(), 2);
}

#[test]
fn a_patch_names_the_file_and_a_new_one_comes_from_nothing() {
    let changed = patch("src/a.rs", Some("one\ntwo\n"), Some("one\nTWO\n"));
    assert!(
        changed.starts_with("diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n"),
        "{changed}"
    );
    assert!(changed.contains("-two\n+TWO\n"), "{changed}");
    let made = patch("n.txt", None, Some("x\n"));
    assert!(made.contains("--- /dev/null\n+++ b/n.txt\n"), "{made}");
    assert_eq!(patch("a", Some("same\n"), Some("same\n")), "");
}
