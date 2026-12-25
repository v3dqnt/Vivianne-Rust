//! How much of a shared, paid service each person used today, and everybody together (`hub_use`). It is counted before
//! the use, so what is asked for at the same moment cannot pass the limit together.

use vivianne_projects::model::UserId;

use crate::api::{Response, failure, refused};
use crate::jobs::{Cell, Cells, cells};

const DAY_MS: u64 = 24 * 60 * 60 * 1000;
/// Everybody together. No account has an empty id.
const ALL: &str = "";

/// What a day allows one person, and everybody.
#[derive(Debug, Clone, Copy)]
pub struct Most {
    pub each: u64,
    pub all: u64,
}

fn add(
    db: &impl Cells,
    who: &str,
    what: &str,
    day: u64,
    n: u64,
    most: u64,
) -> Result<bool, Response> {
    if n > most {
        return Ok(false);
    }
    db.change(
        "INSERT INTO hub_use (member, what, day, used) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (member, what, day) DO UPDATE SET used = hub_use.used + excluded.used \
         WHERE hub_use.used + excluded.used <= $5",
        cells![who, what, day, n, most],
    )
    .map(|changed| changed == 1)
    .map_err(|e| refused(&e.into()))
}

/// Counts `n` more of `what`, or says that today's are used up.
pub(crate) fn take(
    db: &impl Cells,
    member: &UserId,
    now: u64,
    what: &str,
    n: u64,
    most: Most,
) -> Result<(), Response> {
    let day = now / DAY_MS;
    if !add(db, &member.0, what, day, n, most.each)? {
        return Err(failure(
            429,
            "you have used up what a day allows; it starts again tomorrow",
        ));
    }
    if !add(db, ALL, what, day, n, most.all)? {
        // What they were refused is not held against them.
        db.change(
            "UPDATE hub_use SET used = used - $1 WHERE member = $2 AND what = $3 AND day = $4",
            cells![n, member.0.as_str(), what, day],
        )
        .map_err(|e| refused(&e.into()))?;
        return Err(failure(
            429,
            "everybody together has used up what today allows",
        ));
    }
    Ok(())
}

/// Gives back what was counted and not used. After midnight the new day is not touched below nothing.
pub(crate) fn give_back(
    db: &impl Cells,
    member: &str,
    now: u64,
    what: &str,
    n: u64,
) -> Result<(), Response> {
    for who in [member, ALL] {
        db.change(
            "UPDATE hub_use SET used = CASE WHEN used > $1 THEN used - $1 ELSE 0 END \
             WHERE member = $2 AND what = $3 AND day = $4",
            cells![n, who, what, now / DAY_MS],
        )
        .map_err(|e| refused(&e.into()))?;
    }
    Ok(())
}
