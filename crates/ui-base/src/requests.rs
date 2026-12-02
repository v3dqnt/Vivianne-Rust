//! What other screens ask the app to do: they cannot reach the threads themselves, so they leave a request here and the
//! app's loop takes it.

use std::sync::{Mutex, PoisonError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    OpenThread(String),
    CreateTaskInChat,
    /// Show a thread and give it a message; a busy thread gets it when it stops.
    Deliver { thread: String, text: String },
}

static ASKED: Mutex<Vec<Ask>> = Mutex::new(Vec::new());

pub fn ask(what: Ask) {
    ASKED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(what);
}

pub fn take() -> Vec<Ask> {
    std::mem::take(&mut *ASKED.lock().unwrap_or_else(PoisonError::into_inner))
}
