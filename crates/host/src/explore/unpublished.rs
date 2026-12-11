//! Changes to a project's page kept on this computer until they are published: new text, pictures picked here, video
//! links, removals and changelog entries. While a draft is open, every change to the page goes into it instead of to
//! the service; the page shows the draft applied, to the person editing only. Publishing sends the changes in the
//! order they were made, dropping each once the service has it, so a publish that stops part way picks up where it
//! stopped. One file per service and project, under `~/.viv/hub/unpublished`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use vivianne_projects::model::ProjectId;
use vivianne_projects::page::{MediaKind, WriteChange};

use super::actions::Draft;

/// The prefix of an id the page gives a picture, video or entry that exists only in the draft.
pub const DRAFT_ID: &str = "draft-";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Unpublished {
    /// The project's revision when the draft was started; the live page has moved on when it differs.
    pub revision: u64,
    /// The text, category and tags as they will be.
    pub listing: Option<Draft>,
    pub steps: Vec<Step>,
    /// The next step's key.
    pub next: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    /// Names what this step adds while it is a draft, as `draft-<key>`.
    pub key: u32,
    #[serde(flatten)]
    pub change: Change,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "change", rename_all = "camelCase")]
pub enum Change {
    /// A picture file picked on this computer.
    Upload {
        kind: MediaKind,
        path: String,
        caption: String,
    },
    AddVideo {
        url: String,
        caption: String,
    },
    RemoveMedia {
        id: String,
    },
    WriteChange {
        id: Option<String>,
        entry: WriteChange,
    },
    RemoveChange {
        id: String,
    },
}

/// The step a draft id names.
fn key_of(id: &str) -> Option<u32> {
    id.strip_prefix(DRAFT_ID)?.parse().ok()
}

impl Unpublished {
    #[must_use]
    pub fn new(revision: u64) -> Self {
        Self {
            revision,
            ..Self::default()
        }
    }

    /// How many changes publishing would send.
    #[must_use]
    pub fn count(&self) -> usize {
        self.steps.len() + usize::from(self.listing.is_some())
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.count() == 0
    }

    /// Takes in one change. Undoing something only the draft holds drops it instead of asking the service to.
    pub fn record(&mut self, change: Change) {
        match &change {
            Change::RemoveMedia { id } | Change::RemoveChange { id } => {
                if let Some(key) = key_of(id) {
                    self.steps.retain(|s| s.key != key);
                    return;
                }
            }
            Change::WriteChange {
                id: Some(id),
                entry,
            } => {
                if let Some(key) = key_of(id) {
                    if let Some(Step {
                        change: Change::WriteChange { entry: kept, .. },
                        ..
                    }) = self.steps.iter_mut().find(|s| s.key == key)
                    {
                        *kept = entry.clone();
                    }
                    return;
                }
                // A second rewrite of the same live entry replaces the first.
                self.steps.retain(|s| !matches!(&s.change, Change::WriteChange { id: Some(other), .. } if other == id));
            }
            // One icon: a newer pick replaces an older one.
            Change::Upload {
                kind: MediaKind::Icon,
                ..
            } => self.steps.retain(|s| {
                !matches!(
                    s.change,
                    Change::Upload {
                        kind: MediaKind::Icon,
                        ..
                    }
                )
            }),
            _ => {}
        }
        self.steps.push(Step {
            key: self.next,
            change,
        });
        self.next += 1;
    }
}

/// Where the drafts of the service at `address` are kept.
fn file(dir: &Path, address: &str, project: &ProjectId) -> Option<PathBuf> {
    // FNV-1a of the address: one folder name per service, with nothing of the address in it.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in address.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
    }
    let plain = !project.0.is_empty()
        && project.0.len() <= 64
        && project
            .0
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    plain.then(|| {
        dir.join(format!("{hash:016x}"))
            .join(format!("{}.json", project.0))
    })
}

/// The draft kept for `project`, if there is one. A file that cannot be read is treated as none.
#[must_use]
pub fn load(dir: &Path, address: &str, project: &ProjectId) -> Option<Unpublished> {
    let text = std::fs::read_to_string(file(dir, address, project)?).ok()?;
    serde_json::from_str(&text).ok()
}

/// Keeps `draft`, or forgets it when it holds nothing.
///
/// # Errors
/// The file could not be written or removed.
pub fn save(
    dir: &Path,
    address: &str,
    project: &ProjectId,
    draft: &Unpublished,
) -> Result<(), String> {
    let path = file(dir, address, project).ok_or("that project id can't name a file")?;
    if draft.is_empty() {
        return match std::fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.to_string()),
            _ => Ok(()),
        };
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(draft).map_err(|e| e.to_string())?;
    let partial = path.with_extension("json.partial");
    std::fs::write(&partial, text).map_err(|e| e.to_string())?;
    std::fs::rename(&partial, &path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(version: &str) -> WriteChange {
        WriteChange {
            version: version.into(),
            released_on: "2026-12-11".into(),
            notes: String::new(),
        }
    }

    #[test]
    fn undoing_what_only_the_draft_holds_drops_it() {
        let mut draft = Unpublished::new(3);
        draft.record(Change::AddVideo {
            url: "https://youtu.be/a".into(),
            caption: String::new(),
        });
        draft.record(Change::WriteChange {
            id: None,
            entry: entry("v1"),
        });
        draft.record(Change::WriteChange {
            id: Some("draft-1".into()),
            entry: entry("v1.0.1"),
        });
        assert_eq!(draft.steps.len(), 2);
        assert!(
            matches!(&draft.steps[1].change, Change::WriteChange { entry, .. } if entry.version == "v1.0.1")
        );
        draft.record(Change::RemoveMedia {
            id: "draft-0".into(),
        });
        draft.record(Change::RemoveMedia { id: "live".into() });
        assert_eq!(draft.steps.len(), 2);
        assert!(matches!(&draft.steps[1].change, Change::RemoveMedia { id } if id == "live"));
    }

    #[test]
    fn a_newer_icon_or_rewrite_replaces_the_older_one() {
        let mut draft = Unpublished::new(0);
        for path in ["a.png", "b.png"] {
            draft.record(Change::Upload {
                kind: MediaKind::Icon,
                path: path.into(),
                caption: String::new(),
            });
        }
        for version in ["v2", "v2.0"] {
            draft.record(Change::WriteChange {
                id: Some("c1".into()),
                entry: entry(version),
            });
        }
        assert_eq!(draft.steps.len(), 2);
        assert!(matches!(&draft.steps[0].change, Change::Upload { path, .. } if path == "b.png"));
    }

    #[test]
    fn a_draft_is_kept_per_service_and_forgotten_when_empty() {
        let dir = std::env::temp_dir().join(format!("viv-unpublished-{}", uuid::Uuid::new_v4()));
        let project = ProjectId("p1".into());
        let mut draft = Unpublished::new(7);
        draft.record(Change::RemoveChange { id: "c".into() });
        save(&dir, "https://a.example", &project, &draft).unwrap();
        assert_eq!(load(&dir, "https://a.example", &project), Some(draft));
        assert_eq!(load(&dir, "https://b.example", &project), None);
        save(&dir, "https://a.example", &project, &Unpublished::new(7)).unwrap();
        assert_eq!(load(&dir, "https://a.example", &project), None);
        assert!(file(&dir, "x", &ProjectId("../up".into())).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
