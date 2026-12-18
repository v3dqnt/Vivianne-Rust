//! The latest check of each project before it is listed (`vivianne_projects::review`), and who may decide the held
//! ones. On SQLite here (schema 6); on Postgres in `postgres_reviews.rs` (`cloud/supabase/migrations/0008_project_reviews.sql`).
//! Reviewers are named by the host's `HUB_REVIEWERS` setting: user ids separated by commas.

use vivianne_projects::model::{ProjectId, UserId};
use vivianne_projects::review::{Review, ReviewState};
use vivianne_projects::store::Stored;

/// How many held projects the queue shows at once.
pub const QUEUE: usize = 50;

pub trait Reviews {
    fn review(&self, project: &ProjectId) -> Stored<Option<Review>>;
    /// Keeps `review` as the project's latest check.
    fn save_review(&self, project: &ProjectId, review: &Review) -> Stored<()>;
    /// The projects waiting for a reviewer, longest waiting first.
    fn held(&self, limit: usize) -> Stored<Vec<(ProjectId, Review)>>;
    /// Who may approve or refuse a held project.
    fn reviewers(&self) -> Vec<UserId>;
}

/// The reviewers named in `HUB_REVIEWERS`.
#[must_use]
pub fn reviewers_from_env() -> Vec<UserId> {
    std::env::var("HUB_REVIEWERS")
        .map(|text| reviewers_in(&text))
        .unwrap_or_default()
}

/// The user ids in a comma-separated list, blanks left out.
#[must_use]
pub fn reviewers_in(text: &str) -> Vec<UserId> {
    text.split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty() && id.len() <= 128 && !id.contains(char::is_whitespace))
        .map(UserId::from)
        .collect()
}

pub(crate) fn state_name(state: ReviewState) -> &'static str {
    match state {
        ReviewState::Checked => "checked",
        ReviewState::Held => "held",
        ReviewState::Approved => "approved",
        ReviewState::Refused => "refused",
    }
}

#[cfg(feature = "sqlite")]
mod on_sqlite {
    use rusqlite::{OptionalExtension, params};
    use vivianne_projects::model::{ProjectId, UserId};
    use vivianne_projects::review::Review;
    use vivianne_projects::store::Stored;

    use super::{Reviews, state_name};
    use crate::backend::unavailable;
    use crate::sqlite::Database;

    fn int(n: u64) -> i64 {
        i64::try_from(n).unwrap_or(i64::MAX)
    }

    impl Reviews for Database {
        fn review(&self, project: &ProjectId) -> Stored<Option<Review>> {
            let data: Option<String> = self
                .connection()
                .query_row(
                    "SELECT data FROM reviews WHERE project = ?1",
                    [&project.0],
                    |r| r.get(0),
                )
                .optional()
                .map_err(unavailable)?;
            // A row this build cannot read counts as no check: the project is checked again.
            Ok(data.and_then(|d| serde_json::from_str(&d).ok()))
        }

        fn save_review(&self, project: &ProjectId, review: &Review) -> Stored<()> {
            let data = serde_json::to_string(review).map_err(unavailable)?;
            self.connection()
                .execute(
                    "INSERT INTO reviews (project, state, checked_at, data) VALUES (?1, ?2, ?3, ?4) \
                     ON CONFLICT (project) DO UPDATE SET state = ?2, checked_at = ?3, data = ?4",
                    params![project.0, state_name(review.state), int(review.checked_at), data],
                )
                .map(drop)
                .map_err(unavailable)
        }

        fn held(&self, limit: usize) -> Stored<Vec<(ProjectId, Review)>> {
            let c = self.connection();
            let mut statement = c
                .prepare(
                    "SELECT project, data FROM reviews WHERE state = 'held' \
                     ORDER BY checked_at, project LIMIT ?1",
                )
                .map_err(unavailable)?;
            let rows = statement
                .query_map([i64::try_from(limit).unwrap_or(0)], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })
                .map_err(unavailable)?;
            let mut found = Vec::new();
            for row in rows {
                let (id, data) = row.map_err(unavailable)?;
                if let Ok(review) = serde_json::from_str(&data) {
                    found.push((ProjectId(id), review));
                }
            }
            Ok(found)
        }

        fn reviewers(&self) -> Vec<UserId> {
            self.reviewer_ids()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reviewers_are_the_plain_ids_in_the_list() {
        let ids = reviewers_in(" user_1, ,user 2,user_3 ");
        assert_eq!(ids, [UserId::from("user_1"), UserId::from("user_3")]);
        assert!(reviewers_in("").is_empty());
    }
}
