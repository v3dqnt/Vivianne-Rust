//! Taking in what an older memory held, once.

use super::notes::{self, NewNote};
use super::store::Sql;
use super::{Kept, Memory, New, keep};

/// One thing an older memory held, under its own id, so a Forget button in an old conversation still works.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)] // read once, and most are the large one or few
pub enum Past {
    Fact { id: String, new: New },
    Note(NewNote),
}

impl Memory {
    /// Takes in what `read` gives, unless that was done before. All of it, or none, and then the next opening tries
    /// again. How many were kept.
    ///
    /// # Errors
    /// The file could not be written.
    pub fn take_in(&self, read: impl FnOnce() -> Result<Vec<Past>, String>) -> Sql<usize> {
        self.change(|conn| {
            let done: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            if done > 0 {
                return Ok(0);
            }
            let past = match read() {
                Ok(past) => past,
                Err(why) => {
                    log::warn!("[memory] the older memory was not taken in: {why}");
                    return Ok(0);
                }
            };
            let mut kept = 0;
            for one in past {
                match one {
                    Past::Fact { id, new } => {
                        if let Kept::Saved { id: made, .. } = keep(conn, &new)? {
                            conn.execute(
                                "UPDATE OR IGNORE facts SET uid = ?1 WHERE uid = ?2",
                                [&id, &made],
                            )?;
                            kept += 1;
                        }
                    }
                    Past::Note(note) => kept += usize::from(notes::add(conn, &note)?),
                }
            }
            conn.execute_batch("PRAGMA user_version = 1")?;
            Ok(kept)
        })
    }
}
