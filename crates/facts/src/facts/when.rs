//! What time it is for the person. On their computer that is its clock. The service works on a memory for people
//! everywhere, and on things said a while ago without a connection, so it says when and where with [`during`].

use std::cell::Cell;

use chrono::Offset as _;

const MINUTE: i64 = 60_000;

thread_local! {
    static MOMENT: Cell<Option<(i64, i64)>> = const { Cell::new(None) };
}

/// Does `work` as if it were `at` (UTC milliseconds), `offset` minutes ahead of UTC.
pub fn during<T>(at: i64, offset: i32, work: impl FnOnce() -> T) -> T {
    struct Back(Option<(i64, i64)>);
    impl Drop for Back {
        fn drop(&mut self) {
            MOMENT.set(self.0);
        }
    }
    let _back = Back(MOMENT.replace(Some((at, i64::from(offset) * MINUTE))));
    work()
}

/// UTC milliseconds.
#[must_use]
pub fn now() -> i64 {
    MOMENT
        .get()
        .map_or_else(|| chrono::Utc::now().timestamp_millis(), |(at, _)| at)
}

/// A time as the clock on the person's wall showed it, in milliseconds. What is known by its day is kept so, and a
/// date alone (`2026-12-24`) is that day's midnight, so the two compare wherever the memory is read.
#[must_use]
pub fn wall(at: i64) -> i64 {
    let ahead = MOMENT.get().map_or_else(
        || {
            let here = chrono::Local::now().offset().fix().local_minus_utc();
            i64::from(here) * 1_000
        },
        |(_, ahead)| ahead,
    );
    at.saturating_add(ahead)
}

pub(crate) fn today() -> chrono::NaiveDate {
    chrono::DateTime::from_timestamp_millis(wall(now()))
        .unwrap_or_default()
        .date_naive()
}
