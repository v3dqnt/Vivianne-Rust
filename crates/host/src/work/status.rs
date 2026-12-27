//! How the worker stands, for the pages that say: when the service last answered it, and the job it is on. Kept in
//! memory only, written by the loop.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use vivianne_projects::jobs::Order;

/// A service that has not answered for this long is away. The loop asks far more often.
const HEARD_FOR: Duration = Duration::from_secs(90);

#[derive(Default)]
struct Last {
    answered: Option<Instant>,
    failed: bool,
    doing: Option<String>,
}

static LAST: Mutex<Last> = Mutex::new(Last {
    answered: None,
    failed: false,
    doing: None,
});

fn last() -> std::sync::MutexGuard<'static, Last> {
    LAST.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn answered(yes: bool) {
    let mut last = last();
    last.failed = !yes;
    if yes {
        last.answered = Some(Instant::now());
    }
}

/// Says which job is being done for as long as it is held.
pub(super) struct Doing;

impl Doing {
    pub fn of(order: &str) -> Self {
        let title = serde_json::from_str::<Order>(order)
            .ok()
            .and_then(|order| order.title);
        last().doing = Some(title.unwrap_or_else(|| "Work from your phone".to_owned()));
        Self
    }
}

impl Drop for Doing {
    fn drop(&mut self) {
        last().doing = None;
    }
}

/// `online`, `connecting` or `away`, and the title of the job it is on.
#[must_use]
pub fn standing() -> (&'static str, Option<String>) {
    let last = last();
    let fresh = last.answered.is_some_and(|at| at.elapsed() < HEARD_FOR);
    let state = match (fresh, last.failed || last.answered.is_some()) {
        _ if last.doing.is_some() => "online",
        (true, _) if !last.failed => "online",
        (_, true) => "away",
        _ => "connecting",
    };
    (state, last.doing.clone())
}
