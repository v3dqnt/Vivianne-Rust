//! A person's devices that may give their computers work. Each makes a signing key of its own when somebody signs in on
//! it and leaves the public half here; a computer checks every order against these (`docs/plans/phone-jobs.md`). So
//! nothing is typed over, and being signed in to the same account is what pairs them.

use serde::Deserialize;
use serde_json::json;
use vivianne_projects::jobs::Device;
use vivianne_projects::model::UserId;
use vivianne_projects::store::Stored;

use crate::api::{Request, Response, body, failure, refused};
use crate::jobs::{Cell, Cells, cells, rows};
use crate::threads::plain_id;

pub const MOST_DEVICES: usize = 20;
/// With those that were removed: their ids stay, so that a removed one cannot put itself back.
const MOST_ROWS: usize = 200;

pub(crate) fn all(db: &impl Cells, member: &UserId) -> Stored<Vec<Device>> {
    rows(
        db,
        "SELECT id, name, sign_key, created_at FROM hub_devices WHERE member = $1 AND gone = 0 \
         ORDER BY created_at, id",
        cells![member.0.as_str()],
        |r| {
            Ok(Device {
                id: r.text()?,
                name: r.text()?,
                key: r.text()?,
                since: r.int()?,
            })
        },
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct New {
    name: String,
    /// Its Ed25519 public key, in hex.
    key: String,
}

fn put(
    db: &impl Cells,
    member: &UserId,
    now: u64,
    id: &str,
    new: &New,
) -> Result<Response, Response> {
    let stored = |e: vivianne_projects::store::StoreError| refused(&e.into());
    let hex = new.key.len() == 64
        && new
            .key
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if !plain_id(id) || !hex {
        return Err(failure(400, "that is not a device"));
    }
    let me = member.0.as_str();
    let known = rows(
        db,
        "SELECT id, sign_key, gone FROM hub_devices WHERE member = $1",
        cells![me],
        |r| Ok((r.text()?, r.text()?, r.int()? != 0)),
    )
    .map_err(stored)?;
    let gone = failure(
        410,
        "this device was removed from the account; sign in on it again",
    );
    match known.iter().find(|(known, ..)| known == id) {
        Some((_, _, true)) => return Err(gone),
        // The key of an id never changes: whoever could change it would speak for that device.
        Some((_, key, _)) if *key != new.key => {
            return Err(failure(409, "that device has another key"));
        }
        None if known.len() >= MOST_ROWS
            || known.iter().filter(|k| !k.2).count() >= MOST_DEVICES =>
        {
            return Err(failure(413, "too many devices; remove one first"));
        }
        _ => {}
    }
    let name: String = new
        .name
        .chars()
        .filter(|c| !c.is_control())
        .take(60)
        .collect();
    let changed = db
        .change(
            "INSERT INTO hub_devices (member, id, name, sign_key, gone, created_at) \
             VALUES ($1, $2, $3, $4, 0, $5) ON CONFLICT (member, id) DO UPDATE SET name = excluded.name \
             WHERE hub_devices.sign_key = excluded.sign_key AND hub_devices.gone = 0",
            cells![me, id, name.as_str(), new.key.as_str(), now],
        )
        .map_err(stored)?;
    if changed == 1 {
        Ok(Response {
            status: 200,
            body: json!({}),
        })
    } else {
        Err(gone)
    }
}

pub(crate) fn route(
    db: &impl Cells,
    member: &UserId,
    now: u64,
    segments: &[&str],
    request: &Request<'_>,
) -> Option<Result<Response, Response>> {
    Some(match (request.method, segments) {
        ("GET", ["v1", "devices"]) => all(db, member)
            .map(|devices| Response {
                status: 200,
                body: json!({ "devices": devices }),
            })
            .map_err(|e| refused(&e.into())),
        ("PUT", ["v1", "devices", id]) => {
            body(request).and_then(|new| put(db, member, now, id, &new))
        }
        ("DELETE", ["v1", "devices", id]) => {
            let sql = "UPDATE hub_devices SET gone = 1 WHERE member = $1 AND id = $2 AND gone = 0";
            match db.change(sql, cells![member.0.as_str(), *id]) {
                Ok(1) => Ok(Response {
                    status: 200,
                    body: json!({}),
                }),
                Ok(_) => Err(failure(404, "no such device")),
                Err(e) => Err(refused(&e.into())),
            }
        }
        _ => return None,
    })
}
