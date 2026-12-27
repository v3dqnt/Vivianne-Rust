//! The cloud machine of each person, as it is kept (`hub_machines`). Many calls may ask at once; each change says which
//! state it goes on from, so one of them makes it.

use vivianne_projects::store::Stored;

use crate::api::{Response, refused};
use crate::jobs::{Cell, Cells, cells, one};
use crate::uses::give_back;

pub(crate) const MINUTE: u64 = 60_000;
/// One step at a time. Longer than a call to Vercel may take.
const LOCK: u64 = MINUTE;

#[derive(Debug, Clone)]
pub(crate) struct Machine {
    /// Its id as a worker, and its sandbox's name, so asking for it twice is one machine.
    pub(crate) id: String,
    /// The id of its sandbox's session, once it is known.
    pub(crate) sandbox: String,
    /// `making` (asked for), `starting` (rented), `on` (told to work) or `off`.
    pub(crate) state: String,
    pub(crate) why: String,
    /// When that state began.
    pub(crate) since: u64,
    pub(crate) awake_until: u64,
}

/// One person's machine.
pub(crate) struct Mine<'a, D> {
    pub(crate) db: &'a D,
    pub(crate) me: &'a str,
    pub(crate) now: u64,
}

impl<D: Cells> Mine<'_, D> {
    pub(crate) fn read(&self) -> Stored<Option<Machine>> {
        one(
            self.db,
            "SELECT id, box, state, why, started_at, awake_until FROM hub_machines WHERE member = $1",
            cells![self.me],
            |r| {
                Ok(Machine {
                    id: r.text()?,
                    sandbox: r.text()?,
                    state: r.text()?,
                    why: r.text()?,
                    since: r.int()?,
                    awake_until: r.int()?,
                })
            },
        )
    }

    /// Of any number asking at once, one gets to.
    pub(crate) fn begin(&self, id: &str, awake_until: u64) -> Stored<bool> {
        Ok(self.db.change(
            "INSERT INTO hub_machines (member, id, box, token, state, why, started_at, awake_until, lock_until) \
             VALUES ($1, $2, '', $3, 'making', '', $4, $5, $6) ON CONFLICT (member) DO UPDATE SET \
             id = excluded.id, box = '', token = excluded.token, state = 'making', why = '', \
             started_at = excluded.started_at, awake_until = excluded.awake_until, lock_until = excluded.lock_until \
             WHERE hub_machines.state = 'off'",
            cells![self.me, id, &[][..], self.now, awake_until, self.now + LOCK],
        )? == 1)
    }

    pub(crate) fn lock(&self, m: &Machine) -> Stored<bool> {
        Ok(self.db.change(
            "UPDATE hub_machines SET lock_until = $1 WHERE member = $2 AND id = $3 AND state = $4 AND lock_until <= $5",
            cells![self.now + LOCK, self.me, m.id.as_str(), m.state.as_str(), self.now],
        )? == 1)
    }

    pub(crate) fn unlock(&self, id: &str) -> Stored<()> {
        let sql = "UPDATE hub_machines SET lock_until = 0 WHERE member = $1 AND id = $2";
        self.db.change(sql, cells![self.me, id]).map(drop)
    }

    /// The next state, unless it was put to sleep meanwhile. It is free for the next step again.
    pub(crate) fn go_on(&self, m: &Machine, to: &str, sandbox: &str, token: &[u8]) -> Stored<bool> {
        Ok(self.db.change(
            "UPDATE hub_machines SET state = $1, box = $2, token = $3, started_at = $4, lock_until = 0 \
             WHERE member = $5 AND id = $6 AND state = $7",
            cells![to, sandbox, token, self.now, self.me, m.id.as_str(), m.state.as_str()],
        )? == 1)
    }

    /// Its token ends, its place in the list goes, and the minutes it did not use come back. `false`: it was off.
    pub(crate) fn off(&self, id: &str, why: &str) -> Result<bool, Response> {
        let wrong = |e: vivianne_projects::store::StoreError| refused(&e.into());
        let Some(m) = self.read().map_err(wrong)?.filter(|m| m.id == id) else {
            return Ok(false);
        };
        let ended = self.db.change(
            "UPDATE hub_machines SET state = 'off', why = $1, token = $2, lock_until = 0, awake_until = $3 \
             WHERE member = $4 AND id = $5 AND state <> 'off'",
            cells![why, &[][..], self.now, self.me, id],
        );
        if ended.map_err(wrong)? != 1 {
            return Ok(false);
        }
        let left = m.awake_until.saturating_sub(self.now) / MINUTE;
        give_back(self.db, self.me, self.now, "cloud", left)?;
        self.db
            .change(
                "DELETE FROM hub_workers WHERE member = $1 AND id = $2",
                cells![self.me, id],
            )
            .map_err(wrong)?;
        Ok(true)
    }
}
