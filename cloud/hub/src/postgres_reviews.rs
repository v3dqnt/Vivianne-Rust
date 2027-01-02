//! The checks before listing, on Postgres: the table of `cloud/supabase/migrations/0008_project_reviews.sql`. A child of
//! `postgres`, so it uses that module's one connection.

use vivianne_projects::model::{ProjectId, UserId};
use vivianne_projects::review::Review;
use vivianne_projects::store::Stored;

use super::Postgres;
use crate::backend::unavailable;
use crate::reviews::{Reviews, state_name};

impl Reviews for Postgres {
    fn review(&self, project: &ProjectId) -> Stored<Option<Review>> {
        self.with(async |c| {
            let row = c
                .query_opt(
                    "SELECT review::text FROM hub_project_reviews WHERE project = $1",
                    &[&project.0],
                )
                .await
                .map_err(unavailable)?;
            // A row this build cannot read counts as no check: the project is checked again.
            Ok(row.and_then(|r| serde_json::from_str(r.get::<_, &str>(0)).ok()))
        })
    }

    fn save_review(&self, project: &ProjectId, review: &Review) -> Stored<()> {
        let data = serde_json::to_string(review).map_err(unavailable)?;
        let at = i64::try_from(review.checked_at).unwrap_or(i64::MAX);
        let state = state_name(review.state);
        self.with(async |c| {
            c.execute(
                "INSERT INTO hub_project_reviews (project, state, checked_at, review) VALUES ($1, $2, $3, $4::text::jsonb) \
                 ON CONFLICT (project) DO UPDATE SET state = $2, checked_at = $3, review = $4::text::jsonb",
                &[&project.0, &state, &at, &data],
            )
            .await
            .map(drop)
            .map_err(unavailable)
        })
    }

    fn held(&self, limit: usize) -> Stored<Vec<(ProjectId, Review)>> {
        let limit = i64::try_from(limit).unwrap_or(0);
        self.with(async |c| {
            let rows = c
                .query(
                    "SELECT project, review::text FROM hub_project_reviews WHERE state = 'held' \
                     ORDER BY checked_at, project LIMIT $1",
                    &[&limit],
                )
                .await
                .map_err(unavailable)?;
            Ok(rows
                .iter()
                .filter_map(|r| {
                    let review = serde_json::from_str(r.get::<_, &str>(1)).ok()?;
                    Some((ProjectId(r.get(0)), review))
                })
                .collect())
        })
    }

    fn reviewers(&self) -> Vec<UserId> {
        self.reviewers.clone()
    }
}
