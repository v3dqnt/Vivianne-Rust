//! What is known of the vendor's side, so advice learned against an older release can be told from advice learned
//! against this one, and the failure screenshots the person agreed to.
//!
//! Vercel's guidance for the two programs is not a file this build can read: `agent-browser` serves its skills from a
//! folder that its own installer lays down (and the single release file Vivianne downloads does not carry it), and
//! `agent-desktop` ships none. So the vendor's text is the guide compiled into this build, and what is watched for a
//! change is that guide together with the programs' version strings.

use std::path::PathBuf;
use std::time::Duration;

use super::{Kind, folder};

fn version_file(kind: Kind) -> Option<PathBuf> {
    Some(folder(kind)?.join("vendor-version.txt"))
}

/// The version the program last said it was.
#[must_use]
pub fn version(kind: Kind) -> String {
    version_file(kind)
        .and_then(|f| std::fs::read_to_string(f).ok())
        .map(|t| t.trim().to_owned())
        .unwrap_or_default()
}

fn binary(kind: Kind) -> Option<PathBuf> {
    match kind {
        Kind::Computer => crate::computer::installed_binary(),
        Kind::Browser => crate::browser::installed_binary(),
    }
}

/// Asks each installed program which version it is and keeps the answer. A program that does not answer leaves the last
/// answer as it was.
pub async fn refresh() {
    for kind in Kind::ALL {
        let Some(program) = binary(kind) else {
            continue;
        };
        let asked = tokio::time::timeout(
            Duration::from_secs(20),
            crate::proc::quiet(&program)
                .arg("--version")
                .stdin(std::process::Stdio::null())
                .kill_on_drop(true)
                .output(),
        )
        .await;
        let Ok(Ok(out)) = asked else { continue };
        let said = String::from_utf8_lossy(&out.stdout)
            .trim()
            .chars()
            .take(80)
            .collect::<String>();
        if let (false, Some(file)) = (said.is_empty(), version_file(kind)) {
            let _ = crate::pack::write_file(&file, said.as_bytes());
        }
    }
}

/// Days a failure screenshot is kept.
pub const SHOT_DAYS: u64 = 14;

fn shots(kind: Kind) -> Option<PathBuf> {
    Some(folder(kind)?.join("shots"))
}

/// Takes a screenshot after a failed call, in the background so the agent does not wait for it. Kept on this machine
/// only: never in a thread, never in memory, never in an export. Only the computer tool has one to take; the browser's
/// own screenshot tool is not offered, so there is nothing for it to capture.
pub fn failure_shot(kind: Kind) {
    if kind != Kind::Computer || !super::enabled() {
        return;
    }
    let (Some(program), Some(dir)) = (binary(kind), shots(kind)) else {
        return;
    };
    let Ok(handle) = tokio::runtime::Handle::try_current() else {
        return;
    };
    handle.spawn(async move {
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        prune(&dir);
        let file = dir.join(format!("{}.png", super::seconds()));
        let _ = tokio::time::timeout(
            Duration::from_secs(15),
            crate::proc::quiet(&program)
                .arg("screenshot")
                .arg(&file)
                .stdin(std::process::Stdio::null())
                .kill_on_drop(true)
                .output(),
        )
        .await;
    });
}

/// Deletes the screenshots that are past their time, whether or not another call has failed since.
pub fn prune_all() {
    for kind in Kind::ALL {
        if let Some(dir) = shots(kind) {
            prune(&dir);
        }
    }
}

/// Deletes screenshots older than [`SHOT_DAYS`] days.
pub fn prune(dir: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age.as_secs() > SHOT_DAYS * 86_400);
        if old {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_screenshots_go_and_new_ones_stay() {
        let dir = std::env::temp_dir().join(format!("viv-shots-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("new.png"), b"x").unwrap();
        prune(&dir);
        assert!(dir.join("new.png").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
