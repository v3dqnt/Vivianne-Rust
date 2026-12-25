//! The memory older builds kept (`memory.db`, `entries.jsonl`, `persona.md`): read once into the new one, then left as
//! a backup that what is forgotten is taken out of.

use std::path::Path;

use rusqlite::{Connection, OpenFlags};

use crate::facts::{About, Forgotten, New, NewNote, Past, Source};

pub(crate) const FILE: &str = "memory.db";

/// What the older memory in `dir` held that was still true. `person` when it is the person's own.
pub(crate) fn read(dir: &Path, person: bool) -> Result<Vec<Past>, String> {
    let file = dir.join(FILE);
    if !file.exists() {
        return Ok(Vec::new());
    }
    let failed = |e: rusqlite::Error| e.to_string();
    let conn =
        Connection::open_with_flags(&file, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(failed)?;
    let has = |column: &str| {
        conn.prepare(&format!("SELECT {column} FROM memories LIMIT 0"))
            .is_ok()
    };
    let mut live = String::from("1");
    for column in ["invalid_at", "archived_at"] {
        if has(column) {
            live = format!("{live} AND {column} IS NULL");
        }
    }
    let mut rows = conn
        .prepare(&format!(
            "SELECT id, key, text, kind, session_id, created_at FROM memories WHERE {live} ORDER BY created_at"
        ))
        .map_err(failed)?;
    rows.query_map([], |r| {
        Ok(past(
            r.get(0)?,
            &r.get::<_, String>(1)?,
            r.get(2)?,
            &r.get::<_, String>(3)?,
            r.get(4)?,
            r.get(5)?,
            person,
        ))
    })
    .map_err(failed)?
    .collect::<Result<_, _>>()
    .map_err(failed)
}

fn past(
    id: String,
    key: &str,
    text: String,
    kind: &str,
    thread: Option<String>,
    at: i64,
    person: bool,
) -> Past {
    // What a model drew out by itself is filed under its kind and the words.
    let drawn = key.starts_with("instruction_") || matches!(kind, "persona" | "episodic");
    let (slot, source) = match kind {
        "preference" => (Some("prefers"), Source::Said),
        "decision" => (Some("decided"), Source::Said),
        "convention" | "instruction" => (Some("rule"), Source::Said),
        "fact" | "correction" => (None, Source::Said),
        "app" => (None, Source::Seen),
        "persona" | "episodic" => (None, Source::Inferred),
        _ => {
            return Past::Note(NewNote {
                id,
                thread,
                asked: String::new(),
                text,
                at,
                read: true,
            });
        }
    };
    let web = text.contains("[from: http://") || text.contains("[from: https://");
    let source = if drawn {
        Source::Inferred
    } else if web {
        Source::Seen
    } else {
        source
    };
    Past::Fact {
        id,
        new: New {
            about: About::Me,
            of: None,
            slot: slot.map(str::to_owned),
            value: text.clone(),
            text,
            source,
            began: Some(at),
            ended: None,
            learned: Some(at),
            evidence: Some(
                if person {
                    "an older memory"
                } else {
                    "an older memory of this project"
                }
                .to_owned(),
            ),
        },
    }
}

/// Takes what was forgotten out of the older files in `dir`: the memory by its id, and any that says the same.
pub(crate) fn forget(dir: &Path, gone: &Forgotten) -> Result<(), String> {
    let words = gone.words.to_lowercase();
    let holds = |text: &str| !words.trim().is_empty() && text.to_lowercase().contains(&words);
    let Ok(files) = std::fs::read_dir(dir) else {
        return Ok(());
    };
    for file in files.flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        // The database and the copies made before it was changed.
        if name == FILE || name.starts_with("memory.db.before") {
            rows(&file.path(), &gone.id, &words).map_err(|e| e.to_string())?;
        } else if name == "entries.jsonl" || name == "persona.md" {
            let text = std::fs::read_to_string(file.path()).map_err(|e| e.to_string())?;
            let mut left = String::with_capacity(text.len());
            for line in text.lines() {
                if !holds(line) && !line.contains(&gone.id) {
                    left.push_str(line);
                    left.push('\n');
                }
            }
            if left.len() < text.len() {
                let beside = file.path().with_extension("tmp");
                std::fs::write(&beside, left)
                    .and_then(|()| std::fs::rename(&beside, file.path()))
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

fn rows(file: &Path, id: &str, words: &str) -> rusqlite::Result<()> {
    let conn = Connection::open(file)?;
    conn.busy_timeout(std::time::Duration::from_secs(2))?;
    let found: i64 = conn.query_row(
        "SELECT count(*) FROM memories WHERE id = ?1 OR (?2 <> '' AND instr(lower(text), ?2) > 0)",
        [id, words],
        |r| r.get(0),
    )?;
    if found == 0 {
        return Ok(());
    }
    // Its indexes need an extension this build no longer has, and nothing searches it any more.
    let triggers: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'trigger'")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for trigger in triggers {
        conn.execute_batch(&format!(
            "DROP TRIGGER IF EXISTS \"{}\"",
            trigger.replace('"', "\"\"")
        ))?;
    }
    conn.execute(
        "DELETE FROM memories WHERE id = ?1 OR (?2 <> '' AND instr(lower(text), ?2) > 0)",
        [id, words],
    )?;
    let _ = conn.execute_batch("INSERT INTO memories_fts(memories_fts) VALUES ('rebuild')");
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;")
}

#[cfg(test)]
mod tests {
    use crate::state::{dir, enable};
    use crate::{search, stores};
    use rusqlite::Connection;

    const OLD: &str = "CREATE TABLE memories (id TEXT PRIMARY KEY, key TEXT, text TEXT, kind TEXT, session_id TEXT, created_at INTEGER, invalid_at INTEGER, archived_at INTEGER);
        INSERT INTO memories VALUES
        ('id-pref-1', 'preference_a', 'Prefers short replies about zithers', 'preference', NULL, 1700000000000, NULL, NULL),
        ('id-web-01', 'fact_b', 'The zither API needs v2 [from: https://a.test]', 'fact', NULL, 1700000000001, NULL, NULL),
        ('id-drawn1', 'instruction_c', 'Always tune zithers first', 'instruction', NULL, 1700000000002, NULL, NULL),
        ('id-gone-1', 'fact_d', 'The old zither was sold', 'fact', NULL, 1700000000003, 1700000000004, NULL),
        ('id-auto-1', 'auto_e', 'Asked: fix the zither. Result: done', 'auto', 't1', 1700000000005, NULL, NULL);";

    #[tokio::test]
    async fn an_older_memory_is_taken_in_once_and_forgotten_in_both() {
        let root = "old-memory";
        let dir = dir(root);
        std::fs::create_dir_all(&dir).unwrap();
        for file in ["memory.db", "memory.db.before-v2"] {
            Connection::open(dir.join(file))
                .unwrap()
                .execute_batch(OLD)
                .unwrap();
        }
        std::fs::write(
            dir.join("entries.jsonl"),
            "{\"id\":\"id-pref-1\"}\n{\"id\":\"x\"}\n",
        )
        .unwrap();
        enable(root).await.unwrap();

        let all = search::search(root, "zither").await;
        let from = |id: &str| all.iter().find(|l| l.id == id).map(|l| l.from);
        assert_eq!(from("id-pref-1"), Some("said"));
        assert_eq!(from("id-web-01"), Some("read"));
        assert_eq!(from("id-drawn1"), Some("guessed"));
        assert_eq!(from("id-auto-1"), Some("conversation"));
        assert_eq!(from("id-gone-1"), None);
        // Only what the person said stands.
        let block = crate::agent::core_block(root).await.unwrap();
        assert!(
            block.contains("short replies") && !block.contains("tune zithers"),
            "{block}"
        );

        stores::forget_id(root, "id-pref-1").await.unwrap();
        assert!(
            !search::search(root, "zither")
                .await
                .iter()
                .any(|l| l.id == "id-pref-1")
        );
        for file in ["memory.db", "memory.db.before-v2"] {
            let left: i64 = Connection::open(dir.join(file))
                .unwrap()
                .query_row(
                    "SELECT count(*) FROM memories WHERE id = 'id-pref-1'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(left, 0, "{file}");
        }
        assert_eq!(
            std::fs::read_to_string(dir.join("entries.jsonl")).unwrap(),
            "{\"id\":\"x\"}\n"
        );
        assert!(stores::purge(root).await.unwrap() && !dir.exists());
    }
}
