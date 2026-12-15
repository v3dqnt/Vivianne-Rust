//! Part of `postgres.rs`.

use super::*;

/// What went wrong with the database, for the log: its code and message, or the chain of causes. Never the
/// detail, which can repeat a row's values.
pub(super) fn lost(error: &tokio_postgres::Error) -> StoreError {
    if let Some(db) = error.as_db_error() {
        return unavailable(format_args!(
            "database {}: {}",
            db.code().code(),
            db.message()
        ));
    }
    let mut said = error.to_string();
    let mut cause = std::error::Error::source(error);
    while let Some(next) = cause {
        said = format!("{said}: {next}");
        cause = next.source();
    }
    unavailable(said)
}

pub(super) fn number(value: u64) -> Stored<i64> {
    i64::try_from(value).map_err(unavailable)
}

/// An expiry past what a column holds means it does not expire in practice.
pub(super) fn until(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

pub(super) fn encode(value: &impl Serialize) -> Stored<String> {
    serde_json::to_string(value).map_err(unavailable)
}

pub(super) fn page(limit: usize) -> Stored<i64> {
    i64::try_from(limit.min(MAX_PAGE)).map_err(unavailable)
}

/// `text` as a `LIKE` pattern that finds it anywhere, with nothing in it read as a wildcard.
pub(super) fn containing(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

pub(super) async fn texts(
    c: &impl GenericClient,
    sql: &str,
    args: Params<'_>,
) -> Stored<Vec<String>> {
    let rows = c.query(sql, args).await.map_err(|e| lost(&e))?;
    rows.iter()
        .map(|row| row.try_get(0).map_err(|e| lost(&e)))
        .collect()
}

pub(super) async fn scalar(
    c: &impl GenericClient,
    sql: &str,
    args: Params<'_>,
) -> Stored<Option<i64>> {
    let row = c.query_opt(sql, args).await.map_err(|e| lost(&e))?;
    row.map(|row| row.try_get(0).map_err(|e| lost(&e)))
        .transpose()
}

pub(super) async fn run(c: &impl GenericClient, sql: &str, args: Params<'_>) -> Stored<u64> {
    c.execute(sql, args).await.map_err(|e| lost(&e))
}

pub(super) async fn found(c: &impl GenericClient, sql: &str, args: Params<'_>) -> Stored<bool> {
    Ok(c.query_opt(sql, args)
        .await
        .map_err(|e| lost(&e))?
        .is_some())
}

pub(super) async fn member_count(c: &impl GenericClient, project: &ProjectId) -> Stored<usize> {
    let n = scalar(
        c,
        "SELECT COUNT(*) FROM hub_members WHERE project = $1 AND NOT removed",
        &[&project.0],
    )
    .await?;
    usize::try_from(n.unwrap_or(0)).map_err(unavailable)
}

pub(super) async fn holds(tx: &Transaction<'_>, guard: &Guard) -> Stored<bool> {
    Ok(match guard {
        Guard::Project(id, revision) => {
            let sql = "SELECT revision FROM hub_projects WHERE id = $1";
            scalar(tx, sql, &[&id.0]).await? == Some(number(*revision)?)
        }
        Guard::Member(project, user, revision) => {
            let sql = "SELECT revision FROM hub_members WHERE project = $1 AND member = $2";
            scalar(tx, sql, &[&project.0, &user.0]).await? == Some(number(*revision)?)
        }
        Guard::Members(project, count) => member_count(tx, project).await? == *count,
    })
}

/// A new record has revision 1; a change follows the stored one by exactly one.
pub(super) fn follows(stored: Option<i64>, written: u64) -> Stored<()> {
    if stored.map_or(1, |r| r + 1) == number(written)? {
        Ok(())
    } else {
        Err(StoreError::Conflict)
    }
}
