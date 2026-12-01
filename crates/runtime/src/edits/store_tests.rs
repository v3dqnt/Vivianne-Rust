use std::path::PathBuf;

use super::*;

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("viv-edits-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn store(dir: &std::path::Path) -> Store {
    Store::open(dir.to_path_buf(), Limits::default()).expect("opens")
}

fn record(store: &Store, path: &str, text: &str) -> Option<Entry> {
    let content = store.put(text.as_bytes()).expect("put");
    store
        .record(
            path,
            content,
            &Content::Absent,
            Source::Tool,
            Origin::default(),
            7,
        )
        .expect("recorded")
}

#[test]
fn what_is_recorded_is_there_after_reopening() {
    let dir = dir("reopen");
    let first = store(&dir);
    let made = record(&first, "a.txt", "one").expect("an entry");
    assert_eq!(made.before, Content::Absent);
    let again = record(&first, "a.txt", "two").expect("an entry");
    assert_eq!((again.seq, &again.before), (2, &made.after));
    assert_eq!(record(&first, "a.txt", "two"), None, "nothing changed");

    let reopened = store(&dir);
    let entries = reopened.entries().expect("read");
    assert_eq!(entries, [made, again.clone()]);
    assert_eq!(
        reopened.read(&again.after).as_deref(),
        Some(b"two".as_slice())
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn what_was_only_seen_is_what_the_next_change_starts_from() {
    let dir = dir("seen");
    let store = store(&dir);
    let committed = store.put(b"committed").expect("put");
    store.seen("a.txt", committed.clone()).expect("noted");
    assert_eq!(store.entries().expect("read"), []);
    let made = record(&store, "a.txt", "edited").expect("an entry");
    assert_eq!(made.before, committed);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_torn_last_line_is_dropped_and_the_next_entry_is_whole() {
    use std::io::Write as _;
    let dir = dir("torn");
    record(&store(&dir), "a.txt", "one");
    let mut log = std::fs::OpenOptions::new()
        .append(true)
        .open(dir.join("log.jsonl"))
        .expect("log");
    log.write_all(b"{\"entry\":{\"seq\":2,\"pa")
        .expect("half a line");
    drop(log);
    let after = store(&dir);
    assert_eq!(after.entries().expect("read").len(), 1);
    assert_eq!(record(&after, "a.txt", "two").expect("an entry").seq, 2);
    assert_eq!(store(&dir).entries().expect("read").len(), 2);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_newer_format_is_neither_read_nor_written() {
    let dir = dir("newer");
    std::fs::create_dir_all(&dir).expect("made");
    let header = "{\"format\":99}\n";
    std::fs::write(dir.join("log.jsonl"), header).expect("written");
    assert!(matches!(
        Store::open(dir.clone(), Limits::default()),
        Err(Error::Newer(99))
    ));
    assert_eq!(
        std::fs::read_to_string(dir.join("log.jsonl")).expect("kept"),
        header
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn binary_and_oversized_contents_are_named_but_not_kept() {
    let dir = dir("omitted");
    let limits = Limits {
        file_bytes: 4,
        ..Limits::default()
    };
    let store = Store::open(dir.clone(), limits).expect("opens");
    for bytes in [b"12345".as_slice(), b"a\0b"] {
        let content = store.put(bytes).expect("put");
        assert!(matches!(content, Content::Omitted { .. }), "{content:?}");
        assert_eq!(store.read(&content), None);
    }
    assert!(matches!(
        store.put(b"1234").expect("put"),
        Content::Stored { .. }
    ));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn past_the_cap_the_oldest_contents_go_and_their_entries_stay() {
    let dir = dir("cap");
    let limits = Limits {
        total_bytes: 10,
        ..Limits::default()
    };
    let store = Store::open(dir.clone(), limits).expect("opens");
    let old = record(&store, "a.txt", "aaaaaaaa").expect("entry");
    std::thread::sleep(std::time::Duration::from_millis(20));
    let new = record(&store, "a.txt", "bbbbbbbb").expect("entry");
    assert_eq!(store.read(&old.after), None);
    assert!(store.read(&new.after).is_some());
    assert_eq!(store.entries().expect("read").len(), 2);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn two_writers_of_one_history_lose_nothing() {
    let dir = dir("two");
    store(&dir);
    let writers: Vec<_> = ["a", "b"]
        .into_iter()
        .map(|name| {
            let dir = dir.clone();
            std::thread::spawn(move || {
                let store = store(&dir);
                for n in 0..25 {
                    record(&store, name, &format!("{name}{n}"));
                }
            })
        })
        .collect();
    for writer in writers {
        writer.join().expect("finished");
    }
    let entries = store(&dir).entries().expect("read");
    let seqs: Vec<u64> = entries.iter().map(|e| e.seq).collect();
    assert_eq!(seqs, (1..=50).collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_log_that_cannot_be_read_is_left_and_not_started_over() {
    let dir = std::env::temp_dir().join(format!("viv-edits-s-unread-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("log.jsonl")).expect("made");
    assert!(Store::open(dir.clone(), Limits::default()).is_err());
    assert!(dir.join("log.jsonl").is_dir());
    let _ = std::fs::remove_dir_all(&dir);
}
