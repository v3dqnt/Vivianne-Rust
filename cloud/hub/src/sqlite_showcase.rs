//! Profiles and their projects on SQLite: the `people` columns and `profile_projects` table of schema step 7.

use rusqlite::{OptionalExtension as _, params};
use vivianne_projects::model::UserId;
use vivianne_projects::store::Stored;

use crate::backend::unavailable;
use crate::showcase::{Found, Project, Showcase, Taken};
use crate::sqlite::Database;

fn at(now: u64) -> i64 {
    i64::try_from(now).unwrap_or(i64::MAX)
}

impl Showcase for Database {
    fn handle_of(&self, user: &UserId) -> Stored<(Option<String>, bool)> {
        self.connection()
            .query_row(
                "SELECT handle, hidden_from_search FROM people WHERE user = ?1",
                [&user.0],
                |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0)),
            )
            .optional()
            .map(Option::unwrap_or_default)
            .map_err(unavailable)
    }

    fn set_handle(&self, user: &UserId, handle: &str, hidden: bool, now: u64) -> Stored<Taken> {
        let c = self.connection();
        let owner: Option<String> = c
            .query_row("SELECT user FROM people WHERE handle = ?1", [handle], |r| {
                r.get(0)
            })
            .optional()
            .map_err(unavailable)?;
        if owner.is_some_and(|o| o != user.0) {
            return Ok(Taken::Yes);
        }
        c.execute(
            "INSERT INTO people (user, name, handle, hidden_from_search, updated_at) VALUES (?1, '', ?2, ?3, 0) \
             ON CONFLICT (user) DO UPDATE SET handle = ?2, hidden_from_search = ?3",
            params![user.0, handle, i64::from(hidden)],
        )
        .map_err(unavailable)?;
        let _ = now;
        Ok(Taken::No)
    }

    fn user_by_handle(&self, handle: &str) -> Stored<Option<UserId>> {
        self.connection()
            .query_row("SELECT user FROM people WHERE handle = ?1", [handle], |r| {
                r.get::<_, String>(0)
            })
            .optional()
            .map(|u| u.map(UserId))
            .map_err(unavailable)
    }

    fn sync_projects(&self, user: &UserId, projects: &[Project], now: u64) -> Stored<()> {
        let mut c = self.connection();
        let tx = c.transaction().map_err(unavailable)?;
        for p in projects {
            tx.execute(
                "INSERT INTO profile_projects (user, id, name, description, language, github, shown, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7) ON CONFLICT (user, id) DO UPDATE SET name = ?3, \
                 language = ?5, github = ?6, updated_at = ?7",
                params![user.0, p.id, p.name, p.description, p.language, p.github, at(now)],
            )
            .map_err(unavailable)?;
        }
        tx.commit().map_err(unavailable)
    }

    fn projects_of(&self, user: &UserId, only_shown: bool) -> Stored<Vec<Project>> {
        let c = self.connection();
        let mut q = c
            .prepare(
                "SELECT id, name, description, language, github, shown FROM profile_projects \
                 WHERE user = ?1 AND (shown = 1 OR ?2 = 0) ORDER BY name, id",
            )
            .map_err(unavailable)?;
        let rows = q
            .query_map(params![user.0, i64::from(only_shown)], |r| {
                Ok(Project {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                    language: r.get(3)?,
                    github: r.get(4)?,
                    shown: r.get::<_, i64>(5)? != 0,
                })
            })
            .map_err(unavailable)?;
        rows.collect::<Result<_, _>>().map_err(unavailable)
    }

    fn set_shown(&self, user: &UserId, id: &str, shown: bool) -> Stored<bool> {
        self.connection()
            .execute(
                "UPDATE profile_projects SET shown = ?3 WHERE user = ?1 AND id = ?2",
                params![user.0, id, i64::from(shown)],
            )
            .map(|n| n > 0)
            .map_err(unavailable)
    }

    fn describe(&self, user: &UserId, id: &str, description: &str) -> Stored<bool> {
        self.connection()
            .execute(
                "UPDATE profile_projects SET description = ?3 WHERE user = ?1 AND id = ?2",
                params![user.0, id, description],
            )
            .map(|n| n > 0)
            .map_err(unavailable)
    }

    fn remove_project(&self, user: &UserId, id: &str) -> Stored<bool> {
        self.connection()
            .execute(
                "DELETE FROM profile_projects WHERE user = ?1 AND id = ?2",
                params![user.0, id],
            )
            .map(|n| n > 0)
            .map_err(unavailable)
    }

    fn search_people(&self, pattern: &str, limit: usize) -> Stored<Vec<Found>> {
        let c = self.connection();
        let mut q = c
            .prepare(
                "SELECT handle, name, avatar FROM people WHERE handle IS NOT NULL AND hidden_from_search = 0 \
                 AND (handle LIKE ?1 ESCAPE '\\' OR lower(name) LIKE ?1 ESCAPE '\\') ORDER BY handle LIMIT ?2",
            )
            .map_err(unavailable)?;
        let rows = q
            .query_map(params![pattern, i64::try_from(limit).unwrap_or(20)], |r| {
                let name: String = r.get(1)?;
                Ok(Found {
                    handle: r.get(0)?,
                    name: Some(name).filter(|n| !n.is_empty()),
                    avatar: r.get(2)?,
                })
            })
            .map_err(unavailable)?;
        rows.collect::<Result<_, _>>().map_err(unavailable)
    }
}
