//! The browser's skill file: Vercel's own text for the installed version, with what was learned on this machine added
//! at the end, written where the skills loader looks (`~/.viv/skills/agent-browser/SKILL.md`).
//!
//! The vendor's text is fetched from the project's own repository at the tag of the installed version (one small file,
//! kept beside the notes so it is fetched once per version). When the program or the learned advice changes, the file
//! is written again, so an update from the vendor and a lesson from this machine both end up in the one file. The
//! desktop program has no skill file of its own, so only the browser has one.
//!
//! Vercel's text teaches the program's command line. In Vivianne the same commands are the `mcp__browser__*` tools,
//! which apply the domain limits, mark page text as web text and check what is typed, so the file opens with a note
//! saying so. It exists only while browser use is on.

use std::path::PathBuf;
use std::time::Duration;

use super::{Kind, folder, learned, vendor};

const RAW: &str = "https://raw.githubusercontent.com/vercel-labs/agent-browser/";
const MAX_BYTES: usize = 200 * 1024;
const MARK: &str = "<!-- viv-merged-skill -->";
const NOTE: &str = "In Vivianne these commands are the browser tools (`mcp__browser__*`), one for one. Use those tools. Never run `agent-browser` from the shell: that skips the domain limits and the checks on what is typed. A command below with no browser tool is not available.";
/// Seconds before a failed fetch is tried again.
const RETRY: u64 = 86_400;

/// The `1.2.3` in what the program said about itself, if there is one.
fn semver(said: &str) -> Option<String> {
    said.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .find(|part| {
            let nums: Vec<&str> = part.split('.').collect();
            nums.len() == 3 && nums.iter().all(|n| !n.is_empty() && n.len() <= 6)
        })
        .map(str::to_owned)
}

fn target() -> Option<PathBuf> {
    Some(
        crate::host::viv_home()
            .ok()?
            .join("skills")
            .join("agent-browser")
            .join("SKILL.md"),
    )
}

/// The vendor's text with this machine's advice after it. `None` when the vendor's text is not a skill file.
#[must_use]
pub fn merge(vendor_text: &str, version: &str, advice: &str) -> Option<String> {
    let rest = vendor_text.strip_prefix("---")?;
    let (front, body) = rest.split_once("\n---")?;
    let mut head = String::from("---\nname: agent-browser");
    for line in front.lines().skip_while(|l| l.trim().is_empty()) {
        let key = line.split(':').next().unwrap_or("").trim();
        if key == "description" {
            head.push('\n');
            head.push_str(line);
        }
    }
    let advice = advice.trim();
    let mut out = format!(
        "{head}\n---\n{MARK}\n{NOTE}\n\n<!-- Vercel's text for agent-browser {version}, from its repository; the part after the last rule is learned on this machine. Written again when either changes. -->{body}"
    );
    if !advice.is_empty() {
        out.push_str("\n\n---\n");
        out.push_str(advice);
        out.push('\n');
    }
    Some(out)
}

async fn fetch(version: &str) -> Option<String> {
    let url = format!("{RAW}v{version}/skill-data/core/SKILL.md");
    let client = reqwest::Client::builder()
        .user_agent("vivianne")
        .timeout(Duration::from_secs(30))
        .build()
        .ok()?;
    let bytes = client
        .get(url)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .bytes()
        .await
        .ok()?;
    if bytes.len() > MAX_BYTES {
        return None;
    }
    let text = String::from_utf8(bytes.to_vec()).ok()?;
    text.starts_with("---").then_some(text)
}

/// Brings the file up to date. Does nothing when the program is not installed, its version is unknown, the vendor's
/// text cannot be had, or the person has a skill of that name of their own.
pub async fn sync() {
    let (Some(dir), Some(file)) = (folder(Kind::Browser), target()) else {
        return;
    };
    let ours = std::fs::read_to_string(&file).is_ok_and(|t| t.contains(MARK)) || !file.exists();
    if !ours {
        return;
    }
    if !crate::browser::enabled() {
        // Browser use is off: the file goes, so the model is not taught a program it has no tools for.
        if file.is_file() {
            let _ = std::fs::remove_file(&file);
        }
        return;
    }
    let Some(version) = semver(&vendor::version(Kind::Browser)) else {
        return;
    };
    let cached = dir.join(format!("vendor-skill-{version}.md"));
    let vendor_text = if let Ok(text) = std::fs::read_to_string(&cached) {
        text
    } else {
        let failed = dir.join(format!("vendor-skill-{version}.failed"));
        let tried = std::fs::metadata(&failed)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok());
        if tried.is_some_and(|ago| ago.as_secs() < RETRY) {
            return;
        }
        let Some(text) = fetch(&version).await else {
            let _ = std::fs::create_dir_all(&dir);
            let _ = crate::pack::write_file(&failed, b"failed");
            return;
        };
        let _ = std::fs::remove_file(&failed);
        let _ = std::fs::create_dir_all(&dir);
        let _ = crate::pack::write_file(&cached, text.as_bytes());
        text
    };
    let Some(merged) = merge(&vendor_text, &version, &learned::guide(Kind::Browser)) else {
        return;
    };
    if std::fs::read_to_string(&file).is_ok_and(|now| now == merged) {
        return;
    }
    let _ = crate::pack::write_file(&file, merged.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_found_in_what_the_program_says() {
        assert_eq!(semver("agent-browser 0.43.0"), Some("0.43.0".to_owned()));
        assert_eq!(semver("v1.2.30\n"), Some("1.2.30".to_owned()));
        assert_eq!(semver("no number here"), None);
    }

    #[test]
    fn the_vendor_text_comes_first_and_the_advice_after_it() {
        let vendor = "---\nname: core\ndescription: Use for browsers.\nallowed-tools: Bash(x:*)\n---\n\n# Core\nSteps.\n";
        let out = merge(vendor, "0.43.0", "\n\nLearned on this machine:\n- Do: wait").unwrap();
        assert!(out.starts_with("---\nname: agent-browser\ndescription: Use for browsers.\n---"));
        assert!(!out.contains("allowed-tools"));
        assert!(out.find("# Core").unwrap() < out.find("Learned on this machine").unwrap());
        assert!(out.contains(MARK));
        assert!(out.contains("Never run `agent-browser` from the shell"));
        let bare = merge(vendor, "0.43.0", "").unwrap();
        assert!(!bare.contains("Learned"));
        assert!(merge("no front matter", "1.0.0", "").is_none());
    }
}
