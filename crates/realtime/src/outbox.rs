//! Notes that could not be sent yet (offline, signed out) wait here, on disk, and go out in order when the link is back.
//! Each has an id the service ignores a second time, so a replay after a crash writes nothing twice.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// More than this and the oldest are dropped: a week offline should not become a flood.
pub const MAX_ITEMS: usize = 200;
const MAX_FILE: u64 = 512 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub project: String,
    pub kind: String,
    pub text: String,
}

#[derive(Debug)]
pub struct Outbox {
    path: PathBuf,
    items: Vec<Item>,
}

impl Outbox {
    /// Reads the queue at `path`. A missing, oversized or damaged file is an empty queue, not an error: losing a few
    /// unsent notes is better than a client that will not start.
    #[must_use]
    pub fn open(path: &Path) -> Self {
        let items = fs::metadata(path)
            .ok()
            .filter(|m| m.len() <= MAX_FILE)
            .and_then(|_| fs::read_to_string(path).ok())
            .and_then(|t| serde_json::from_str::<Vec<Item>>(&t).ok())
            .unwrap_or_default();
        Self {
            path: path.to_owned(),
            items,
        }
    }

    #[must_use]
    pub fn pending(&self) -> &[Item] {
        &self.items
    }

    /// Adds one (the same id twice is one) and saves.
    ///
    /// # Errors
    /// The file could not be written.
    pub fn push(&mut self, item: Item) -> io::Result<()> {
        if self.items.iter().any(|i| i.id == item.id) {
            return Ok(());
        }
        self.items.push(item);
        let extra = self.items.len().saturating_sub(MAX_ITEMS);
        self.items.drain(..extra);
        self.save()
    }

    /// The service has it: forget it.
    ///
    /// # Errors
    /// The file could not be written.
    pub fn ack(&mut self, id: &str) -> io::Result<()> {
        let before = self.items.len();
        self.items.retain(|i| i.id != id);
        if self.items.len() == before {
            Ok(())
        } else {
            self.save()
        }
    }

    fn save(&self) -> io::Result<()> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("tmp");
        fs::write(
            &tmp,
            serde_json::to_vec(&self.items).map_err(io::Error::other)?,
        )?;
        fs::rename(&tmp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str) -> Item {
        Item {
            id: id.into(),
            project: "p1".into(),
            kind: "note".into(),
            text: format!("text {id}"),
        }
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("viv-outbox-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn what_is_queued_survives_a_restart_and_is_forgotten_when_acknowledged() {
        let path = dir("keep").join("outbox.json");
        let mut box_ = Outbox::open(&path);
        box_.push(item("a")).unwrap();
        box_.push(item("b")).unwrap();
        box_.push(item("a")).unwrap();
        assert_eq!(Outbox::open(&path).pending().len(), 2);
        let mut again = Outbox::open(&path);
        again.ack("a").unwrap();
        assert_eq!(Outbox::open(&path).pending(), [item("b")]);
        assert!(!path.with_extension("tmp").exists());
    }

    #[test]
    fn a_long_outage_drops_the_oldest_and_a_damaged_file_is_an_empty_queue() {
        let path = dir("cap").join("outbox.json");
        let mut box_ = Outbox::open(&path);
        for n in 0..MAX_ITEMS + 5 {
            box_.push(item(&n.to_string())).unwrap();
        }
        assert_eq!(
            (box_.pending().len(), box_.pending()[0].id.as_str()),
            (MAX_ITEMS, "5")
        );
        fs::write(&path, "{ not json").unwrap();
        assert!(Outbox::open(&path).pending().is_empty());
        fs::write(&path, vec![b' '; usize::try_from(MAX_FILE + 1).unwrap()]).unwrap();
        assert!(Outbox::open(&path).pending().is_empty());
    }
}
