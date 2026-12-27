//! What the account says of the person's devices and models, as last read. A page is answered from this at once and it
//! is read again behind it, so no page waits on a service that is away.

use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use vivianne_hub_client::jobs::Listed;
use vivianne_projects::jobs::{Device, Seat};

/// How old what is kept may be before it is read again.
const FRESH: Duration = Duration::from_secs(15);
/// How old the list of models may be: finding them asks every provider.
const MODELS_FRESH: Duration = Duration::from_mins(5);
/// The first read is waited for, but not for long.
const FIRST: Duration = Duration::from_secs(4);

pub(crate) const UNREACHED: &str = "Your account could not be reached just now.";

#[derive(Debug, Clone, Default)]
pub(crate) struct Seen {
    pub signed_out: bool,
    pub problem: Option<String>,
    pub name: Option<String>,
    pub devices: Vec<Device>,
    pub workers: Vec<Listed>,
}

#[derive(Default)]
struct Kept {
    seen: Seen,
    at: Option<Instant>,
    reading: bool,
    seats: Vec<Seat>,
    seats_at: Option<Instant>,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    f(kept.get_or_insert_default())
}

/// Forgets it all: somebody else may sign in here next.
pub(crate) fn forget() {
    with(|kept| *kept = Kept::default());
}

async fn read() {
    let seen = match crate::sync::client().await {
        Err(why) if why == crate::sync::SIGN_IN => Seen {
            signed_out: true,
            ..Seen::default()
        },
        // Not being able to get a client is not being signed out.
        Err(why) => Seen {
            problem: Some(why),
            ..with(|kept| kept.seen.clone())
        },
        Ok(client) => {
            let (me, devices, workers) =
                tokio::join!(client.me(), client.devices(), client.workers());
            match (me, devices, workers) {
                (Ok(me), Ok(devices), Ok(workers)) => Seen {
                    name: me.name.or(Some(me.user)),
                    devices,
                    workers,
                    ..Seen::default()
                },
                (Err(vivianne_hub_client::Error::SignedOut), ..) => Seen {
                    signed_out: true,
                    ..Seen::default()
                },
                _ => Seen {
                    problem: Some(UNREACHED.to_owned()),
                    ..with(|kept| kept.seen.clone())
                },
            }
        }
    };
    with(|kept| {
        kept.seen = seen;
        kept.at = Some(Instant::now());
        kept.reading = false;
    });
}

/// What is known now. Read behind the caller when it is old, and waited for only the first time.
pub(crate) async fn seen() -> Seen {
    let (never, start) = with(|kept| {
        let old = kept.at.is_none_or(|at| at.elapsed() >= FRESH);
        let start = old && !kept.reading;
        kept.reading |= start;
        (kept.at.is_none(), start)
    });
    if start {
        let task = tokio::spawn(read());
        if never {
            let _ = tokio::time::timeout(FIRST, task).await;
        }
    }
    with(|kept| kept.seen.clone())
}

/// Reads again now, after something was changed.
pub(crate) async fn read_again() {
    let _ = tokio::time::timeout(FIRST, tokio::spawn(read())).await;
}

/// The models that can be picked here, as last found; empty until the first look is over.
pub(crate) fn seats() -> Vec<Seat> {
    let start = with(|kept| {
        let start = kept.seats_at.is_none_or(|at| at.elapsed() >= MODELS_FRESH);
        if start {
            kept.seats_at = Some(Instant::now());
        }
        start
    });
    // Asked from outside the runtime, only what is kept can be given.
    if start && let Ok(runtime) = tokio::runtime::Handle::try_current() {
        runtime.spawn(async {
            let found = crate::work::seats().await;
            with(|kept| kept.seats = found);
        });
    }
    with(|kept| kept.seats.clone())
}
