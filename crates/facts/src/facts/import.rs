//! Taking in what another memory held, under its own ids: an older one of this device's, once, or a device's into the
//! account's.

use serde::{Deserialize, Serialize};

use super::notes::{self, NewNote};
use super::store::{self, ME, Sql};
use super::{About, Fact, Kept, Memory, New, gaps, keep, people, whose};
use crate::defense;

/// One thing an older memory held, under its own id, so a Forget button in an old conversation still works.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)] // read once, and most are the large one or few
pub enum Past {
    Fact { id: String, new: New },
    Note(NewNote),
}

/// Someone or something another memory knows, to be found here or added.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Known {
    pub id: String,
    pub kind: String,
    /// The first is the one it is shown by.
    pub names: Vec<String>,
    /// Who they are to the person: "sister".
    #[serde(default)]
    pub is: Option<String>,
}

/// A fact with the id it has elsewhere.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Brought {
    pub id: String,
    pub new: New,
}

/// Longest name taken from elsewhere.
const LONGEST: usize = 200;

fn proper(id: &str) -> bool {
    (8..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// Keeps a fact under the id it had.
fn brought(conn: &rusqlite::Connection, id: &str, new: &New) -> Sql<Kept> {
    if store::by_id(conn, id)?.is_some() {
        return Ok(Kept::Known(id.to_owned()));
    }
    let kept = keep(conn, new)?;
    Ok(match kept {
        Kept::Saved {
            id: made,
            closed,
            ask,
        } if proper(id) => {
            for (table, column) in [("facts", "uid"), ("facts", "replaced_by")] {
                conn.execute(
                    &format!("UPDATE {table} SET {column} = ?1 WHERE {column} = ?2"),
                    [id, &made],
                )?;
            }
            Kept::Saved {
                id: id.to_owned(),
                closed,
                ask,
            }
        }
        kept => kept,
    })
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
                kept += usize::from(match one {
                    Past::Fact { id, new } => {
                        matches!(brought(conn, &id, &new)?, Kept::Saved { .. })
                    }
                    Past::Note(note) => notes::add(conn, &note)?,
                });
            }
            conn.execute_batch("PRAGMA user_version = 1")?;
            Ok(kept)
        })
    }

    /// Keeps a fact under the id it has elsewhere.
    ///
    /// # Errors
    /// The file could not be written.
    pub fn bring(&self, fact: &Brought) -> Sql<Kept> {
        self.change(|conn| brought(conn, &fact.id, &fact.new))
    }

    /// Who each of these is here: found by who they are and their name, or added under the id they have. Two of them
    /// are never made one, and where it is not sure that one is someone known here, that is asked. `None` for one with
    /// no name.
    ///
    /// # Errors
    /// The file could not be written.
    pub fn meet(&self, all: &[Known]) -> Sql<Vec<Option<String>>> {
        self.change(|conn| {
            let mut here: Vec<Option<i64>> = all
                .iter()
                .map(|k| people::from_uid(conn, &k.id))
                .collect::<Sql<_>>()?;
            for (at, one) in all.iter().enumerate() {
                if here[at].is_none() {
                    here[at] = met(conn, one, &here)?;
                    if let Some(id) = here[at].filter(|_| proper(&one.id)) {
                        people::also_known(conn, &one.id, id)?;
                    }
                }
            }
            here.into_iter()
                .map(|id| id.map(|id| people::uid(conn, id)).transpose())
                .collect()
        })
    }

    /// The fact with this id.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn one(&self, id: &str) -> Sql<Option<Brought>> {
        store::by_id(&self.conn, id)?
            .map(|f| self.bringable(f))
            .transpose()
    }

    fn knowing(&self, id: i64) -> Sql<Known> {
        let shown = people::name(&self.conn, id)?;
        let norm = people::norm(&shown);
        let mut names = vec![shown];
        names.extend(
            self.conn
                .prepare_cached("SELECT norm FROM names WHERE entity = ?1 AND norm <> ?2")?
                .query_map(rusqlite::params![id, norm], |r| r.get(0))?
                .collect::<Sql<Vec<String>>>()?,
        );
        Ok(Known {
            id: people::uid(&self.conn, id)?,
            kind: people::kind(&self.conn, id)?,
            names,
            is: is(&self.conn, id)?,
        })
    }

    /// Who or what has this id.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn known(&self, id: &str) -> Sql<Option<Known>> {
        people::from_uid(&self.conn, id)?
            .map(|id| self.knowing(id))
            .transpose()
    }

    fn bringable(&self, f: Fact) -> Sql<Brought> {
        let about = |id: i64| {
            Ok::<_, rusqlite::Error>(if id == ME {
                About::Me
            } else {
                About::Known(people::uid(&self.conn, id)?)
            })
        };
        Ok(Brought {
            new: New {
                about: about(f.subject)?,
                of: f
                    .object
                    .filter(|id| ties(&f) && *id != ME)
                    .map(about)
                    .transpose()?,
                slot: f.slot,
                value: f.shown,
                text: f.text,
                source: f.source,
                began: Some(f.began),
                ended: f.ended,
                learned: Some(f.learned),
                evidence: f.evidence,
            },
            id: f.id,
        })
    }

    /// Everyone and everything facts are about, and the facts, oldest first, as [`Memory::meet`] and
    /// [`Memory::bring`] take them.
    ///
    /// # Errors
    /// The file could not be read.
    pub fn all(&self) -> Sql<(Vec<Known>, Vec<Brought>)> {
        let facts = store::facts(&self.conn, "facts f ORDER BY f.learned, f.id", [])?;
        let mut ids: Vec<i64> = facts
            .iter()
            .flat_map(|f| [Some(f.subject), f.object.filter(|_| ties(f))])
            .flatten()
            .filter(|id| *id != ME)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        let known = ids
            .into_iter()
            .map(|id| self.knowing(id))
            .collect::<Sql<_>>()?;
        let facts = facts
            .into_iter()
            .map(|f| self.bringable(f))
            .collect::<Sql<_>>()?;
        Ok((known, facts))
    }
}

fn ties(fact: &Fact) -> bool {
    fact.slot.as_deref() == Some("relationship")
}

/// Who `id` is to the person.
fn is(conn: &rusqlite::Connection, id: i64) -> Sql<Option<String>> {
    use rusqlite::OptionalExtension as _;
    conn.prepare_cached(
        "SELECT value FROM facts WHERE subject = ?1 AND slot = 'relationship' AND object = 1 AND ended IS NULL
         ORDER BY source DESC, id LIMIT 1",
    )?
    .query_row([id], |r| r.get(0))
    .optional()
}

/// The one here that `one` is, or a new one. `taken` are those the others are.
fn met(conn: &rusqlite::Connection, one: &Known, taken: &[Option<i64>]) -> Sql<Option<i64>> {
    let good = |name: &&String| {
        name.chars().count() <= LONGEST
            && !people::norm(name).is_empty()
            && defense::screen(name, defense::Policy::Block).is_some()
    };
    let Some(shown) = one.names.first().filter(good) else {
        return Ok(None);
    };
    let kind = match one.kind.as_str() {
        kind @ ("person" | "company" | "place" | "school" | "pet" | "project" | "thing"
        | "part" | "problem") => kind,
        _ => "thing",
    };
    let mut same = Vec::new();
    // A project or a part of one is known by its id alone: many are called "app" or "api".
    let called = if ["project", "part", "problem"].contains(&kind) {
        Vec::new()
    } else {
        people::called(conn, &people::norm(shown))?
    };
    for id in called {
        if !taken.contains(&Some(id)) && people::one_sort(kind, &people::kind(conn, id)?) {
            same.push((id, is(conn, id)?));
        }
    }
    let to = one.is.as_deref().map(people::relation);
    if let Some((id, _)) = same.iter().find(|(_, is)| to.is_some() && *is == to) {
        return Ok(Some(*id));
    }
    if let [(id, is)] = &same[..]
        && (to.is_none() || is.is_none())
    {
        return Ok(Some(*id));
    }
    let id = people::add(conn, shown, kind)?;
    for name in one.names.iter().skip(1).filter(good) {
        people::also_called(conn, id, name, "")?;
    }
    if let [(other, _)] = &same[..]
        && kind == "person"
        && whose::someone(conn, *other, ME)?
    {
        let ask = format!(
            "Is {shown} (your {}) the same person as {}?",
            to.as_deref().unwrap_or("contact"),
            people::known_as(conn, *other)?
        );
        gaps::same(conn, *other, id, &ask)?;
    }
    Ok(Some(id))
}
