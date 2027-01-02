//! The task suite: tasks kept in the repository under `lab/<split>/<id>/`, each a request, a starting workspace and
//! a check, and the fixed split of those tasks into search, dev and test by the suite's seed (`lab/seed`).
//!
//! A task folder holds `task.json` (`request`, `check`, optional `timeout_secs`) and `workspace/`, copied fresh for
//! every trial. The check is a command run in the trial's copy after the agent has finished. It passes or fails as a
//! whole by its exit code, or it prints one line per criterion, `PASS <name>` or `FAIL <name>`, and is scored by those.
//! Either way it first prints `CHECK STARTED` ([`STARTED`]), so a check that never ran is not taken for a failure.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The three parts of a suite. The loop tunes on dev, a proposer may read search and dev, and test is held out:
/// it runs only to report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Split {
    Search,
    Dev,
    Test,
}

impl Split {
    pub const ALL: [Self; 3] = [Self::Search, Self::Dev, Self::Test];

    /// Its folder under `lab/`, and its name on the command line.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Search => "search",
            Self::Dev => "dev",
            Self::Test => "test",
        }
    }

    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "search" => Some(Self::Search),
            "dev" => Some(Self::Dev),
            "test" => Some(Self::Test),
            _ => None,
        }
    }
}

/// Which part a task belongs to, from its id and the suite's seed alone: adding a task never moves another one. About
/// a fifth goes to search, three tenths to dev and the rest to test.
#[must_use]
pub fn split_of(id: &str, seed: &str) -> Split {
    let hash = format!("{seed}\n{id}")
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    match hash % 10 {
        0 | 1 => Split::Search,
        2..=4 => Split::Dev,
        _ => Split::Test,
    }
}

/// What `task.json` holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    /// What the agent is asked, as a person would ask it.
    pub request: String,
    /// The command that checks the result, run in the trial's workspace. `{task}` in it stands for the task's own
    /// folder, where a check script can live out of the agent's reach.
    pub check: String,
    /// How long the agent may take before the trial counts as a failure.
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
}

fn default_timeout() -> u64 {
    600
}

/// A task as found on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: String,
    pub spec: Spec,
    /// The workspace each trial starts from.
    pub workspace: PathBuf,
    pub split: Split,
}

/// The suite's seed, from `lab/seed` (one line). A suite without one cannot be split, so it is an error.
pub fn seed(lab: &Path) -> Result<String, String> {
    let path = lab.join("seed");
    std::fs::read_to_string(&path)
        .map(|text| text.trim().to_owned())
        .map_err(|e| format!("cannot read {}: {e}", path.display()))
}

/// Every task of the suite, or of one split, sorted by split and id. Tasks live in `lab/<split>/<id>/`, and a task
/// in a folder other than the one the seed gives it is an error: the split is fixed by the seed, never chosen by hand.
/// So is a folder whose `task.json` does not read: a suite that quietly shrinks would change every score.
pub fn load(lab: &Path, only: Option<Split>) -> Result<Vec<Task>, String> {
    let seed = seed(lab)?;
    let mut tasks = Vec::new();
    for split in Split::ALL {
        if only.is_some_and(|wanted| wanted != split) {
            continue;
        }
        let root = lab.join(split.name());
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in entries {
            let dir = entry.map_err(|e| e.to_string())?.path();
            if dir.is_dir() {
                tasks.push(read_task(&dir, split, &seed)?);
            }
        }
    }
    tasks.sort_by(|a, b| (a.split.name(), &a.id).cmp(&(b.split.name(), &b.id)));
    Ok(tasks)
}

fn read_task(dir: &Path, split: Split, seed: &str) -> Result<Task, String> {
    let id = dir
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("{} has no usable name", dir.display()))?
        .to_owned();
    let belongs = split_of(&id, seed);
    if belongs != split {
        return Err(format!(
            "{} is in {} but the seed puts it in {}: move it there",
            dir.display(),
            split.name(),
            belongs.name()
        ));
    }
    let file = dir.join("task.json");
    let text = std::fs::read_to_string(&file)
        .map_err(|e| format!("cannot read {}: {e}", file.display()))?;
    let spec: Spec = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    let workspace = dir.join("workspace");
    if !workspace.is_dir() {
        return Err(format!("{} has no workspace folder", dir.display()));
    }
    Ok(Task {
        id,
        spec,
        workspace,
        split,
    })
}

/// The line a check prints before anything else, before it loads anything of the agent's. Without it the check never
/// really ran (no interpreter, a missing file, a typo), which says nothing about the harness.
pub const STARTED: &str = "CHECK STARTED";

/// The criteria a check's output reports: passed and total, or `None` when the check never started (no [`STARTED`]
/// line). Lines `PASS <name>` and `FAIL <name>` count one each; with none, the exit code decides, as one criterion.
#[must_use]
pub fn criteria(output: &str, succeeded: bool) -> Option<(u32, u32)> {
    let (mut started, mut passed, mut total) = (false, 0, 0);
    for line in output.lines().map(str::trim) {
        if line == STARTED {
            started = true;
        } else if line.starts_with("PASS ") {
            passed += 1;
            total += 1;
        } else if line.starts_with("FAIL ") {
            total += 1;
        }
    }
    if !started {
        return None;
    }
    Some(if total == 0 {
        (u32::from(succeeded), 1)
    } else {
        (passed, total)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_keeps_its_split_whatever_else_is_added() {
        let first = split_of("fix-parser", "s1");
        for _ in 0..3 {
            assert_eq!(split_of("fix-parser", "s1"), first);
        }
        let parts: Vec<Split> = (0..200).map(|i| split_of(&format!("t{i}"), "s1")).collect();
        let dev = parts.iter().filter(|s| **s == Split::Dev).count();
        let test = parts.iter().filter(|s| **s == Split::Test).count();
        assert!((40..=80).contains(&dev), "dev {dev}");
        assert!((80..=120).contains(&test), "test {test}");
    }

    #[test]
    fn criteria_come_from_the_lines_or_else_the_exit_code() {
        let ran = |rest: &str| format!("{STARTED}\n{rest}");
        assert_eq!(
            criteria(&ran("PASS a\nFAIL b\n  PASS c\nnoise"), false),
            Some((2, 3))
        );
        assert_eq!(criteria(&ran("all good"), true), Some((1, 1)));
        assert_eq!(criteria(&ran(""), false), Some((0, 1)));
    }

    #[test]
    fn a_check_that_never_started_scores_nothing() {
        // python missing, or the check file not found: no start line, so the trial is not a zero but invalid.
        assert_eq!(criteria("python: can't open file 'check.py'", false), None);
        assert_eq!(criteria("PASS looks fine", true), None);
    }

    #[test]
    fn a_task_folder_reads_into_a_task_only_in_its_own_split() {
        let lab = std::env::temp_dir().join(format!("viv-lab-suite-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&lab);
        let home = split_of("hello", "s1");
        let task = lab.join(home.name()).join("hello");
        std::fs::create_dir_all(task.join("workspace")).expect("dirs");
        std::fs::write(lab.join("seed"), "s1\n").expect("seed");
        std::fs::write(
            task.join("task.json"),
            r#"{"request":"say hi","check":"true"}"#,
        )
        .expect("spec");
        let tasks = load(&lab, None).expect("loads");
        assert_eq!(tasks.len(), 1);
        assert_eq!((tasks[0].spec.timeout_secs, tasks[0].split), (600, home));
        let other = Split::ALL
            .into_iter()
            .find(|s| *s != home)
            .expect("another split");
        assert!(load(&lab, Some(other)).expect("loads").is_empty());
        std::fs::write(
            task.join("task.json"),
            r#"{"request":"x","check":"y","extra":1}"#,
        )
        .expect("spec");
        assert!(load(&lab, None).is_err(), "an unknown field is refused");
        std::fs::write(task.join("task.json"), r#"{"request":"x","check":"y"}"#).expect("spec");
        let moved = lab.join(other.name()).join("hello");
        std::fs::create_dir_all(lab.join(other.name())).expect("dir");
        std::fs::rename(&task, &moved).expect("move");
        assert!(load(&lab, None).is_err(), "a task moved by hand is refused");
        let _ = std::fs::remove_dir_all(&lab);
    }
}
