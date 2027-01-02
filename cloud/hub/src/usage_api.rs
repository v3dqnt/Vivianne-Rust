//! The calls for reported usage (see `usage`). Signed in, and only ever the caller's own.

use serde::Deserialize;
use serde_json::json;
use vivianne_projects::model::UserId;

use crate::api::{Request, Response, body, failure, refused};
use crate::backend::Backend;
use crate::threads::plain_id;
use crate::usage::{MOST_KEPT, MOST_SENT, Row};

fn stored<T>(r: vivianne_projects::store::Stored<T>) -> Result<T, Response> {
    r.map_err(|e| refused(&e.into()))
}

#[derive(Deserialize)]
struct Reporting {
    rows: Vec<Row>,
}

/// The usage calls, if this is one.
pub(crate) fn route<B: Backend>(
    db: &B,
    user: &UserId,
    segments: &[&str],
    request: &Request<'_>,
) -> Option<Result<Response, Response>> {
    Some(match (request.method, segments) {
        ("GET", ["v1", "usage"]) => stored(db.usage_of(user)).map(|rows| Response {
            status: 200,
            body: json!({ "rows": rows }),
        }),
        ("PUT", ["v1", "usage", device]) => match body::<Reporting>(request) {
            Ok(report) => put(db, user, device, &report.rows),
            Err(r) => Err(r),
        },
        _ => return None,
    })
}

fn put<B: Backend>(
    db: &B,
    user: &UserId,
    device: &str,
    rows: &[Row],
) -> Result<Response, Response> {
    if !plain_id(device) || rows.len() > MOST_SENT || !rows.iter().all(Row::plain) {
        return Err(failure(400, "that is not a usage report"));
    }
    if stored(db.usage_rows(user))? + rows.len() as u64 > MOST_KEPT {
        return Err(failure(413, "too much usage is kept already"));
    }
    stored(db.put_usage(user, device, rows))?;
    Ok(Response {
        status: 200,
        body: json!({}),
    })
}
