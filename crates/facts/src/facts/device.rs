//! A memory on a person's own device, kept the same as the account's. What is done here is also written down, sent on
//! when there is a connection, and only once all of it has gone does the account's copy take this one's place.

use rusqlite::{Connection, OptionalExtension as _, TransactionBehavior, params};
use serde::Serialize;
use serde_json::Value;

use super::store::{self, Sql};
use super::{Forgotten, Memory, when};
use crate::deeds::Deed;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS waiting (nth INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE, at INTEGER NOT NULL,
    offset INTEGER NOT NULL, deeds TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS refused (uid TEXT PRIMARY KEY) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS joined (id INTEGER PRIMARY KEY CHECK (id = 1), rev INTEGER NOT NULL, whole INTEGER NOT NULL);
";

/// Facts sent in one list. The service takes 200 deeds and a megabyte.
const AT_ONCE: usize = 100;
/// What the account's copy is made of. Its lists of deeds and its clock are its own.
const TABLES: [&str; 8] = [
    "entities", "names", "aliases", "facts", "gaps", "gone", "notes", "unsaid",
];

/// A list waiting to be sent, as the service takes it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct List {
    pub id: String,
    pub said_at: i64,
    pub offset: i64,
    pub deeds: Value,
}

fn wrong(why: impl std::error::Error + Send + Sync + 'static) -> rusqlite::Error {
    rusqlite::Error::ToSqlConversionFailure(Box::new(why))
}

fn write_down(conn: &Connection, id: &str, deeds: &[Deed]) -> Sql<()> {
    let now = when::now();
    conn.execute(
        "INSERT INTO waiting (id, at, offset, deeds) VALUES (?1, ?2, ?3, ?4)",
        params![
            id,
            now,
            (when::wall(now) - now) / 60_000,
            serde_json::to_string(deeds).map_err(wrong)?
        ],
    )?;
    Ok(())
}

impl Memory {
    /// Does `deeds` here, and writes down those that change something for the account, if this memory is kept the same
    /// as one there. What each said.
    ///
    /// # Errors
    /// The file could not be written.
    pub fn tell(&self, deeds: &[Deed]) -> Sql<Vec<Value>> {
        let id = uuid::Uuid::new_v4().to_string();
        // Written down first: a list the account does twice is done once, but one it never hears of is lost.
        if self.is_joined()? && !deeds.iter().all(Deed::looks) {
            write_down(&self.conn, &id, deeds)?;
        }
        deeds
            .iter()
            .enumerate()
            .map(|(at, deed)| deed.work(self, &id, at))
            .collect()
    }

    /// Whether it is kept the same as one in an account.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn is_joined(&self) -> Sql<bool> {
        self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = 'joined')",
            [],
            |r| r.get(0),
        )
    }

    /// From now on it is kept the same as the account's: all it holds is written down to be sent. Once.
    ///
    /// # Errors
    /// The file could not be written.
    pub fn join(&self) -> Sql<()> {
        if self.is_joined()? {
            return Ok(());
        }
        let (known, facts) = self.all()?;
        self.change(|conn| {
            conn.execute_batch(SCHEMA)?;
            conn.execute("INSERT INTO joined VALUES (1, 0, 0)", [])?;
            // All in one deed: only together can the ones known here be kept from being taken for each other.
            if !known.is_empty() {
                write_down(
                    conn,
                    &uuid::Uuid::new_v4().to_string(),
                    &[Deed::Meet { known }],
                )?;
            }
            for some in facts.chunks(AT_ONCE) {
                let deeds: Vec<Deed> = some
                    .iter()
                    .map(|fact| Deed::Keep {
                        fact: Box::new(fact.clone()),
                    })
                    .collect();
                write_down(conn, &uuid::Uuid::new_v4().to_string(), &deeds)?;
            }
            Ok(())
        })
    }

    /// It is this device's alone again. What it holds stays.
    ///
    /// # Errors
    /// The file could not be written.
    pub fn part(&self) -> Sql<()> {
        self.conn.execute_batch(
            "DROP TABLE IF EXISTS waiting; DROP TABLE IF EXISTS refused; DROP TABLE IF EXISTS joined;",
        )
    }

    /// The list to send next.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn next_list(&self) -> Sql<Option<List>> {
        self.conn
            .query_row(
                "SELECT id, at, offset, deeds FROM waiting ORDER BY nth LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, String>(3)?)),
            )
            .optional()?
            .map(|(id, said_at, offset, deeds)| {
                Ok(List {
                    id,
                    said_at,
                    offset,
                    deeds: serde_json::from_str(&deeds).map_err(wrong)?,
                })
            })
            .transpose()
    }

    /// The account did `list`, or will never take it (`replies` empty).
    ///
    /// # Errors
    /// The file could not be written.
    pub fn sent(&self, list: &List, replies: &[Value]) -> Sql<()> {
        self.change(|conn| {
            for (deed, reply) in list.deeds.as_array().into_iter().flatten().zip(replies) {
                if reply["kept"] == "refused"
                    && let Some(id) = deed["fact"]["id"].as_str()
                {
                    conn.execute("INSERT OR IGNORE INTO refused VALUES (?1)", [id])?;
                }
            }
            conn.execute("DELETE FROM waiting WHERE id = ?1", [&list.id])?;
            Ok(())
        })
    }

    /// The account's revision this holds.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn joined_at(&self) -> Sql<u64> {
        self.conn
            .query_row("SELECT rev FROM joined", [], |r| r.get(0))
    }

    /// Puts the account's copy, which is at `rev`, in this one's place, and gives back what was forgotten elsewhere.
    /// `None`, with nothing changed, when something was done here meanwhile, or when this one holds a fact the account
    /// neither has, asks about nor refused.
    ///
    /// # Errors
    /// The file could not be written, or `packed` is no memory.
    pub fn take_over(&mut self, packed: &[u8], rev: u64) -> Result<Option<Vec<Forgotten>>, String> {
        let theirs = Self::from_bytes(packed)?;
        let plain = theirs.plain()?;
        drop(theirs);
        // Beside this one, in the program's own memory: nothing of it is written anywhere else.
        self.conn
            .execute_batch("ATTACH ':memory:' AS theirs")
            .map_err(|e| e.to_string())?;
        let done = self
            .load_beside(&plain)
            .and_then(|()| self.swap(rev).map_err(|e| e.to_string()));
        self.conn
            .execute_batch("DETACH theirs")
            .map_err(|e| e.to_string())?;
        store::wipe_journal(&self.conn).map_err(|e| e.to_string())?;
        done
    }

    fn swap(&self, rev: u64) -> Sql<Option<Vec<Forgotten>>> {
        let tx = rusqlite::Transaction::new_unchecked(&self.conn, TransactionBehavior::Immediate)?;
        let count = |sql: &str| tx.query_row(sql, [], |r| r.get::<_, i64>(0));
        if count("SELECT count(*) FROM waiting")? > 0 {
            return Ok(None);
        }
        let first = count("SELECT count(*) FROM joined WHERE whole = 0")? > 0;
        if first
            && count(
                "SELECT count(*) FROM main.facts f WHERE uid NOT IN (SELECT uid FROM theirs.facts)
                   AND uid NOT IN (SELECT uid FROM refused) AND uid NOT IN (SELECT uid FROM theirs.gone)
                   AND NOT EXISTS (SELECT 1 FROM theirs.facts t WHERE t.text = f.text OR (t.slot IS f.slot AND t.value = f.value))
                   AND NOT EXISTS (SELECT 1 FROM theirs.gaps g WHERE instr(g.body, json_quote(f.text)) > 0)",
            )? > 0
        {
            return Ok(None);
        }
        let gone = tx
            .prepare(
                "SELECT uid, text, shown FROM main.facts WHERE uid IN (SELECT uid FROM theirs.gone)
                   AND uid NOT IN (SELECT uid FROM theirs.facts)",
            )?
            .query_map([], |r| {
                Ok(Forgotten {
                    id: r.get(0)?,
                    text: r.get(1)?,
                    words: r.get(2)?,
                })
            })?
            .collect::<Sql<_>>()?;
        // Another device draws the facts from its own notes.
        tx.execute(
            "UPDATE theirs.notes SET read = coalesce((SELECT read FROM main.notes n WHERE n.uid = theirs.notes.uid), 1)",
            [],
        )?;
        for table in TABLES {
            tx.execute(&format!("DELETE FROM main.{table}"), [])?;
            let columns: Vec<String> = tx
                .prepare("SELECT name FROM pragma_table_info(?1)")?
                .query_map([table], |r| r.get(0))?
                .collect::<Sql<_>>()?;
            let columns = columns.join(", ");
            tx.execute(
                &format!(
                    "INSERT INTO main.{table} ({columns}) SELECT {columns} FROM theirs.{table}"
                ),
                [],
            )?;
        }
        // Ahead of both, so nothing remembered by revision is taken for current.
        tx.execute(
            "UPDATE main.clock SET rev = max(rev, (SELECT rev FROM theirs.clock)) + 1",
            [],
        )?;
        tx.execute("UPDATE joined SET rev = ?1, whole = 1", [rev])?;
        tx.commit()?;
        Ok(Some(gone))
    }

    /// What the person said of how they like to work, for a coding agent: their rules, their preferences and what they
    /// use. Nothing else of a person's life is for it, so nothing else is ever read for it.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn ways_of_working(&self, chars: usize) -> Sql<String> {
        let facts = store::facts(
            &self.conn,
            "facts f WHERE f.subject = ?1 AND f.ended IS NULL AND f.private = 0 AND f.source = 3
               AND f.slot IN ('rule', 'prefers', 'uses') ORDER BY f.learned DESC LIMIT 100",
            [store::ME],
        )?;
        let mut text = String::new();
        for fact in facts {
            if text.chars().count() + fact.text.chars().count() + 3 <= chars {
                text.push_str("- ");
                text.push_str(&fact.text);
                text.push('\n');
            }
        }
        Ok(text)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::facts::{Answer, Ask};

    /// The account, as the service does it.
    struct Account(Memory, u64);

    impl Account {
        fn take(&mut self, m: &Memory) {
            while let Some(list) = m.next_list().unwrap() {
                let deeds: Vec<Deed> = serde_json::from_value(list.deeds.clone()).unwrap();
                let replies: Vec<Value> = deeds
                    .iter()
                    .enumerate()
                    .map(|(at, d)| d.work(&self.0, &list.id, at).unwrap())
                    .collect();
                self.1 += 1;
                m.sent(&list, &replies).unwrap();
            }
        }
        fn give(&self, m: &mut Memory) -> Option<Vec<Forgotten>> {
            m.take_over(&self.0.to_bytes().unwrap(), self.1).unwrap()
        }
    }

    fn say(text: &str, about: &str, slot: &str, value: &str) -> Vec<Deed> {
        serde_json::from_value(json!([{ "do": "remember",
            "args": { "text": text, "about": about, "slot": slot, "value": value },
            "heard": { "lines": [text] } }]))
        .unwrap()
    }

    fn found(m: &Memory, request: &str) -> Vec<String> {
        let ask = Ask {
            request,
            limit: 5,
            as_of: None,
        };
        let hits = m.recall(&ask).unwrap().hits;
        hits.into_iter().map(|h| h.text).collect()
    }

    #[test]
    fn two_devices_come_to_hold_the_same_and_ids_shown_before_still_work() {
        let (mut one, mut two) = (Memory::fresh().unwrap(), Memory::fresh().unwrap());
        let mut account = Account(Memory::fresh().unwrap(), 0);
        one.tell(&say("Meera lives in Pune", "Meera", "lives_in", "Pune"))
            .unwrap();
        one.join().unwrap();
        one.join().unwrap();
        two.join().unwrap();
        two.tell(&say(
            "Zubin is my cousin",
            "Zubin",
            "relationship",
            "cousin",
        ))
        .unwrap();
        let shown = two.latest(1).unwrap()[0].id.clone();
        for m in [&mut one, &mut two] {
            account.take(m);
            assert_eq!(account.give(m), Some(vec![]));
        }
        account.give(&mut one).unwrap();
        for m in [&one, &two] {
            assert_eq!(found(m, "where does Meera live"), ["Meera lives in Pune"]);
            assert_eq!(found(m, "who is Zubin"), ["Zubin is my cousin"]);
        }
        // Forgotten on one by the id it showed, it leaves the other, which can say what went.
        let forget: Vec<Deed> =
            serde_json::from_value(json!([{ "do": "forget", "args": { "id": shown } }])).unwrap();
        two.tell(&forget).unwrap();
        account.take(&two);
        let gone = account.give(&mut one).unwrap();
        assert_eq!(gone[0].text, "Zubin is my cousin");
        assert!(found(&one, "who is Zubin").is_empty());
    }

    #[test]
    fn nothing_done_here_is_written_over() {
        let mut m = Memory::fresh().unwrap();
        m.join().unwrap();
        let account = Account(Memory::fresh().unwrap(), 1);
        m.tell(&say("Meera lives in Pune", "Meera", "lives_in", "Pune"))
            .unwrap();
        assert_eq!(account.give(&mut m), None);
        // Nor, the first time, what the account somehow never got.
        let list = m.next_list().unwrap().unwrap();
        m.sent(&list, &[]).unwrap();
        assert_eq!(account.give(&mut m), None);
        assert_eq!(found(&m, "where does Meera live"), ["Meera lives in Pune"]);
    }

    #[test]
    fn a_question_raised_by_joining_is_answered_on_the_device() {
        let mut m = Memory::fresh().unwrap();
        let mut account = Account(Memory::fresh().unwrap(), 0);
        for (at, deed) in say("Priya is my manager", "Priya", "relationship", "manager")
            .iter()
            .enumerate()
        {
            deed.work(&account.0, "phone-list", at).unwrap();
        }
        m.tell(&say(
            "Priya is my sister",
            "Priya",
            "relationship",
            "sister",
        ))
        .unwrap();
        m.join().unwrap();
        account.take(&m);
        account.give(&mut m).unwrap();
        let gap = m.waiting().unwrap().unwrap();
        assert!(m.answer(&gap.id, &Answer::No).unwrap().is_some());
        assert_eq!(found(&m, "who is my sister"), ["Priya is my sister"]);
        assert_eq!(found(&m, "who is my manager"), ["Priya is my manager"]);
    }

    #[test]
    fn a_coding_agent_is_told_how_they_work_and_nothing_of_their_life() {
        let m = Memory::fresh().unwrap();
        for deeds in [
            say(
                "I prefer short commit messages",
                "me",
                "prefers",
                "short commit messages",
            ),
            say("I live in Pune", "me", "lives_in", "Pune"),
            say("Priya is my sister", "Priya", "relationship", "sister"),
            say("I have asthma", "me", "health", "asthma"),
        ] {
            m.tell(&deeds).unwrap();
        }
        assert_eq!(
            m.ways_of_working(1_000).unwrap(),
            "- I prefer short commit messages\n"
        );
    }
}
