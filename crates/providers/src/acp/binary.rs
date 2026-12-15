//! Coding agents the registry ships only as a program to download: Cursor and Google Antigravity. A
//! `cursor-agent` already on this computer is run as it is. Otherwise setting one up downloads the registry's
//! archive, from its maker's own address only, into `~/.viv/agents/<id>` and unpacks it there. Antigravity's
//! archive must match the registry's sha256, or it is deleted unopened.
//!
//! Other binary-only agents stay left out: each is someone's program run on this computer, so each is added
//! here by name, with the address it may come from.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde_json::Value;
use tokio::io::AsyncWriteExt;

use super::conn::{quiet, trace};
use super::install::{InstallProgress, Receipt, agent_dir, dir_bytes, write_receipt};
use super::registry::{Harness, mark_ready};

/// A downloadable agent run here, and where it may come from.
struct Known {
    id: &'static str,
    name: &'static str,
    /// A program of this name already on PATH is run as it is.
    program: Option<&'static str>,
    /// Arguments for that program.
    args: &'static [&'static str],
    host: &'static str,
    /// The registry must give the archive's sha256, and the download must match it.
    checksum: bool,
    description: &'static str,
}

const KNOWN: &[Known] = &[
    Known {
        id: "cursor",
        name: "Cursor",
        program: Some("cursor-agent"),
        args: &["acp"],
        host: "https://downloads.cursor.com/",
        checksum: false,
        description: "Cursor's coding agent. Set up downloads it (about 80 MB) from downloads.cursor.com. It is \
                      Cursor's proprietary software, under https://cursor.com/terms-of-service.",
    },
    Known {
        id: "antigravity-acp",
        name: "Google Antigravity",
        program: None,
        args: &[],
        host: "https://dl.google.com/agy-extensions/",
        checksum: true,
        description: "Google's Antigravity agent. Set up downloads it from dl.google.com and checks it against \
                      the registry's checksum. It is Google's proprietary software, under Google's terms.",
    },
];
/// The archive is about 80 MB: one far past that is not it.
const SIZE_LIMIT: u64 = 400 * 1024 * 1024;
const DOWNLOAD_LIMIT: Duration = Duration::from_mins(20);
const UNPACK_LIMIT: Duration = Duration::from_mins(5);
/// Many times what the real one unpacks to: past this the archive is not it.
const UNPACKED_LIMIT: u64 = 2 * 1024 * 1024 * 1024;
const UNPACKED_FILES: usize = 100_000;
const UNPACK_CHECK_EVERY: Duration = Duration::from_millis(500);

/// What setting a downloaded agent up fetches and then runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Download {
    url: String,
    /// The program in the unpacked archive, relative to it.
    command: PathBuf,
    /// Where the archive may come from, redirects included.
    host: &'static str,
    /// The archive's sha256 (lowercase hex), when it must match one.
    pub(super) sha256: Option<String>,
}

/// This computer, as the registry names it.
fn platform() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    format!("{os}-{}", std::env::consts::ARCH)
}

/// A registry entry that has no `npx` or `uvx` package, as something that can run, if it is one run here.
/// `installed` says whether a program is already on this computer's PATH.
pub(super) fn from_registry(agent: &Value, installed: impl Fn(&str) -> bool) -> Option<Harness> {
    let id = agent.get("id")?.as_str()?;
    let known = KNOWN.iter().find(|k| k.id == id)?;
    let text = |key: &str| agent.get(key).and_then(Value::as_str).unwrap_or_default();
    let mut harness = Harness {
        id: id.to_owned(),
        name: known.name.to_owned(),
        description: known.description.to_owned(),
        icon: agent.get("icon").and_then(Value::as_str).map(str::to_owned),
        available: true,
        ready: false,
        launcher: known.program.unwrap_or_default().to_owned(),
        args: known.args.iter().map(|a| (*a).to_owned()).collect(),
        env: HashMap::new(),
        package: None,
        extra: Vec::new(),
        managed: false,
        download: None,
    };
    if known.program.is_some_and(&installed) {
        return Some(harness);
    }
    let entry = agent.pointer(&format!("/distribution/binary/{}", platform()))?;
    let url = entry.get("archive")?.as_str()?;
    let command = inside(entry.get("cmd")?.as_str()?)?;
    if !url.starts_with(known.host) {
        return None;
    }
    let sha256 = entry
        .get("sha256")
        .and_then(Value::as_str)
        .map(str::to_ascii_lowercase);
    let well_formed = |s: &String| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
    if known.checksum && !sha256.as_ref().is_some_and(well_formed) {
        return None;
    }
    harness.args = entry
        .get("args")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|a| a.as_str().map(str::to_owned))
        .collect();
    harness.package = Some(format!("{id}@{}", text("version")));
    harness.download = Some(Download {
        url: url.to_owned(),
        command,
        host: known.host,
        sha256: sha256.filter(well_formed),
    });
    Some(harness)
}

/// A path the registry gave, if it stays inside the folder it is joined to.
fn inside(path: &str) -> Option<PathBuf> {
    let mut kept = PathBuf::new();
    for part in Path::new(&path.replace('\\', "/")).components() {
        match part {
            Component::Normal(name) => kept.push(name),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!kept.as_os_str().is_empty()).then_some(kept)
}

/// Downloads and unpacks the agent, telling `progress` how far it is.
pub(super) async fn install(
    harness: &Harness,
    download: &Download,
    progress: &(dyn Fn(InstallProgress) + Sync),
) -> Result<String, String> {
    let dir = agent_dir(&harness.id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let archive = dir.join(
        if download
            .url
            .rsplit('.')
            .next()
            .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
        {
            "download.zip"
        } else {
            "download.tar.gz"
        },
    );
    trace(&harness.name, format!("downloading {}", download.url));
    let fetched = tokio::time::timeout(DOWNLOAD_LIMIT, fetch(download, &archive, progress))
        .await
        .map_err(|_| format!("{} took over 20 minutes to download.", harness.name))
        .and_then(|r| r);
    let fetched = match fetched {
        Ok(()) => check_sum(&archive, download.sha256.as_deref()).await,
        failed => failed,
    };
    if let Err(why) = fetched {
        let _ = std::fs::remove_file(&archive);
        return Err(why);
    }
    let unpacked = dir.join("program");
    let _ = std::fs::remove_dir_all(&unpacked);
    std::fs::create_dir_all(&unpacked).map_err(|e| e.to_string())?;
    let done = unpack(&archive, &unpacked).await;
    let _ = std::fs::remove_file(&archive);
    if done.is_err() {
        let _ = std::fs::remove_dir_all(&unpacked);
    }
    done?;
    let program = unpacked.join(&download.command);
    if !program.is_file() {
        return Err(format!(
            "{} downloaded, but its program isn't where the registry said.",
            harness.name
        ));
    }
    write_receipt(
        &harness.id,
        &Receipt {
            package: harness.package.clone().unwrap_or_default(),
            script: program.to_string_lossy().into_owned(),
        },
    )?;
    mark_ready(&harness.id);
    trace(&harness.name, format!("installed: {}", program.display()));
    Ok(format!("{} is installed.", harness.name))
}

/// Whether the file at `path` has this sha256; with none asked for, it passes.
#[allow(clippy::format_collect)]
async fn check_sum(path: &Path, sha256: Option<&str>) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let Some(want) = sha256 else { return Ok(()) };
    let bytes = tokio::fs::read(path).await.map_err(|e| e.to_string())?;
    let got: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if got.eq_ignore_ascii_case(want) {
        Ok(())
    } else {
        Err("The download doesn't match the registry's checksum, so it was deleted.".to_owned())
    }
}

async fn fetch(
    download: &Download,
    to: &Path,
    progress: &(dyn Fn(InstallProgress) + Sync),
) -> Result<(), String> {
    let failed = |e: String| format!("The download failed: {e}");
    let mut response = vivianne_ai::ai::http::client()
        .get(&download.url)
        .send()
        .await
        .map_err(|e| failed(e.to_string()))?;
    if !response.status().is_success() {
        return Err(failed(format!(
            "the server answered {}.",
            response.status()
        )));
    }
    // A redirect elsewhere is not what the person agreed to.
    if !response.url().as_str().starts_with(download.host) {
        return Err(failed("it was sent somewhere else.".to_owned()));
    }
    let mut file = tokio::fs::File::create(to)
        .await
        .map_err(|e| failed(e.to_string()))?;
    let (mut bytes, mut said) = (0_u64, 0_u64);
    while let Some(chunk) = response.chunk().await.map_err(|e| failed(e.to_string()))? {
        bytes += chunk.len() as u64;
        if bytes > SIZE_LIMIT {
            return Err(failed("it is far larger than expected.".to_owned()));
        }
        file.write_all(&chunk)
            .await
            .map_err(|e| failed(e.to_string()))?;
        if bytes - said > 1024 * 1024 {
            said = bytes;
            progress(InstallProgress {
                line: "Downloading…".to_owned(),
                bytes,
            });
        }
    }
    file.flush().await.map_err(|e| failed(e.to_string()))
}

/// The system's own `tar`, which on Windows also reads zip archives and, like the others, refuses paths that
/// leave the folder.
fn tar() -> PathBuf {
    match std::env::var_os("SystemRoot") {
        Some(root) if cfg!(windows) => PathBuf::from(root).join("System32").join("tar.exe"),
        _ => PathBuf::from("tar"),
    }
}

async fn unpack(archive: &Path, into: &Path) -> Result<(), String> {
    unpack_within(archive, into, UNPACK_LIMIT, UNPACKED_LIMIT).await
}

async fn unpack_within(
    archive: &Path,
    into: &Path,
    time: Duration,
    size: u64,
) -> Result<(), String> {
    let mut command = quiet(tar());
    command
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(into)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    let too_large = || "Couldn't unpack the download: it is far larger than expected.".to_owned();
    // Giving up on either side drops the other, which ends `tar`.
    let output = tokio::select! {
        done = tokio::time::timeout(time, command.output()) => done
            .map_err(|_| "Couldn't unpack the download: it took too long.".to_owned())?
            .map_err(|e| format!("Couldn't unpack the download: {e}"))?,
        () = grows_past(into, size) => return Err(too_large()),
    };
    if bytes_in(into).await > size {
        return Err(too_large());
    }
    output.status.success().then_some(()).ok_or_else(|| {
        format!(
            "Couldn't unpack the download: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )
    })
}

async fn bytes_in(dir: &Path) -> u64 {
    let dir = dir.to_path_buf();
    tokio::task::spawn_blocking(move || dir_bytes(&dir, UNPACKED_FILES))
        .await
        .unwrap_or(0)
}

/// Returns once the folder holds more than `size` bytes.
async fn grows_past(dir: &Path, size: u64) {
    while bytes_in(dir).await <= size {
        tokio::time::sleep(UNPACK_CHECK_EVERY).await;
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn entry(archive: &str, cmd: &str) -> Value {
        let mut agent = json!({"id": "cursor", "version": "1.2", "distribution": {"binary": {}}});
        agent["distribution"]["binary"][platform()] =
            json!({"archive": archive, "cmd": cmd, "args": ["acp"]});
        agent
    }

    #[test]
    fn an_installed_cursor_is_run_as_it_is() {
        let found = from_registry(&entry("https://elsewhere/x.zip", "x"), |_| true);
        assert!(found.is_some_and(|h| {
            h.launcher == "cursor-agent" && h.args == ["acp"] && !h.needs_setup()
        }));
    }

    #[test]
    fn otherwise_it_is_downloaded_only_from_cursor_and_only_into_its_folder() {
        let good = "https://downloads.cursor.com/lab/1/windows/x64/p.zip";
        let found = from_registry(&entry(good, ".\\dist-package\\cursor-agent.cmd"), |_| false);
        assert!(found.is_some_and(|h| {
            h.needs_setup()
                && h.package.as_deref() == Some("cursor@1.2")
                && h.download.is_some_and(|d| {
                    d.command == Path::new("dist-package").join("cursor-agent.cmd")
                })
        }));
        for (archive, cmd) in [
            ("https://downloads.cursor.com.evil.example/p.zip", "a"),
            ("http://downloads.cursor.com/p.zip", "a"),
            (good, "../outside"),
            (good, "/etc/run"),
            (good, ""),
        ] {
            assert!(
                from_registry(&entry(archive, cmd), |_| false).is_none(),
                "{archive} {cmd}"
            );
        }
        assert!(from_registry(&json!({"id": "goose"}), |_| true).is_none());
    }

    fn antigravity(archive: &str, sha256: Option<&str>) -> Value {
        let mut agent = json!({"id": "antigravity-acp", "name": "Google Antigravity", "version": "1.5.2", "distribution": {"binary": {}}});
        let mut at = json!({"archive": archive, "cmd": "./agy_acp_server.exe"});
        if let Some(sum) = sha256 {
            at["sha256"] = json!(sum);
        }
        agent["distribution"]["binary"][platform()] = at;
        agent
    }

    #[test]
    fn antigravity_is_downloaded_only_from_google_and_only_with_its_checksum() {
        let good = "https://dl.google.com/agy-extensions/releases/windows/agy-acp-server-1.5.2-windows-x86_64.zip";
        let sum = "5cbadd4f4df698572473d8890fc26ec2dc1724501f06e3a963941daec2bd21d6";
        let found = from_registry(&antigravity(good, Some(sum)), |_| true);
        assert!(found.is_some_and(|h| {
            h.name == "Google Antigravity"
                && h.needs_setup()
                && h.args.is_empty()
                && h.package.as_deref() == Some("antigravity-acp@1.5.2")
                && h.download.is_some_and(|d| {
                    d.command == Path::new("agy_acp_server.exe") && d.sha256.as_deref() == Some(sum)
                })
        }));
        for (archive, sha256) in [
            ("https://dl.google.com/other/agy.zip", Some(sum)),
            ("https://downloads.cursor.com/lab/agy.zip", Some(sum)),
            (good, None),
            (good, Some("not-a-checksum")),
        ] {
            assert!(
                from_registry(&antigravity(archive, sha256), |_| true).is_none(),
                "{archive} {sha256:?}"
            );
        }
    }

    #[tokio::test]
    async fn a_download_is_kept_only_when_it_matches_its_checksum() {
        let file = std::env::temp_dir().join(format!("viv-acp-sum-{}", std::process::id()));
        std::fs::write(&file, b"abc").expect("a file");
        // The sha256 of "abc", from FIPS 180-2's worked example.
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(check_sum(&file, Some(abc)).await.is_ok());
        assert!(check_sum(&file, None).await.is_ok());
        let wrong = check_sum(&file, Some(&"0".repeat(64))).await;
        assert!(wrong.is_err_and(|why| why.contains("checksum")));
        let _ = std::fs::remove_file(&file);
    }

    #[tokio::test]
    async fn unpacking_stops_at_its_time_and_size_limits() {
        let root = std::env::temp_dir().join(format!("viv-acp-unpack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let from = root.join("from");
        std::fs::create_dir_all(&from).expect("a folder");
        std::fs::write(from.join("program"), [7_u8; 4096]).expect("a file");
        let archive = root.join("a.tar");
        let packed = std::process::Command::new(tar())
            .arg("-cf")
            .arg(&archive)
            .arg("-C")
            .arg(&from)
            .arg("program")
            .status()
            .expect("tar runs");
        assert!(packed.success());
        let into = |name: &str| {
            let dir = root.join(name);
            std::fs::create_dir_all(&dir).expect("a folder");
            dir
        };
        let whole = into("whole");
        assert_eq!(unpack(&archive, &whole).await, Ok(()));
        assert!(whole.join("program").is_file());
        let large = unpack_within(&archive, &into("small"), UNPACK_LIMIT, 100).await;
        assert!(large.is_err_and(|e| e.contains("larger")));
        let slow = unpack_within(&archive, &into("late"), Duration::ZERO, UNPACKED_LIMIT).await;
        assert!(slow.is_err_and(|e| e.contains("too long")));
        let _ = std::fs::remove_dir_all(root);
    }
}
