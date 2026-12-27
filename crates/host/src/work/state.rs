//! What a worker remembers between runs, under `~/.viv/superbot`: outside the folders jobs work in, so no job can
//! change it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use vivianne_projects::jobs::Device;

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
    /// The key each phone allowed here has: the service cannot bring another under its id.
    #[serde(default)]
    pinned: BTreeMap<String, String>,
    /// The phones that sent work and wait for a yes on this computer.
    #[serde(default)]
    pub asking: BTreeMap<String, Asking>,
}

/// A phone waiting for its yes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Asking {
    pub name: String,
    pub key: String,
    /// What it tried to start.
    pub wants: String,
}

/// A line from a phone as it may be shown: nothing unseen in it, and not long.
fn shown(text: &str, most: usize) -> String {
    let line = vivianne_core::guarded::seen(text.lines().next().unwrap_or_default());
    line.chars().take(most).collect()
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

    /// Whether this phone may give this computer work. A new one waits for a yes given here; one that gave work before
    /// there was such a step goes on as it was. A cloud machine has nobody at it and nothing of the person's.
    /// `false`: it waits, and is kept in `asking` with what it `wants`.
    pub fn admit(&mut self, phone: &Device, cloud: bool, wants: &str) -> bool {
        if cloud {
            return true;
        }
        match self.pinned.get(&phone.id) {
            Some(key) if *key == phone.key => return true,
            None if self.known.contains(&phone.id) => {
                self.pinned.insert(phone.id.clone(), phone.key.clone());
                return true;
            }
            // Another key under an id that is known: asked about like a new one.
            _ => {}
        }
        let what = Asking {
            name: shown(&phone.name, 60),
            key: phone.key.clone(),
            wants: shown(wants, 80),
        };
        self.asking.insert(phone.id.clone(), what);
        while self.asking.len() > 10 {
            self.asking.pop_first();
        }
        false
    }

    /// Whether this phone's work would be done now, without asking.
    pub fn allows(&self, phone: &Device) -> bool {
        match self.pinned.get(&phone.id) {
            Some(key) => *key == phone.key,
            None => self.known.contains(&phone.id),
        }
    }

    /// The phone was removed from the account: its yes goes, and its asking.
    pub fn drop_phone(&mut self, id: &str) {
        self.asking.remove(id);
        self.pinned.remove(id);
        self.known.remove(id);
    }

    /// The yes given to a phone on the account's list before it has asked for anything; its key is held from now.
    pub fn allow_listed(&mut self, phone: &Device) {
        self.asking.remove(&phone.id);
        self.known.insert(phone.id.clone());
        self.pinned.insert(phone.id.clone(), phone.key.clone());
    }

    /// The yes given on this computer. `false`: no such phone is waiting.
    pub fn allow(&mut self, id: &str) -> bool {
        let Some(asked) = self.asking.remove(id) else {
            return false;
        };
        self.known.insert(id.to_owned());
        self.pinned.insert(id.to_owned(), asked.key);
        true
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
    fn a_new_phone_waits_for_a_yes_here_and_one_that_gave_work_before_does_not() {
        let phone = |key: &str| Device {
            id: "p".to_owned(),
            name: "Pixel".to_owned(),
            key: key.to_owned(),
            since: 0,
        };
        let mut new = State::default();
        assert!(!new.admit(&phone("k1"), false, "Fix it\nand more"));
        assert_eq!(new.asking["p"].wants, "Fix it");
        assert!(new.admit(&phone("k1"), true, ""), "a cloud machine");
        assert!(new.allow("p") && !new.allow("p"));
        assert!(new.admit(&phone("k1"), false, ""));
        assert!(!new.admit(&phone("k2"), false, ""), "another key");
        new.drop_phone("p");
        assert!(new.asking.is_empty() && !new.admit(&phone("k1"), false, ""));
        let mut fresh = State::default();
        fresh.allow_listed(&phone("k1"));
        assert!(fresh.allows(&phone("k1")) && !fresh.allows(&phone("k2")));
        assert!(!fresh.admit(&phone("k2"), false, ""), "another key");
        let mut before: State = serde_json::from_str(r#"{"known":["p"]}"#).unwrap();
        assert!(before.admit(&phone("k1"), false, ""));
        assert!(
            !before.admit(&phone("k2"), false, ""),
            "pinned on first use"
        );
        let mut odd = phone("k3");
        odd.name = format!("Pi\u{202e}xel\u{7}{}", "x".repeat(100));
        assert!(!before.admit(&odd, false, ""));
        assert!(
            before.asking["p"].name.starts_with("Pixel") && before.asking["p"].name.len() == 60
        );
    }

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
