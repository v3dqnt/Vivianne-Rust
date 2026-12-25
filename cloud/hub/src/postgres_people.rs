//! A person's page on Postgres: the columns `cloud/supabase/migrations/0005_profile.sql` adds to `hub_people`. A child of
//! `postgres`, so it uses that module's one connection.

use vivianne_projects::model::UserId;
use vivianne_projects::store::Stored;

use super::Postgres;
use crate::backend::unavailable;
use crate::people::{Patch, People, Person};

impl People for Postgres {
    fn person_of(&self, user: &UserId) -> Stored<Option<Person>> {
        self.with(async |c| {
            let sql =
                "SELECT name, bio, avatar, banner, updated_at FROM hub_people WHERE member = $1";
            let row = c.query_opt(sql, &[&user.0]).await.map_err(unavailable)?;
            Ok(row.map(|r| Person {
                name: Some(r.get::<_, String>(0)).filter(|n| !n.is_empty()),
                bio: r.get(1),
                avatar: r.get(2),
                banner: r.get(3),
                edited: r.get::<_, i64>(4) > 0,
            }))
        })
    }

    fn save_person(&self, user: &UserId, patch: &Patch, now: u64) -> Stored<()> {
        let at = i64::try_from(now).unwrap_or(i64::MAX);
        self.with(async |c| {
            let sql = "INSERT INTO hub_people (member, name, bio, avatar, banner, updated_at) \
                       VALUES ($1, COALESCE($2::text, ''), COALESCE($3::text, ''), NULLIF($5::text, ''), NULLIF($6::text, ''), $4) \
                       ON CONFLICT (member) DO UPDATE SET name = COALESCE($2::text, hub_people.name), \
                       bio = COALESCE($3::text, hub_people.bio), \
                       avatar = CASE WHEN $5::text IS NULL THEN hub_people.avatar ELSE NULLIF($5::text, '') END, \
                       banner = CASE WHEN $6::text IS NULL THEN hub_people.banner ELSE NULLIF($6::text, '') END, \
                       updated_at = $4";
            c.execute(
                sql,
                &[
                    &user.0,
                    &patch.name,
                    &patch.bio,
                    &at,
                    &patch.avatar,
                    &patch.banner,
                ],
            )
                .await
                .map(|_| ())
                .map_err(unavailable)
        })
    }
}
