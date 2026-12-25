//! A whole memory as bytes, for a host that keeps no disk. Only bytes this module wrote are ever opened: a database
//! file made by someone else could be built to harm whoever opens it.

use std::io::{Read as _, Write as _};
use std::ptr::NonNull;

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use rusqlite::serialize::OwnedData;
use rusqlite::{Connection, DatabaseName, OptionalExtension as _, ffi};

use crate::facts::Memory;

/// The most a memory may unpack to.
const MOST: u64 = 64 * 1024 * 1024;
const NO_ROOM: &str = "there is no room for this memory";
/// How long a finished list of deeds is remembered.
const KEPT_MS: i64 = 30 * 24 * 60 * 60 * 1000;

impl Memory {
    /// An empty memory that is only in the program's own memory.
    ///
    /// # Errors
    /// The database engine refused.
    pub fn fresh() -> rusqlite::Result<Self> {
        Self::on(Connection::open_in_memory()?)
    }

    /// The memory [`Memory::to_bytes`] wrote.
    ///
    /// # Errors
    /// The bytes are not such a memory.
    pub fn from_bytes(packed: &[u8]) -> Result<Self, String> {
        let mut plain = Vec::new();
        GzDecoder::new(packed)
            .take(MOST + 1)
            .read_to_end(&mut plain)
            .map_err(|e| e.to_string())?;
        if plain.len() as u64 > MOST {
            return Err("this memory is too large".to_owned());
        }
        let mut conn = Connection::open_in_memory().map_err(|e| e.to_string())?;
        journalless(&mut plain);
        let data = owned(&plain).ok_or(NO_ROOM)?;
        conn.deserialize(DatabaseName::Main, data, false)
            .map_err(|e| e.to_string())?;
        Self::on(conn).map_err(|e| e.to_string())
    }

    /// Loads `plain` in place of the empty database attached as `theirs`.
    pub(crate) fn load_beside(&mut self, plain: &[u8]) -> Result<(), String> {
        let data = owned(plain).ok_or(NO_ROOM)?;
        self.conn_mut()
            .deserialize(DatabaseName::Attached("theirs"), data, false)
            .map_err(|e| e.to_string())
    }

    pub(crate) fn plain(&self) -> Result<Vec<u8>, String> {
        let data = self
            .conn()
            .serialize(DatabaseName::Main)
            .map_err(|e| e.to_string())?;
        let mut plain = data.to_vec();
        journalless(&mut plain);
        Ok(plain)
    }

    /// # Errors
    /// The memory could not be read.
    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let plain = self.plain()?;
        let mut out = GzEncoder::new(Vec::new(), Compression::fast());
        out.write_all(&plain).map_err(|e| e.to_string())?;
        out.finish().map_err(|e| e.to_string())
    }

    /// What was said back to the list of deeds `id`, if it was done before.
    ///
    /// # Errors
    /// The memory could not be read.
    pub fn done(&self, id: &str) -> rusqlite::Result<Option<String>> {
        self.conn()
            .query_row("SELECT reply FROM deeds WHERE id = ?1", [id], |r| r.get(0))
            .optional()
    }

    /// Marks the list of deeds `id` as done, and lets go of old marks: a device tries again within minutes or days,
    /// not months.
    ///
    /// # Errors
    /// The memory could not be written.
    pub fn did(&self, id: &str, reply: &str, at: i64) -> rusqlite::Result<()> {
        self.conn()
            .execute("DELETE FROM deeds WHERE at < ?1", [at - KEPT_MS])?;
        self.conn().execute(
            "INSERT OR REPLACE INTO deeds VALUES (?1, ?2, ?3)",
            rusqlite::params![id, reply, at],
        )?;
        Ok(())
    }

    /// Empties what was said back to earlier lists, which may tell what is now forgotten. They still count as done.
    ///
    /// # Errors
    /// The memory could not be written.
    pub fn hush(&self) -> rusqlite::Result<()> {
        self.conn().execute("UPDATE deeds SET reply = '[]'", [])?;
        Ok(())
    }

    /// Forgets every fact that says exactly `text`, for a device whose ids differ. How many.
    ///
    /// # Errors
    /// The memory could not be written.
    pub fn unsay(&self, text: &str) -> rusqlite::Result<usize> {
        let ids: Vec<String> = self
            .conn()
            .prepare("SELECT uid FROM facts WHERE text = ?1")?
            .query_map([text.trim()], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for id in &ids {
            let _ = self.forget_one(id)?;
        }
        Ok(ids.len())
    }

    /// How many rows this connection has changed, to tell whether there is anything new to store.
    #[must_use]
    pub fn changes(&self) -> u64 {
        self.conn().total_changes()
    }
}

/// A copy the database engine may keep and grow, which has to come from its own allocator.
#[allow(unsafe_code)]
fn owned(plain: &[u8]) -> Option<OwnedData> {
    let size = u64::try_from(plain.len()).ok().filter(|s| *s > 0)?;
    // SAFETY: `sqlite3_malloc64` gives `size` writable bytes or null, which `NonNull` turns away; the copy fills all
    // of them, and `OwnedData` frees them with SQLite's own `free`.
    unsafe {
        let room = NonNull::new(ffi::sqlite3_malloc64(size).cast::<u8>())?;
        std::ptr::copy_nonoverlapping(plain.as_ptr(), room.as_ptr(), plain.len());
        Some(OwnedData::from_raw_nonnull(room, plain.len()))
    }
}

/// Bytes 18 and 19 of the header say 2 for a file kept with a write-ahead journal, which one in memory cannot have.
fn journalless(plain: &mut [u8]) {
    if let Some(versions) = plain.get_mut(18..20) {
        versions.fill(1);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use crate::facts::{About, Ask, Memory, New, Source};

    fn lives(name: &str, city: &str) -> New {
        New {
            about: About::Named {
                name: name.to_owned(),
                kind: "person".to_owned(),
                hint: None,
            },
            of: None,
            slot: Some("lives_in".to_owned()),
            value: city.to_owned(),
            text: format!("{name} lives in {city}"),
            source: Source::Said,
            began: None,
            ended: None,
            learned: None,
            evidence: None,
        }
    }

    fn first(m: &Memory, request: &str) -> String {
        let ask = Ask {
            request,
            limit: 3,
            as_of: None,
        };
        m.recall(&ask).unwrap().hits[0].text.clone()
    }

    #[test]
    fn a_memory_goes_to_bytes_and_back_and_goes_on() {
        let path = std::env::temp_dir().join(format!("facts-{}.db", uuid::Uuid::new_v4()));
        let disk = Memory::open(&path).unwrap();
        disk.remember(lives("Zubin", "Leeds")).unwrap();
        let there = Memory::from_bytes(&disk.to_bytes().unwrap()).unwrap();
        assert_eq!(
            first(&there, "where does Zubin live"),
            "Zubin lives in Leeds"
        );
        there.remember(lives("Zubin", "York")).unwrap();
        there.remember(lives("Meera", "Pune")).unwrap();
        let again = Memory::from_bytes(&there.to_bytes().unwrap()).unwrap();
        assert_eq!(
            first(&again, "where does Zubin live"),
            "Zubin lives in York"
        );
        assert_eq!(
            first(&again, "where does Meera live"),
            "Meera lives in Pune"
        );
        drop(disk);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn what_was_forgotten_is_not_in_the_bytes() {
        let m = Memory::fresh().unwrap();
        m.remember(lives("Zubin", "Leeds")).unwrap();
        let ask = Ask {
            request: "where does Zubin live",
            limit: 3,
            as_of: None,
        };
        let id = m.recall(&ask).unwrap().hits[0].id.clone();
        assert!(m.forget(&id).unwrap());
        let plain = m.conn().serialize(rusqlite::DatabaseName::Main).unwrap();
        assert!(!plain.to_vec().windows(5).any(|w| w == b"Leeds"));
    }

    #[test]
    fn reading_changes_nothing() {
        let m = Memory::fresh().unwrap();
        m.remember(lives("Zubin", "Leeds")).unwrap();
        let m = Memory::from_bytes(&m.to_bytes().unwrap()).unwrap();
        let before = m.changes();
        first(&m, "where does Zubin live");
        assert_eq!(m.changes(), before);
    }

    #[test]
    fn other_bytes_are_refused() {
        assert!(Memory::from_bytes(b"not a memory").is_err());
    }
}
