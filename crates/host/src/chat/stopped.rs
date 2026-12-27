//! What a stopped run added is taken back out of the saved copy too: the run saved itself as it went.

use std::path::Path;

use vivianne_core::{Message, Mode};
use vivianne_runtime::store;

pub(super) fn take_back(thread: &str, folder: &Path, mode: Mode, before: &[Message]) {
    // Handed-over work's thread is its record and is kept; a phone's job also keeps what was asked of it.
    let origin = store::whereabouts(thread).map(|(_, origin)| origin);
    let (handed, job) =
        origin.map_or_else(Default::default, |o| (o.handed.is_some(), o.job.is_some()));
    let saved = match (before.is_empty() && !handed, job) {
        (true, true) => Ok(()),
        (true, false) => store::delete(thread),
        (false, _) => {
            store::checkpoint(thread, &folder.display().to_string(), "", "", mode, before)
        }
    };
    let _ = saved;
}
