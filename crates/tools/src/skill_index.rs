//! The skill index: every skill and plugin command found on this computer, with where it lives.
//!
//! The roots are a fixed list (`skills::default_roots`), never a crawl of the disk: a skill's text becomes the
//! agent's instructions, so only folders a person's own tools put skills in are read. The result is kept in memory,
//! saved to `~/.viv/agent/skills-index.json` so the next start has it at once, and rebuilt on a background thread
//! when it is older than half a minute. A search or a model call never waits for a disk scan after the first.
//! The workspace's own `.viv/skills` and `.claude/skills` are two small folders and are read each time.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::skill_search::{self, SearchIndex};
use crate::skills::{self, Roots, Skill};

/// How long a scan is trusted before the next call starts another in the background.
const FRESH: Duration = Duration::from_secs(30);
/// The saved format's version; a file of another version is ignored and rebuilt.
const FORMAT: u32 = 1;
/// The largest index file read back (R3.7).
const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024;

/// The skills outside any workspace, with the search index worked out for them once.
#[derive(Debug)]
pub struct Held {
    skills: Vec<Skill>,
    index: SearchIndex,
}

impl Held {
    fn new(skills: Vec<Skill>) -> Self {
        let index = SearchIndex::new(&skills);
        Self { skills, index }
    }
}

struct Cached {
    at: Instant,
    held: Arc<Held>,
}

static CACHE: Mutex<Option<Cached>> = Mutex::new(None);
static REFRESHING: AtomicBool = AtomicBool::new(false);

#[derive(serde::Serialize, serde::Deserialize)]
struct Stored {
    version: u32,
    skills: Vec<Skill>,
}

/// Where the index is saved.
fn file() -> Option<PathBuf> {
    crate::host::viv_home()
        .ok()
        .map(|home| home.join("agent").join("skills-index.json"))
}

fn read_stored() -> Option<Vec<Skill>> {
    if cfg!(test) {
        return None;
    }
    let file = file()?;
    if std::fs::metadata(&file).ok()?.len() > MAX_FILE_BYTES {
        return None;
    }
    let stored: Stored = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
    (stored.version == FORMAT).then_some(stored.skills)
}

fn persist(skills: &[Skill]) {
    if cfg!(test) {
        return;
    }
    let Some(file) = file() else {
        return;
    };
    let stored = Stored {
        version: FORMAT,
        skills: skills.to_vec(),
    };
    // A failed save only costs the next start a scan.
    if let Ok(bytes) = serde_json::to_vec(&stored) {
        let _ = crate::pack::write_file(&file, &bytes);
    }
}

fn put(held: &Arc<Held>) {
    if let Ok(mut cache) = CACHE.lock() {
        *cache = Some(Cached {
            at: Instant::now(),
            held: Arc::clone(held),
        });
    }
}

/// Scans the fixed roots now, saves the result and keeps it in memory.
#[must_use]
pub fn refresh_now() -> Arc<Held> {
    let found = skill_search::with_categories(skills::discover(&skills::default_roots(None)));
    persist(&found);
    let held = Arc::new(Held::new(found));
    put(&held);
    held
}

fn refresh_in_background() {
    if REFRESHING.swap(true, Ordering::AcqRel) {
        return;
    }
    let started = std::thread::Builder::new()
        .name("skill-index".into())
        .spawn(|| {
            drop(refresh_now());
            REFRESHING.store(false, Ordering::Release);
        });
    if started.is_err() {
        REFRESHING.store(false, Ordering::Release);
    }
}

/// The skills outside any workspace: from memory, else from the saved file, else from a first scan.
fn global() -> Arc<Held> {
    let held = CACHE.lock().ok().and_then(|cache| {
        cache
            .as_ref()
            .map(|c| (c.at.elapsed(), Arc::clone(&c.held)))
    });
    if let Some((age, held)) = held {
        if age > FRESH {
            refresh_in_background();
        }
        return held;
    }
    if let Some(saved) = read_stored() {
        let saved = Arc::new(Held::new(saved));
        put(&saved);
        refresh_in_background();
        return saved;
    }
    refresh_now()
}

/// Every skill the person can reach from `workspace`: its own folders first, then the rest. A workspace skill
/// hides a global one of the same name.
#[must_use]
pub fn list(workspace: Option<&Path>) -> Vec<Skill> {
    let global = global();
    let Some(workspace) = workspace else {
        return global.skills.clone();
    };
    let project = Roots {
        project: skills::default_roots(Some(workspace)).project,
        ..Roots::default()
    };
    let mut all = skill_search::with_categories(skills::discover(&project));
    let taken: HashSet<String> = all.iter().map(|skill| skill.name.clone()).collect();
    all.extend(
        global
            .skills
            .iter()
            .filter(|s| !taken.contains(&s.name))
            .cloned(),
    );
    all
}

/// The skills that fit `query` from `workspace`, best first, at most `limit`, with their scores. The held index
/// answers for the global skills; the workspace's own few are searched alongside and win a tie.
#[must_use]
pub fn search(workspace: Option<&Path>, query: &str, limit: usize) -> Vec<(Skill, f32)> {
    let global = global();
    let mut found: Vec<(Skill, f32)> = Vec::new();
    let mut hidden = HashSet::new();
    if let Some(workspace) = workspace {
        let project = Roots {
            project: skills::default_roots(Some(workspace)).project,
            ..Roots::default()
        };
        let own = skill_search::with_categories(skills::discover(&project));
        hidden = own.iter().map(|skill| skill.name.clone()).collect();
        found.extend(
            SearchIndex::new(&own)
                .search(query, limit)
                .into_iter()
                .filter_map(|(at, score)| own.get(at).map(|s| (s.clone(), score + 0.01))),
        );
    }
    // Names the workspace hides can take some places, so ask for a few more than wanted.
    found.extend(
        global
            .index
            .search(query, limit + hidden.len())
            .into_iter()
            .filter_map(|(at, score)| global.skills.get(at).map(|s| (s, score)))
            .filter(|(skill, _)| !hidden.contains(&skill.name))
            .map(|(skill, score)| (skill.clone(), score)),
    );
    found.sort_by(|a, b| b.1.total_cmp(&a.1));
    found.truncate(limit);
    found
}

#[cfg(test)]
#[path = "skill_index_tests.rs"]
mod tests;
