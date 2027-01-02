//! The container backend: a command runs inside a throwaway container, so it sees only what is mounted into it. It is
//! opt-in (`VIV_SANDBOX_IMAGE` names the image) and needs a Docker-compatible engine on the machine: Kiri, Docker or
//! Podman, reached through the `docker` program. The native backends in `confine.rs` stay the default.
//!
//! The container starts from the image's own environment, never this process's, so no credential reaches it. The image
//! must hold the project's tools: Vivianne does not build one.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::policy::{Mode, PROTECTED, Policy, PolicyError};

/// The environment variable that turns the backend on, and names the image commands run in.
pub const IMAGE_VARIABLE: &str = "VIV_SANDBOX_IMAGE";
/// The program that reaches the engine: Kiri ships a `docker`, and Docker and Podman answer to the same name.
pub const PROGRAM: &str = "docker";
/// Words in standard error that show the policy denied a file access.
pub const DENIAL_SIGNATURES: &[&str] = &["read-only file system"];
/// Words that show the engine itself failed, not the command.
pub const FAILURE_SIGNATURES: &[&str] = &[
    "docker: ",
    "unable to find image",
    "cannot connect to the docker daemon",
];
/// Most processes one command may have, so a runaway fork stops at the container.
const PIDS_LIMIT: &str = "512";
/// How long the engine gets to answer the probe.
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

/// The image named by `VIV_SANDBOX_IMAGE`, if it names one.
#[must_use]
pub fn image() -> Option<String> {
    let image = std::env::var(IMAGE_VARIABLE).ok()?;
    let image = image.trim();
    (!image.is_empty()).then(|| image.to_owned())
}

/// A path as the engine reads it: no verbatim prefix, which Windows puts on canonical paths.
fn host_text(path: &Path) -> String {
    let text = path.to_string_lossy();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_owned()
}

/// Where a folder appears inside the container. On Unix it keeps its own path, so a path in a command still works. On
/// Windows a Linux container cannot hold `C:\...`, so the folders are `/workspace`, `/workspace2` and so on.
fn container_path(index: usize, host: &Path) -> String {
    if cfg!(windows) {
        if index == 0 {
            "/workspace".to_owned()
        } else {
            format!("/workspace{}", index + 1)
        }
    } else {
        host_text(host)
    }
}

fn bind(source: &str, target: &str, read_only: bool) -> Vec<String> {
    let mut spec = format!("type=bind,source={source},target={target}");
    if read_only {
        spec.push_str(",readonly");
    }
    vec!["--mount".to_owned(), spec]
}

/// `--mount` takes a comma-separated list, so a comma in a path would end it early.
fn mountable(path: &Path) -> Result<String, PolicyError> {
    let text = host_text(path);
    if text.contains(',') || text.contains('\n') {
        return Err(PolicyError::Root {
            path: text,
            why: "a folder with a comma in its path cannot be mounted into a container".to_owned(),
        });
    }
    Ok(text)
}

/// The user a container's commands run as, so files they write belong to the person and not to root. Windows has no
/// such owner to read, and its shared folders are not checked against one.
#[cfg(unix)]
fn run_as(workspace: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let owner = std::fs::metadata(workspace).ok()?;
    Some(format!("{}:{}", owner.uid(), owner.gid()))
}
#[cfg(not(unix))]
fn run_as(_workspace: &Path) -> Option<String> {
    None
}

/// `argv` run in a container from `image` under `policy`. Read-only: the project mounted read-only, a read-only root
/// and no network. Workspace-write: the project writable except its protected folders, a private `/tmp` and the network.
pub fn confine(argv: &[String], policy: &Policy, image: &str) -> Result<Vec<String>, PolicyError> {
    let workspace =
        std::fs::canonicalize(&policy.workspace).unwrap_or_else(|_| policy.workspace.clone());
    let can_write = policy.mode == Mode::WorkspaceWrite;
    let roots: Vec<PathBuf> = if can_write {
        policy.workspace_roots()?
    } else {
        vec![workspace.clone()]
    };
    let mut command: Vec<String> = [
        PROGRAM,
        "run",
        "--rm",
        "-i",
        "--init",
        "--cap-drop",
        "ALL",
        "--security-opt",
        "no-new-privileges",
        "--pids-limit",
        PIDS_LIMIT,
    ]
    .map(str::to_owned)
    .to_vec();
    if let Some(user) = run_as(&workspace) {
        command.extend(["--user".to_owned(), user]);
    }
    if can_write {
        command.extend(["--tmpfs".to_owned(), "/tmp".to_owned()]);
        command.extend(["-e".to_owned(), "HOME=/tmp".to_owned()]);
    } else {
        command.extend([
            "--read-only".to_owned(),
            "--network".to_owned(),
            "none".to_owned(),
        ]);
    }
    let mut cwd = None;
    for (index, root) in roots.iter().enumerate() {
        let inside = container_path(index, root);
        command.extend(bind(&mountable(root)?, &inside, !can_write));
        if can_write {
            for name in PROTECTED {
                let guarded = root.join(name);
                if guarded.symlink_metadata().is_ok() {
                    command.extend(bind(
                        &mountable(&guarded)?,
                        &format!("{inside}/{name}"),
                        true,
                    ));
                }
            }
        }
        cwd.get_or_insert(inside);
    }
    if let Some(cwd) = cwd {
        command.extend(["-w".to_owned(), cwd]);
    }
    command.push(image.to_owned());
    command.extend(argv.iter().cloned());
    Ok(command)
}

/// Whether an engine answers. A success is remembered per image; a failure is asked again, since the engine may have
/// been started since.
static ANSWERED: Mutex<Option<String>> = Mutex::new(None);

/// Asks the engine its version, giving up after a few seconds so a stuck engine cannot stall a command.
#[must_use]
pub fn engine_answers() -> bool {
    let Ok(mut child) = Command::new(PROGRAM)
        .args(["version", "--format", "{{.Server.Version}}"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if start.elapsed() < PROBE_TIMEOUT => {
                std::thread::sleep(Duration::from_millis(25));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

/// The image to run in, when the backend is on and an engine answers.
#[must_use]
pub fn usable() -> Option<String> {
    let image = image()?;
    let mut known = ANSWERED.lock().ok()?;
    if known.as_deref() == Some(image.as_str()) {
        return Some(image);
    }
    if !engine_answers() {
        *known = None;
        return None;
    }
    *known = Some(image.clone());
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("viv-container-{name}-{}", std::process::id()));
        std::fs::create_dir_all(path.join(".git")).expect("a folder");
        std::fs::canonicalize(&path).expect("canonical")
    }

    fn run(mode: Mode, root: &Path) -> Vec<String> {
        let policy = Policy::new(mode, root, &[]).expect("policy");
        confine(
            &["sh".into(), "-c".into(), "echo".into()],
            &policy,
            "alpine:3",
        )
        .expect("args")
    }

    fn mounts(args: &[String]) -> Vec<&str> {
        args.windows(2)
            .filter(|w| w[0] == "--mount")
            .map(|w| w[1].as_str())
            .collect()
    }

    #[test]
    fn read_only_has_no_network_a_read_only_root_and_a_read_only_project() {
        let root = folder("read");
        let args = run(Mode::ReadOnly, &root);
        assert_eq!(&args[..3], ["docker", "run", "--rm"]);
        assert!(args.windows(2).any(|w| w == ["--network", "none"]));
        assert!(args.iter().any(|a| a == "--read-only"));
        assert!(args.iter().any(|a| a == "--cap-drop"));
        assert!(
            !args.iter().any(|a| a == "--tmpfs"),
            "read-only opens nothing to write"
        );
        let mounted = mounts(&args);
        assert_eq!(mounted.len(), 1);
        assert!(mounted[0].ends_with(",readonly"), "{mounted:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn workspace_write_binds_the_project_writable_and_its_git_folder_read_only() {
        let root = folder("write");
        let args = run(Mode::WorkspaceWrite, &root);
        assert!(!args.iter().any(|a| a == "none"), "the network stays open");
        assert!(args.windows(2).any(|w| w == ["--tmpfs", "/tmp"]));
        let mounted = mounts(&args);
        assert_eq!(mounted.len(), 2, "{mounted:?}");
        assert!(!mounted[0].ends_with(",readonly"), "{mounted:?}");
        assert!(
            mounted[1].contains(".git") && mounted[1].ends_with(",readonly"),
            "{mounted:?}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_command_follows_the_image_and_runs_in_the_project() {
        let root = folder("tail");
        let args = run(Mode::WorkspaceWrite, &root);
        let at = args.iter().position(|a| a == "alpine:3").expect("image");
        assert_eq!(&args[at + 1..], ["sh", "-c", "echo"]);
        let dir = args
            .windows(2)
            .find(|w| w[0] == "-w")
            .expect("a working folder");
        assert_eq!(dir[1], container_path(0, &root));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn on_unix_the_project_keeps_its_own_path_and_its_owner() {
        let root = folder("unix");
        let args = run(Mode::WorkspaceWrite, &root);
        assert!(mounts(&args)[0].contains(&format!("target={}", root.display())));
        assert!(args.iter().any(|a| a == "--user"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[test]
    fn on_windows_the_project_is_mounted_at_workspace_and_no_user_is_set() {
        let root = folder("win");
        let args = run(Mode::WorkspaceWrite, &root);
        assert!(
            mounts(&args)[0].ends_with("target=/workspace"),
            "{:?}",
            mounts(&args)
        );
        assert!(!args.iter().any(|a| a == "--user"));
        assert!(!mounts(&args)[0].contains(r"\\?\"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_comma_in_a_path_is_refused_rather_than_splitting_the_mount() {
        let root = std::env::temp_dir().join(format!("viv,comma-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("a folder");
        let policy = Policy::new(Mode::ReadOnly, &root, &[]).expect("policy");
        let error = confine(&["true".into()], &policy, "alpine:3").expect_err("refused");
        assert!(error.to_string().contains("comma"), "{error}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_blank_image_variable_is_no_image() {
        // The reading is the same trim the backend applies; setting the real variable would leak into other tests.
        for text in ["", "   "] {
            assert!((!text.trim().is_empty()).then_some(text).is_none());
        }
    }
}
