//! What a project page keeps beside its listing: pictures and video links, changelog entries, and the contributors
//! last read from GitHub. On SQLite here (schema 5); on Postgres in `postgres_pages.rs`
//! (`cloud/supabase/migrations/0007_project_pages.sql`). Everything stored has been checked by `vivianne_projects::page`.

use vivianne_projects::model::{ProjectId, UserId};
use vivianne_projects::page::{Change, Contributor, Media, MediaKind, WriteChange};
use vivianne_projects::store::Stored;

pub trait Pages {
    /// The page's pictures and videos: the icon, then screenshots, then videos, each in order.
    fn media(&self, project: &ProjectId) -> Stored<Vec<Media>>;
    /// Adds `media`. An icon replaces the one before it, whose file is returned.
    fn add_media(&self, project: &ProjectId, media: &Media) -> Stored<Option<String>>;
    /// Takes one away, returning it if it was there.
    fn remove_media(&self, project: &ProjectId, id: &str) -> Stored<Option<Media>>;
    /// The changelog, newest release first, at most [`vivianne_projects::page::MAX_CHANGES`].
    fn changes(&self, project: &ProjectId) -> Stored<Vec<Change>>;
    fn add_change(&self, project: &ProjectId, change: &Change) -> Stored<()>;
    /// Rewrites one entry; `false` when there is no such entry.
    fn edit_change(
        &self,
        project: &ProjectId,
        id: &str,
        to: &WriteChange,
        now: u64,
    ) -> Stored<bool>;
    fn remove_change(&self, project: &ProjectId, id: &str) -> Stored<bool>;
    /// The contributors last read, busiest first, and when they were read (`None` if never).
    fn contributors(&self, project: &ProjectId) -> Stored<(Vec<Contributor>, Option<u64>)>;
    /// Replaces the contributors with what was just read at `now`.
    fn save_contributors(&self, project: &ProjectId, list: &[Contributor], now: u64) -> Stored<()>;
}

/// The order media are shown in.
pub(crate) const MEDIA_ORDER: &str =
    "CASE kind WHEN 'icon' THEN 0 WHEN 'screenshot' THEN 1 ELSE 2 END, position, id";

#[cfg(feature = "sqlite")]
fn int(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn uint(n: i64) -> u64 {
    u64::try_from(n).unwrap_or(0)
}

/// A row of `kind, id, position, file, url, caption, added_by, added_at`.
pub(crate) type MediaRow = (
    String,
    String,
    i64,
    Option<String>,
    Option<String>,
    String,
    String,
    i64,
);

pub(crate) fn media_of(row: MediaRow) -> Option<Media> {
    let (kind, id, position, file, url, caption, added_by, added_at) = row;
    Some(Media {
        id,
        kind: MediaKind::parse(&kind)?,
        position: u32::try_from(position).unwrap_or(0),
        file,
        url,
        caption,
        added_by: UserId(added_by),
        added_at: uint(added_at),
    })
}

#[cfg(feature = "sqlite")]
mod on_sqlite {
    use rusqlite::{OptionalExtension, params};
    use vivianne_projects::model::{ProjectId, UserId};
    use vivianne_projects::page::{
        Change, Contributor, MAX_CHANGES, MAX_CONTRIBUTORS, Media, MediaKind, WriteChange,
    };
    use vivianne_projects::store::Stored;

    use super::{MEDIA_ORDER, Pages, int, media_of, uint};
    use crate::backend::unavailable;
    use crate::sqlite::Database;

    impl Pages for Database {
        fn media(&self, project: &ProjectId) -> Stored<Vec<Media>> {
            let c = self.connection();
            let sql = format!(
                "SELECT kind, id, position, file, url, caption, added_by, added_at FROM page_media \
                 WHERE project = ?1 ORDER BY {MEDIA_ORDER}"
            );
            let mut statement = c.prepare(&sql).map_err(unavailable)?;
            let rows = statement
                .query_map([&project.0], |r| {
                    Ok(media_of((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                    )))
                })
                .map_err(unavailable)?;
            let mut found = Vec::new();
            for row in rows {
                found.extend(row.map_err(unavailable)?);
            }
            Ok(found)
        }

        fn add_media(&self, project: &ProjectId, media: &Media) -> Stored<Option<String>> {
            let mut c = self.connection();
            let tx = c.transaction().map_err(unavailable)?;
            let mut replaced = None;
            if media.kind == MediaKind::Icon {
                replaced = tx
                    .query_row(
                        "SELECT file FROM page_media WHERE project = ?1 AND kind = 'icon'",
                        [&project.0],
                        |r| r.get::<_, Option<String>>(0),
                    )
                    .optional()
                    .map_err(unavailable)?
                    .flatten();
                tx.execute(
                    "DELETE FROM page_media WHERE project = ?1 AND kind = 'icon'",
                    [&project.0],
                )
                .map_err(unavailable)?;
            }
            tx.execute(
                "INSERT INTO page_media (project, id, kind, position, file, url, caption, added_by, added_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    project.0,
                    media.id,
                    media.kind.as_str(),
                    media.position,
                    media.file,
                    media.url,
                    media.caption,
                    media.added_by.0,
                    int(media.added_at)
                ],
            )
            .map_err(unavailable)?;
            tx.commit().map_err(unavailable)?;
            Ok(replaced)
        }

        fn remove_media(&self, project: &ProjectId, id: &str) -> Stored<Option<Media>> {
            let found = self.media(project)?.into_iter().find(|m| m.id == id);
            if found.is_some() {
                self.connection()
                    .execute(
                        "DELETE FROM page_media WHERE project = ?1 AND id = ?2",
                        params![project.0, id],
                    )
                    .map_err(unavailable)?;
            }
            Ok(found)
        }

        fn changes(&self, project: &ProjectId) -> Stored<Vec<Change>> {
            let c = self.connection();
            let mut statement = c
                .prepare(
                    "SELECT id, version, released_on, notes, written_by, written_at, edited_at FROM page_changes \
                     WHERE project = ?1 ORDER BY released_on DESC, written_at DESC, id LIMIT ?2",
                )
                .map_err(unavailable)?;
            let rows = statement
                .query_map(params![project.0, int(MAX_CHANGES as u64)], |r| {
                    Ok(Change {
                        id: r.get(0)?,
                        version: r.get(1)?,
                        released_on: r.get(2)?,
                        notes: r.get(3)?,
                        written_by: UserId(r.get(4)?),
                        written_at: uint(r.get(5)?),
                        edited_at: uint(r.get(6)?),
                    })
                })
                .map_err(unavailable)?;
            rows.collect::<Result<_, _>>().map_err(unavailable)
        }

        fn add_change(&self, project: &ProjectId, change: &Change) -> Stored<()> {
            self.connection()
                .execute(
                    "INSERT INTO page_changes (project, id, version, released_on, notes, written_by, written_at, edited_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        project.0,
                        change.id,
                        change.version,
                        change.released_on,
                        change.notes,
                        change.written_by.0,
                        int(change.written_at),
                        int(change.edited_at)
                    ],
                )
                .map(|_| ())
                .map_err(unavailable)
        }

        fn edit_change(
            &self,
            project: &ProjectId,
            id: &str,
            to: &WriteChange,
            now: u64,
        ) -> Stored<bool> {
            self.connection()
                .execute(
                    "UPDATE page_changes SET version = ?3, released_on = ?4, notes = ?5, edited_at = ?6 \
                     WHERE project = ?1 AND id = ?2",
                    params![project.0, id, to.version, to.released_on, to.notes, int(now)],
                )
                .map(|n| n > 0)
                .map_err(unavailable)
        }

        fn remove_change(&self, project: &ProjectId, id: &str) -> Stored<bool> {
            self.connection()
                .execute(
                    "DELETE FROM page_changes WHERE project = ?1 AND id = ?2",
                    params![project.0, id],
                )
                .map(|n| n > 0)
                .map_err(unavailable)
        }

        fn contributors(&self, project: &ProjectId) -> Stored<(Vec<Contributor>, Option<u64>)> {
            let c = self.connection();
            let mut statement = c
                .prepare(
                    "SELECT login, avatar, commits, read_at FROM page_contributors WHERE project = ?1 \
                     ORDER BY commits DESC, login LIMIT ?2",
                )
                .map_err(unavailable)?;
            let rows = statement
                .query_map(params![project.0, int(MAX_CONTRIBUTORS as u64)], |r| {
                    Ok((
                        Contributor {
                            login: r.get(0)?,
                            avatar: r.get(1)?,
                            commits: u32::try_from(r.get::<_, i64>(2)?).unwrap_or(0),
                        },
                        uint(r.get(3)?),
                    ))
                })
                .map_err(unavailable)?;
            let mut list = Vec::new();
            let mut read_at: Option<u64> = None;
            for row in rows {
                let (who, at) = row.map_err(unavailable)?;
                read_at = Some(read_at.map_or(at, |r| r.min(at)));
                list.push(who);
            }
            // Read with nobody found: remembered as a marker row, so an empty repository is not asked about each time.
            if list.is_empty() {
                read_at = c
                    .query_row(
                        "SELECT read_at FROM page_contributor_reads WHERE project = ?1",
                        [&project.0],
                        |r| r.get::<_, i64>(0),
                    )
                    .optional()
                    .map_err(unavailable)?
                    .map(uint);
            }
            Ok((list, read_at))
        }

        fn save_contributors(
            &self,
            project: &ProjectId,
            list: &[Contributor],
            now: u64,
        ) -> Stored<()> {
            let mut c = self.connection();
            let tx = c.transaction().map_err(unavailable)?;
            tx.execute(
                "DELETE FROM page_contributors WHERE project = ?1",
                [&project.0],
            )
            .map_err(unavailable)?;
            for who in list.iter().take(MAX_CONTRIBUTORS) {
                tx.execute(
                    "INSERT OR REPLACE INTO page_contributors (project, login, avatar, commits, read_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![project.0, who.login, who.avatar, who.commits, int(now)],
                )
                .map_err(unavailable)?;
            }
            tx.execute(
                "INSERT OR REPLACE INTO page_contributor_reads (project, read_at) VALUES (?1, ?2)",
                params![project.0, int(now)],
            )
            .map_err(unavailable)?;
            tx.commit().map_err(unavailable)
        }
    }
}
