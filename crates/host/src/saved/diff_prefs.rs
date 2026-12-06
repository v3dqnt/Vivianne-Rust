//! How diffs are shown, everywhere: stacked or side by side, whitespace-only edits hidden or not, files open or
//! folded, and the colours of additions and deletions. Kept with the interface state; read from memory after the
//! first time, since counts ask on every drawing.

use std::sync::{PoisonError, RwLock};

use serde::{Deserialize, Serialize};

/// The colours of additions and deletions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Colors {
    #[default]
    RedGreen,
    /// Told apart without seeing red from green.
    BlueOrange,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffPrefs {
    #[serde(default)]
    pub side_by_side: bool,
    #[serde(default)]
    pub hide_whitespace: bool,
    /// Files start folded.
    #[serde(default)]
    pub folded: bool,
    #[serde(default)]
    pub colors: Colors,
}

/// Added and removed in blue and orange, readable on dark and light surfaces.
const BLUE_ORANGE: (u32, u32) = (0x4c9be8, 0xe08a3c);

impl DiffPrefs {
    /// The two colours that replace the theme's, when they are not the theme's.
    #[must_use]
    pub fn replaced(self) -> Option<(u32, u32)> {
        match self.colors {
            Colors::RedGreen => None,
            Colors::BlueOrange => Some(BLUE_ORANGE),
        }
    }
}

static HELD: RwLock<Option<DiffPrefs>> = RwLock::new(None);

#[must_use]
pub fn get() -> DiffPrefs {
    if let Some(held) = *HELD.read().unwrap_or_else(PoisonError::into_inner) {
        return held;
    }
    let read = crate::saved::ui_state::load().diff;
    *HELD.write().unwrap_or_else(PoisonError::into_inner) = Some(read);
    read
}

pub fn set(prefs: DiffPrefs) {
    *HELD.write().unwrap_or_else(PoisonError::into_inner) = Some(prefs);
    crate::saved::ui_state::save_diff(prefs);
}

fn bare(line: &str) -> String {
    line.chars()
        .skip(1)
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// `patch` with edits that change only whitespace shown as unchanged lines: a run of removed lines followed by as
/// many added ones that say the same without spaces. Line counts in the hunk headers stay true, since each pair
/// becomes one line on both sides.
#[must_use]
pub fn hide_whitespace(patch: &str) -> String {
    let lines: Vec<&str> = patch.lines().collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut in_hunk = false;
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        if line.starts_with("@@") {
            in_hunk = true;
        } else if line.starts_with("diff --git") {
            in_hunk = false;
        }
        if !(in_hunk && line.starts_with('-')) {
            out.push(line.to_owned());
            at += 1;
            continue;
        }
        let removed = lines[at..]
            .iter()
            .take_while(|l| l.starts_with('-'))
            .count();
        let added = lines[at + removed..]
            .iter()
            .take_while(|l| l.starts_with('+'))
            .count();
        let (old, new) = (
            &lines[at..at + removed],
            &lines[at + removed..at + removed + added],
        );
        if removed == added && old.iter().zip(new).all(|(o, n)| bare(o) == bare(n)) {
            out.extend(new.iter().map(|n| format!(" {}", &n[1..])));
        } else {
            out.extend(old.iter().chain(new).map(|l| (*l).to_owned()));
        }
        at += removed + added;
    }
    let mut joined = out.join("\n");
    if patch.ends_with('\n') {
        joined.push('\n');
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whitespace_pairs_become_context_and_everything_else_stays() {
        let patch = "--- a/x\n+++ b/x\n@@ -1,3 +1,3 @@\n keep\n-  a(1);\n-b\n+    a( 1 );\n+c\n";
        let hidden = hide_whitespace(patch);
        // The whole run of removed and added lines is one change, and one of its lines differs: nothing is hidden.
        assert_eq!(hidden, patch);
        let patch =
            "--- a/x\n+++ b/x\n@@ -1,3 +1,3 @@\n keep\n-  a(1);\n+    a( 1 );\n mid\n-old\n+new\n";
        let hidden = hide_whitespace(patch);
        assert_eq!(
            hidden,
            "--- a/x\n+++ b/x\n@@ -1,3 +1,3 @@\n keep\n     a( 1 );\n mid\n-old\n+new\n"
        );
        assert!(hide_whitespace("-- not in a hunk").starts_with("--"));
        assert_eq!(DiffPrefs::default().replaced(), None);
        assert!(
            DiffPrefs {
                colors: Colors::BlueOrange,
                ..DiffPrefs::default()
            }
            .replaced()
            .is_some()
        );
    }
}
