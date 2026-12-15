//! Tests for `store.rs`.

use super::*;

#[test]
fn as_of_is_the_end_of_the_period() {
    use crate::parse_as_of;
    // 2026-03-31T23:59:59.999Z, 2026-03-15T23:59:59.999Z, 2026-12-31T23:59:59.999Z.
    assert_eq!(parse_as_of("2026-03"), Some(1_775_001_599_999));
    assert_eq!(parse_as_of("2026-03-15"), Some(1_773_619_199_999));
    assert_eq!(parse_as_of("2026-12"), Some(1_798_761_599_999));
    assert_eq!(parse_as_of("March"), None);
    assert_eq!(parse_as_of("2026-13"), None);
}

/// A corrected fact is closed, not lost: recall now finds the new one,
/// and recall as of before the correction finds the old.
#[tokio::test]
async fn a_closed_fact_drops_out_of_now_but_not_out_of_then() {
    let dir = std::env::temp_dir().join(format!(
        "vivianne_memstore_bitemporal_{}",
        uuid::Uuid::new_v4()
    ));
    let root = dir.to_string_lossy().to_string();
    let fact = |id: &str, text: &str, at: u64| MemoryEntry {
        id: id.into(),
        key: "editor".into(),
        text: text.into(),
        kind: "fact".into(),
        session_id: None,
        created_at: at,
        confidence: 1.0,
        access_count: 0,
        last_accessed_at: 0,
        embedding_model: None,
        user_wide: false,
    };
    insert_entry(
        &root,
        &fact("old", "The user's editor is Sublime Text", 1_000),
    )
    .await
    .unwrap();
    insert_entry(&root, &fact("new", "The user's editor is Neovim", 5_000))
        .await
        .unwrap();
    invalidate_entry(&root, "old", 5_000).await.unwrap();

    let now: Vec<String> = search_fts(&root, "editor", 10)
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.id)
        .collect();
    assert_eq!(now, vec!["new".to_string()]);
    let then: Vec<String> = search_fts_at(&root, "editor", 10, Some(3_000))
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.id)
        .collect();
    assert_eq!(then, vec!["old".to_string()]);
    assert_eq!(entry_count(&root).await.unwrap(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// An existing store is copied aside once, before the first open by a build that changes the layout; a new or current one is not.
#[test]
fn an_old_store_is_backed_up_once_before_the_upgrade() {
    let dir =
        std::env::temp_dir().join(format!("vivianne_memstore_backup_{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join(format!("memory.db.before-v{SCHEMA_VERSION}"));
    // Nothing stored yet: nothing to keep.
    let fresh = Connection::open(dir.join("fresh.db")).unwrap();
    backup_before_upgrade(&fresh, &dir);
    assert!(!target.exists());
    // An old store with a fact in it.
    let old = Connection::open(dir.join("memory.db")).unwrap();
    old.execute_batch("CREATE TABLE memories (id TEXT PRIMARY KEY, text TEXT); INSERT INTO memories VALUES ('a', 'kept');").unwrap();
    backup_before_upgrade(&old, &dir);
    assert!(target.exists(), "a copy is made");
    let copy = Connection::open(&target).unwrap();
    assert_eq!(
        copy.query_row("SELECT text FROM memories WHERE id = 'a'", [], |r| r
            .get::<_, String>(0))
            .unwrap(),
        "kept"
    );
    drop(copy);
    // Done once: a later change to the live store does not overwrite the copy.
    old.execute("UPDATE memories SET text = 'changed'", [])
        .unwrap();
    backup_before_upgrade(&old, &dir);
    assert_eq!(
        Connection::open(&target)
            .unwrap()
            .query_row("SELECT text FROM memories", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "kept"
    );
    // Already current: no copy.
    std::fs::remove_file(&target).unwrap();
    old.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))
        .unwrap();
    backup_before_upgrade(&old, &dir);
    assert!(!target.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A fact is placed in time by when it happened when that is known, and by when it was learned otherwise.
#[tokio::test]
async fn a_time_window_uses_when_it_happened_before_when_it_was_learned() {
    let dir =
        std::env::temp_dir().join(format!("vivianne_memstore_window_{}", uuid::Uuid::new_v4()));
    let root = dir.to_string_lossy().to_string();
    let fact = |id: &str, at: u64| MemoryEntry {
        id: id.into(),
        key: id.into(),
        text: format!("fact {id}"),
        kind: "episodic".into(),
        session_id: None,
        created_at: at,
        confidence: 1.0,
        access_count: 0,
        last_accessed_at: 0,
        embedding_model: None,
        user_wide: false,
    };
    insert_entry(&root, &fact("learned_inside", 5_000))
        .await
        .unwrap();
    insert_entry(&root, &fact("learned_outside", 50_000))
        .await
        .unwrap();
    // Learned long after the window, but it happened inside it.
    insert_entry(&root, &fact("happened_inside", 90_000))
        .await
        .unwrap();
    // Learned inside the window, but it happened long before.
    insert_entry(&root, &fact("happened_outside", 6_000))
        .await
        .unwrap();
    with_conn(&root, |c| {
        c.execute(
            "UPDATE memories SET occurred_at = 4000 WHERE id = 'happened_inside'",
            [],
        )
        .map_err(|e| e.to_string())?;
        c.execute(
            "UPDATE memories SET occurred_at = 100 WHERE id = 'happened_outside'",
            [],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })
    .unwrap();
    let ids: Vec<String> = entries_in_window(&root, 1_000, 10_000, 10)
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.id)
        .collect();
    assert_eq!(
        ids,
        vec!["learned_inside".to_string(), "happened_inside".to_string()],
        "newest first by the time it counts as"
    );
    let times = times_of(
        &root,
        &["happened_inside".to_string(), "learned_outside".to_string()],
    )
    .await
    .unwrap();
    assert_eq!(
        (times["happened_inside"], times["learned_outside"]),
        (4_000, 50_000)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Memory panel's list shows what's believed now, and forgetting or
/// correcting one memory touches that one only.
#[tokio::test]
async fn the_list_shows_live_memories_and_edits_touch_one() {
    let dir = std::env::temp_dir().join(format!("vivianne_memstore_list_{}", uuid::Uuid::new_v4()));
    let root = dir.to_string_lossy().to_string();
    let fact = |id: &str, text: &str, at: u64| MemoryEntry {
        id: id.into(),
        key: id.into(),
        text: text.into(),
        kind: "fact".into(),
        session_id: None,
        created_at: at,
        confidence: 1.0,
        access_count: 0,
        last_accessed_at: 0,
        embedding_model: None,
        user_wide: false,
    };
    insert_entry(&root, &fact("a", "likes tea", 1_000))
        .await
        .unwrap();
    insert_entry(&root, &fact("b", "uses Windows", 2_000))
        .await
        .unwrap();
    insert_entry(&root, &fact("c", "used to use Linux", 500))
        .await
        .unwrap();
    invalidate_entry(&root, "c", 900).await.unwrap();

    let ids: Vec<String> = list_live(&root, 50)
        .await
        .unwrap()
        .into_iter()
        .map(|e| e.id)
        .collect();
    assert_eq!(
        ids,
        vec!["b", "a"],
        "newest first, and a closed fact is not listed"
    );

    update_entry_text(&root, "a", "likes green tea")
        .await
        .unwrap();
    delete_entry(&root, "b").await.unwrap();
    let left = list_live(&root, 50).await.unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].text, "likes green tea");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fts_query_ors_meaningful_tokens() {
    assert_eq!(
        build_fts_query("Tesla, electric!! car?").as_deref(),
        Some("\"tesla\" OR \"electric\" OR \"car\"")
    );
    assert_eq!(
        build_fts_query("What is the name of my car? my CAR").as_deref(),
        Some("\"name\" OR \"car\"")
    );
    assert_eq!(build_fts_query("what is it"), None);
}

/// A question in plain words finds the memory that answers it, ahead of
/// one that shares only a common word.
#[tokio::test]
async fn a_plain_question_finds_its_memory() {
    let dir = std::env::temp_dir().join(format!(
        "vivianne_memstore_question_{}",
        uuid::Uuid::new_v4()
    ));
    let root = dir.to_string_lossy().to_string();
    let mut a = test_entry("a", "fact", 1);
    a.text = "I adopted a beagle called Max last spring".into();
    let mut b = test_entry("b", "fact", 2);
    b.text = "The spring release ships on Friday".into();
    insert_entry(&root, &a).await.unwrap();
    insert_entry(&root, &b).await.unwrap();
    let hits = search_fts(&root, "What breed is the dog I adopted, Max?", 5)
        .await
        .unwrap();
    assert_eq!(hits.first().map(|e| e.id.as_str()), Some("a"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fts_query_empty_for_pure_punctuation() {
    assert_eq!(build_fts_query("??? !!!"), None);
}

#[test]
fn cosine_identical_vectors_is_one() {
    let v = vec![1.0_f32, 2.0, 3.0];
    assert!((cosine(&v, &v) - 1.0).abs() < 1e-6);
}

#[test]
fn cosine_orthogonal_vectors_is_zero() {
    assert!((cosine(&[1.0, 0.0], &[0.0, 1.0]) - 0.0).abs() < 1e-6);
}

#[test]
fn embedding_roundtrips_through_bytes() {
    let v = vec![0.5_f32, -1.25, 3.0];
    assert_eq!(decode_embedding(&encode_embedding(&v)), v);
}

/// Real end-to-end check against a temp-dir SQLite file: proves the
/// bundled sqlite3 build actually has FTS5 compiled in (not guaranteed
/// by `cargo check` — CREATE VIRTUAL TABLE ... USING fts5 only fails at
/// runtime if it's missing) and that BM25 ranks a strong lexical match
/// above an unrelated entry.
#[tokio::test]
async fn fts5_is_available_and_ranks_relevant_entry_first() {
    let dir = std::env::temp_dir().join(format!("vivianne_memstore_test_{}", uuid::Uuid::new_v4()));
    let root = dir.to_string_lossy().to_string();

    let tesla = MemoryEntry {
        id: "e1".into(),
        key: "car".into(),
        text: "The user drives a Tesla Model 3".into(),
        kind: "fact".into(),
        session_id: None,
        created_at: 1,
        confidence: 1.0,
        access_count: 0,
        last_accessed_at: 0,
        embedding_model: None,
        user_wide: false,
    };
    let weather = MemoryEntry {
        id: "e2".into(),
        key: "weather".into(),
        text: "It was raining heavily yesterday".into(),
        kind: "fact".into(),
        session_id: None,
        created_at: 2,
        confidence: 1.0,
        access_count: 0,
        last_accessed_at: 0,
        embedding_model: None,
        user_wide: false,
    };
    insert_entry(&root, &tesla).await.expect("insert tesla");
    insert_entry(&root, &weather).await.expect("insert weather");

    let results = search_fts(&root, "Tesla", 5)
        .await
        .expect("fts5 search should not error");
    assert_eq!(results.first().map(|e| e.id.as_str()), Some("e1"));

    let _ = std::fs::remove_dir_all(&dir);
}

/// A pre-existing `entries.jsonl` (the old flat-file store) is copied
/// into `memories` the first time the db is opened, so upgrading
/// existing users doesn't silently lose their remembered facts.
#[tokio::test]
async fn migrates_existing_jsonl_entries_into_sqlite_on_first_open() {
    let dir = std::env::temp_dir().join(format!(
        "vivianne_memstore_migrate_{}",
        uuid::Uuid::new_v4()
    ));
    let mem_dir = memory_dir(&dir.to_string_lossy());
    std::fs::create_dir_all(&mem_dir).unwrap();
    let entry = MemoryEntry {
        id: "legacy1".into(),
        key: "legacy".into(),
        text: "Migrated from the old JSONL store".into(),
        kind: "fact".into(),
        session_id: None,
        created_at: 42,
        confidence: 1.0,
        access_count: 0,
        last_accessed_at: 0,
        embedding_model: None,
        user_wide: false,
    };
    std::fs::write(
        mem_dir.join("entries.jsonl"),
        format!("{}\n", serde_json::to_string(&entry).unwrap()),
    )
    .unwrap();

    let root = dir.to_string_lossy().to_string();
    let all = all_entries(&root)
        .await
        .expect("all_entries should trigger migration on open");
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].id, "legacy1");

    let _ = std::fs::remove_dir_all(&dir);
}

fn test_entry(id: &str, kind: &str, created_at: u64) -> MemoryEntry {
    MemoryEntry {
        id: id.into(),
        key: id.into(),
        text: format!("entry {id}"),
        kind: kind.into(),
        session_id: None,
        created_at,
        confidence: 1.0,
        access_count: 0,
        last_accessed_at: 0,
        embedding_model: None,
        user_wide: false,
    }
}

#[tokio::test]
async fn count_since_and_entries_since_filter_by_kind_and_time() {
    let dir =
        std::env::temp_dir().join(format!("vivianne_memstore_since_{}", uuid::Uuid::new_v4()));
    let root = dir.to_string_lossy().to_string();

    insert_entry(&root, &test_entry("a1", "auto", 10))
        .await
        .unwrap();
    insert_entry(&root, &test_entry("a2", "auto", 20))
        .await
        .unwrap();
    insert_entry(&root, &test_entry("a3", "auto", 30))
        .await
        .unwrap();
    insert_entry(&root, &test_entry("f1", "fact", 25))
        .await
        .unwrap();

    assert_eq!(count_since(&root, "auto", 15).await.unwrap(), 2);
    assert_eq!(count_since(&root, "auto", 0).await.unwrap(), 3);
    assert_eq!(count_since(&root, "fact", 0).await.unwrap(), 1);

    let since = entries_since(&root, "auto", 15, 10).await.unwrap();
    assert_eq!(
        since.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
        vec!["a2", "a3"]
    );

    let capped = entries_since(&root, "auto", 0, 1).await.unwrap();
    assert_eq!(capped.len(), 1);
    assert_eq!(capped[0].id, "a1");

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn recent_by_kind_orders_newest_first_and_respects_limit() {
    let dir =
        std::env::temp_dir().join(format!("vivianne_memstore_recent_{}", uuid::Uuid::new_v4()));
    let root = dir.to_string_lossy().to_string();

    insert_entry(&root, &test_entry("p1", "persona", 10))
        .await
        .unwrap();
    insert_entry(&root, &test_entry("p2", "persona", 30))
        .await
        .unwrap();
    insert_entry(&root, &test_entry("p3", "persona", 20))
        .await
        .unwrap();

    let recent = recent_by_kind(&root, "persona", 2).await.unwrap();
    assert_eq!(
        recent.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
        vec!["p2", "p3"]
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn scene_summary_groups_and_counts_tagged_entries() {
    let dir =
        std::env::temp_dir().join(format!("vivianne_memstore_scenes_{}", uuid::Uuid::new_v4()));
    let root = dir.to_string_lossy().to_string();

    insert_entry_with_scene(
        &root,
        &test_entry("e1", "episodic", 10),
        Some("trip planning"),
    )
    .await
    .unwrap();
    insert_entry_with_scene(
        &root,
        &test_entry("e2", "episodic", 20),
        Some("trip planning"),
    )
    .await
    .unwrap();
    insert_entry_with_scene(&root, &test_entry("e3", "episodic", 30), Some("debugging"))
        .await
        .unwrap();
    insert_entry(&root, &test_entry("e4", "episodic", 40))
        .await
        .unwrap(); // no scene

    let scenes = scene_summary(&root, 10).await.unwrap();
    assert_eq!(scenes.len(), 2);
    // "debugging" has the most recent member (created_at=30) so it ranks first.
    assert_eq!(scenes[0], ("debugging".to_string(), 1));
    assert_eq!(scenes[1], ("trip planning".to_string(), 2));

    let _ = std::fs::remove_dir_all(&dir);
}

#[path = "store_vector_tests.rs"]
mod vector;
