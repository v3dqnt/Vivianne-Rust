//! What a worker remembers between runs, under `~/.viv/superbot`: outside the folders jobs work in, so no job can
//! change it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

const DAY: u64 = 24 * 60 * 60 * 1000;
/// An order older than this is not done. What was done is remembered for a day longer, so none is done twice.
const OLDEST: u64 = 7 * DAY;

/// Whether this computer does jobs, and its name to the service. Being signed in is enough: only the person's own `off`
/// keeps it from them.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct Switch {
    /// Not the `on` of earlier versions: that said `false` for everybody who had never chosen.
    #[serde(default)]
    pub off: bool,
    #[serde(default)]
    pub id: String,
}

/// Where a conversation from the phone goes on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Going {
    pub thread: String,
    /// The last job done in it.
    pub last: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct State {
    #[serde(default)]
    pub chats: BTreeMap<String, Going>,
    /// The jobs taken, and when each order was written.
    #[serde(default)]
    taken: BTreeMap<String, u64>,
    /// When the keys last unpacked were left with the service.
    #[serde(default)]
    pub parcel_at: u64,
    /// The phones that gave work here before.
    #[serde(default)]
    pub known: BTreeSet<String>,
}

pub(super) fn load<T: Default + serde::de::DeserializeOwned>(name: &str) -> T {
    super::home()
        .ok()
        .and_then(|h| std::fs::read(h.join(name)).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub(super) fn save(name: &str, value: &impl Serialize) -> Result<(), String> {
    let path: PathBuf = super::home()?.join(name);
    vivianne_ai::paths::write_json_atomic(&path, value)
}

impl Switch {
    pub fn load() -> Self {
        load("worker.json")
    }
    pub fn save(&self) -> Result<(), String> {
        save("worker.json", self)
    }
}

impl State {
    pub fn load() -> Self {
        load("state.json")
    }
    pub fn save(&self) -> Result<(), String> {
        save("state.json", self)
    }

    /// Takes an order, once. `Err` says why not.
    pub fn take(&mut self, id: &str, written: u64, now: u64) -> Result<(), String> {
        if written.saturating_add(OLDEST) < now || written > now + DAY {
            return Err("It was written too long ago, or the phone's clock is wrong.".to_owned());
        }
        self.taken.retain(|_, at| *at + OLDEST + DAY >= now);
        if self.taken.insert(id.to_owned(), written).is_some() {
            return Err("It was done here before.".to_owned());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_order_is_taken_once_and_not_when_it_is_old() {
        let mut state = State::default();
        let now = 100 * DAY;
        assert!(state.take("a", now, now).is_ok());
        assert!(state.take("a", now, now + 1).is_err());
        assert!(
            state.take("a", now, now + OLDEST).is_err(),
            "still remembered"
        );
        assert!(state.take("b", now - OLDEST - 1, now).is_err());
        assert!(state.take("c", now + 2 * DAY, now).is_err());
        // Forgotten only once it is too old to be taken.
        assert!(state.take("d", now + 9 * DAY, now + 9 * DAY).is_ok());
        assert!(!state.taken.contains_key("a"));
        assert!(state.take("a", now, now + 9 * DAY).is_err());
    }
}
