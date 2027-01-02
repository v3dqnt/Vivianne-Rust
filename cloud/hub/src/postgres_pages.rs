//! A project page on Postgres: the tables of `cloud/supabase/migrations/0007_project_pages.sql`. A child of `postgres`, so
//! it uses that module's one connection. Unlike SQLite there is no record of a read that found nobody, so a linked
//! repository with no contributors is asked about again on each view.

use vivianne_projects::model::{ProjectId, UserId};
use vivianne_projects::page::{
    Change, Contributor, MAX_CHANGES, MAX_CONTRIBUTORS, Media, WriteChange,
};
use vivianne_projects::store::Stored;

use super::Postgres;
use crate::backend::unavailable;
use crate::pages::{MEDIA_ORDER, Pages, media_of};

fn int(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn uint(n: i64) -> u64 {
    u64::try_from(n).unwrap_or(0)
}

impl Pages for Postgres {
    fn media(&self, project: &ProjectId) -> Stored<Vec<Media>> {
        self.with(async |c| {
            let sql = format!(
                "SELECT kind, id, position, file, url, caption, added_by, added_at FROM hub_project_media \
                 WHERE project = $1 ORDER BY {MEDIA_ORDER}"
            );
            let rows = c.query(&sql, &[&project.0]).await.map_err(unavailable)?;
            Ok(rows
                .iter()
                .filter_map(|r| {
                    media_of((
                        r.get(0),
                        r.get(1),
                        i64::from(r.get::<_, i32>(2)),
                        r.get(3),
                        r.get(4),
                        r.get(5),
                        r.get(6),
                        r.get(7),
                    ))
                })
                .collect())
        })
    }

    fn add_media(&self, project: &ProjectId, media: &Media) -> Stored<Option<String>> {
        let position = i32::try_from(media.position).unwrap_or(0);
        let at = int(media.added_at);
        let icon = media.kind == vivianne_projects::page::MediaKind::Icon;
        self.with(async |c| {
            let tx = c.transaction().await.map_err(unavailable)?;
            let mut replaced = None;
            if icon {
                replaced = tx
                    .query_opt(
                        "DELETE FROM hub_project_media WHERE project = $1 AND kind = 'icon' RETURNING file",
                        &[&project.0],
                    )
                    .await
                    .map_err(unavailable)?
                    .and_then(|r| r.get::<_, Option<String>>(0));
            }
            tx.execute(
                "INSERT INTO hub_project_media (project, id, kind, position, file, url, caption, added_by, added_at) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
                &[
                    &project.0,
                    &media.id,
                    &media.kind.as_str(),
                    &position,
                    &media.file,
                    &media.url,
                    &media.caption,
                    &media.added_by.0,
                    &at,
                ],
            )
            .await
            .map_err(unavailable)?;
            tx.commit().await.map_err(unavailable)?;
            Ok(replaced)
        })
    }

    fn remove_media(&self, project: &ProjectId, id: &str) -> Stored<Option<Media>> {
        let found = self.media(project)?.into_iter().find(|m| m.id == id);
        if found.is_some() {
            self.with(async |c| {
                c.execute(
                    "DELETE FROM hub_project_media WHERE project = $1 AND id = $2",
                    &[&project.0, &id],
                )
                .await
                .map(|_| ())
                .map_err(unavailable)
            })?;
        }
        Ok(found)
    }

    fn changes(&self, project: &ProjectId) -> Stored<Vec<Change>> {
        let limit = int(MAX_CHANGES as u64);
        self.with(async |c| {
            let rows = c
                .query(
                    "SELECT id, version, released_on::text, notes, written_by, written_at, edited_at \
                     FROM hub_project_changes WHERE project = $1 \
                     ORDER BY released_on DESC, written_at DESC, id LIMIT $2",
                    &[&project.0, &limit],
                )
                .await
                .map_err(unavailable)?;
            Ok(rows
                .iter()
                .map(|r| Change {
                    id: r.get(0),
                    version: r.get(1),
                    released_on: r.get(2),
                    notes: r.get(3),
                    written_by: UserId(r.get(4)),
                    written_at: uint(r.get(5)),
                    edited_at: uint(r.get(6)),
                })
                .collect())
        })
    }

    fn add_change(&self, project: &ProjectId, change: &Change) -> Stored<()> {
        let (written, edited) = (int(change.written_at), int(change.edited_at));
        self.with(async |c| {
            c.execute(
                "INSERT INTO hub_project_changes \
                 (project, id, version, released_on, notes, written_by, written_at, edited_at) \
                 VALUES ($1, $2, $3, $4::text::date, $5, $6, $7, $8)",
                &[
                    &project.0,
                    &change.id,
                    &change.version,
                    &change.released_on,
                    &change.notes,
                    &change.written_by.0,
                    &written,
                    &edited,
                ],
            )
            .await
            .map(|_| ())
            .map_err(unavailable)
        })
    }

    fn edit_change(
        &self,
        project: &ProjectId,
        id: &str,
        to: &WriteChange,
        now: u64,
    ) -> Stored<bool> {
        let at = int(now);
        self.with(async |c| {
            c.execute(
                "UPDATE hub_project_changes SET version = $3, released_on = $4::text::date, notes = $5, \
                 edited_at = $6 WHERE project = $1 AND id = $2",
                &[&project.0, &id, &to.version, &to.released_on, &to.notes, &at],
            )
            .await
            .map(|n| n > 0)
            .map_err(unavailable)
        })
    }

    fn remove_change(&self, project: &ProjectId, id: &str) -> Stored<bool> {
        self.with(async |c| {
            c.execute(
                "DELETE FROM hub_project_changes WHERE project = $1 AND id = $2",
                &[&project.0, &id],
            )
            .await
            .map(|n| n > 0)
            .map_err(unavailable)
        })
    }

    fn contributors(&self, project: &ProjectId) -> Stored<(Vec<Contributor>, Option<u64>)> {
        let limit = int(MAX_CONTRIBUTORS as u64);
        self.with(async |c| {
            let rows = c
                .query(
                    "SELECT login, avatar, commits, read_at FROM hub_project_contributors WHERE project = $1 \
                     ORDER BY commits DESC, login LIMIT $2",
                    &[&project.0, &limit],
                )
                .await
                .map_err(unavailable)?;
            let read_at = rows.iter().map(|r| uint(r.get(3))).min();
            let list = rows
                .iter()
                .map(|r| Contributor {
                    login: r.get(0),
                    avatar: r.get(1),
                    commits: u32::try_from(r.get::<_, i32>(2)).unwrap_or(0),
                })
                .collect();
            Ok((list, read_at))
        })
    }

    fn save_contributors(&self, project: &ProjectId, list: &[Contributor], now: u64) -> Stored<()> {
        let at = int(now);
        self.with(async |c| {
            let tx = c.transaction().await.map_err(unavailable)?;
            tx.execute(
                "DELETE FROM hub_project_contributors WHERE project = $1",
                &[&project.0],
            )
            .await
            .map_err(unavailable)?;
            for who in list.iter().take(MAX_CONTRIBUTORS) {
                let commits = i32::try_from(who.commits).unwrap_or(i32::MAX);
                tx.execute(
                    "INSERT INTO hub_project_contributors (project, login, avatar, commits, read_at) \
                     VALUES ($1, $2, $3, $4, $5) ON CONFLICT (project, login) DO NOTHING",
                    &[&project.0, &who.login, &who.avatar, &commits, &at],
                )
                .await
                .map_err(unavailable)?;
            }
            tx.commit().await.map_err(unavailable)
        })
    }
}
