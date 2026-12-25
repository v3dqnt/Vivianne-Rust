//! Profiles and their projects on Postgres: what `cloud/supabase/migrations/0009_profile_projects.sql` adds. A child of
//! `postgres` in spirit, using its one connection.

use vivianne_projects::model::UserId;
use vivianne_projects::store::Stored;

use super::Postgres;
use crate::backend::unavailable;
use crate::showcase::{Found, Project, Showcase, Taken};

fn at(now: u64) -> i64 {
    i64::try_from(now).unwrap_or(i64::MAX)
}

impl Showcase for Postgres {
    fn handle_of(&self, user: &UserId) -> Stored<(Option<String>, bool)> {
        self.with(async |c| {
            let row = c
                .query_opt(
                    "SELECT handle, hidden_from_search FROM hub_people WHERE member = $1",
                    &[&user.0],
                )
                .await
                .map_err(unavailable)?;
            Ok(row.map(|r| (r.get(0), r.get(1))).unwrap_or_default())
        })
    }

    fn set_handle(&self, user: &UserId, handle: &str, hidden: bool, now: u64) -> Stored<Taken> {
        let _ = now;
        self.with(async |c| {
            let owner = c
                .query_opt("SELECT member FROM hub_people WHERE handle = $1", &[&handle.to_owned()])
                .await
                .map_err(unavailable)?;
            if owner.is_some_and(|r| r.get::<_, String>(0) != user.0) {
                return Ok(Taken::Yes);
            }
            // Two people racing for one handle: the unique index refuses the second.
            let done = c
                .execute(
                    "INSERT INTO hub_people (member, name, handle, hidden_from_search) VALUES ($1, '', $2, $3) \
                     ON CONFLICT (member) DO UPDATE SET handle = $2, hidden_from_search = $3",
                    &[&user.0, &handle.to_owned(), &hidden],
                )
                .await;
            match done {
                Ok(_) => Ok(Taken::No),
                Err(e) if e.code() == Some(&tokio_postgres::error::SqlState::UNIQUE_VIOLATION) => Ok(Taken::Yes),
                Err(e) => Err(unavailable(e)),
            }
        })
    }

    fn user_by_handle(&self, handle: &str) -> Stored<Option<UserId>> {
        self.with(async |c| {
            let row = c
                .query_opt(
                    "SELECT member FROM hub_people WHERE handle = $1",
                    &[&handle.to_owned()],
                )
                .await
                .map_err(unavailable)?;
            Ok(row.map(|r| UserId(r.get(0))))
        })
    }

    fn sync_projects(&self, user: &UserId, projects: &[Project], now: u64) -> Stored<()> {
        let now = at(now);
        self.with(async |c| {
            let tx = c.transaction().await.map_err(unavailable)?;
            for p in projects {
                tx.execute(
                    "INSERT INTO hub_profile_projects (member, id, name, description, language, github, updated_at) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (member, id) DO UPDATE SET name = $3, \
                     language = $5, github = $6, updated_at = $7",
                    &[&user.0, &p.id, &p.name, &p.description, &p.language, &p.github, &now],
                )
                .await
                .map_err(unavailable)?;
            }
            tx.commit().await.map_err(unavailable)
        })
    }

    fn projects_of(&self, user: &UserId, only_shown: bool) -> Stored<Vec<Project>> {
        self.with(async |c| {
            let rows = c
                .query(
                    "SELECT id, name, description, language, github, shown FROM hub_profile_projects \
                     WHERE member = $1 AND (shown OR NOT $2) ORDER BY name, id",
                    &[&user.0, &only_shown],
                )
                .await
                .map_err(unavailable)?;
            Ok(rows
                .iter()
                .map(|r| Project {
                    id: r.get(0),
                    name: r.get(1),
                    description: r.get(2),
                    language: r.get(3),
                    github: r.get(4),
                    shown: r.get(5),
                })
                .collect())
        })
    }

    fn set_shown(&self, user: &UserId, id: &str, shown: bool) -> Stored<bool> {
        self.with(async |c| {
            c.execute(
                "UPDATE hub_profile_projects SET shown = $3 WHERE member = $1 AND id = $2",
                &[&user.0, &id.to_owned(), &shown],
            )
            .await
            .map(|n| n > 0)
            .map_err(unavailable)
        })
    }

    fn describe(&self, user: &UserId, id: &str, description: &str) -> Stored<bool> {
        self.with(async |c| {
            c.execute(
                "UPDATE hub_profile_projects SET description = $3 WHERE member = $1 AND id = $2",
                &[&user.0, &id.to_owned(), &description.to_owned()],
            )
            .await
            .map(|n| n > 0)
            .map_err(unavailable)
        })
    }

    fn remove_project(&self, user: &UserId, id: &str) -> Stored<bool> {
        self.with(async |c| {
            c.execute(
                "DELETE FROM hub_profile_projects WHERE member = $1 AND id = $2",
                &[&user.0, &id.to_owned()],
            )
            .await
            .map(|n| n > 0)
            .map_err(unavailable)
        })
    }

    fn search_people(&self, pattern: &str, limit: usize) -> Stored<Vec<Found>> {
        let limit = i64::try_from(limit).unwrap_or(20);
        self.with(async |c| {
            let rows = c
                .query(
                    "SELECT handle, name, avatar FROM hub_people WHERE handle IS NOT NULL AND NOT hidden_from_search \
                     AND (handle LIKE $1 ESCAPE '\\' OR lower(name) LIKE $1 ESCAPE '\\') ORDER BY handle LIMIT $2",
                    &[&pattern.to_owned(), &limit],
                )
                .await
                .map_err(unavailable)?;
            Ok(rows
                .iter()
                .map(|r| Found {
                    handle: r.get(0),
                    name: Some(r.get::<_, String>(1)).filter(|n| !n.is_empty()),
                    avatar: r.get(2),
                })
                .collect())
        })
    }
}
