//! Checking a machine before it is saved, or when it stops working: a real login that runs `viv --version`, read into
//! one step the person can act on. A new host key is trusted only when the person has seen its fingerprint and said
//! so, and then only for a host never seen before (`StrictHostKeyChecking=accept-new`): a key that changed is never
//! accepted from here.

use serde::Serialize;

/// Where connecting to a machine stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "step", rename_all = "camelCase")]
pub enum Step {
    /// It works, and `viv` is there.
    Ready { version: String },
    /// It works, but `viv` is not installed there.
    NoViv,
    /// This computer has never seen the machine's key. The fingerprints are what to compare with the machine's own.
    NewHostKey { fingerprints: Vec<String> },
    /// The machine's key is not the one this computer knows: maybe a reinstall, maybe someone in between.
    ChangedHostKey,
    /// The key or password was not accepted.
    SignIn,
    /// It could not be reached; what ssh said.
    Unreachable { said: String },
}

#[allow(clippy::double_ended_iterator_last)]
/// What ssh's exit, output and errors say about a login that ran `viv --version`.
#[must_use]
pub fn interpret(code: Option<i32>, stdout: &str, stderr: &str) -> Step {
    let said = stderr.to_ascii_lowercase();
    if code == Some(0) {
        let version = stdout
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or_default()
            .trim();
        return Step::Ready {
            version: version.to_owned(),
        };
    }
    if said.contains("remote host identification has changed") {
        return Step::ChangedHostKey;
    }
    if said.contains("host key verification failed") || said.contains("no matching host key") {
        return Step::NewHostKey {
            fingerprints: Vec::new(),
        };
    }
    if said.contains("permission denied") {
        return Step::SignIn;
    }
    // 127: a POSIX shell found no `viv`; PowerShell and cmd say so in words.
    if code == Some(127)
        || [
            "command not found",
            "not recognized as",
            "is not recognized",
            "no such file",
        ]
        .iter()
        .any(|w| said.contains(w))
    {
        return Step::NoViv;
    }
    let said = stderr
        .lines()
        .filter(|l| !l.trim().is_empty())
        .last()
        .unwrap_or("ssh failed")
        .trim();
    Step::Unreachable {
        said: said.to_owned(),
    }
}

/// Logs in to `target` and runs `viv --version` there. `trust_new_key` accepts a host key never seen before, and is
/// to be set only after the person has looked at its fingerprints.
pub async fn check(target: &str, trust_new_key: bool) -> Step {
    check_with(&crate::ssh::program(), target, trust_new_key).await
}

/// [`check`] with this `ssh` program.
pub async fn check_with(ssh: &str, target: &str, trust_new_key: bool) -> Step {
    if target == crate::ssh::LOOPBACK_TARGET {
        return match crate::bridge::local_viv() {
            Ok(viv) => run(&viv.to_string_lossy(), &["--version"]).await,
            Err(_) => Step::NoViv,
        };
    }
    if let Err(problem) = crate::catalog::validate_target(target) {
        return Step::Unreachable { said: problem };
    }
    let mut args = crate::ssh::args(
        &crate::ssh::options(true, true),
        target,
        Some("viv --version"),
    );
    if trust_new_key {
        // ssh keeps the first value it is given for an option, so this one wins over the strict default.
        args.insert(1, "StrictHostKeyChecking=accept-new".to_owned());
        args.insert(1, "-o".to_owned());
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(ssh, &args).await {
        Step::NewHostKey { .. } => Step::NewHostKey {
            fingerprints: fingerprints(ssh, target).await,
        },
        step => step,
    }
}

async fn run(program: &str, args: &[&str]) -> Step {
    let out = vivianne_tools::proc::quiet(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output();
    match tokio::time::timeout(std::time::Duration::from_secs(25), out).await {
        Ok(Ok(out)) => interpret(
            out.status.code(),
            &String::from_utf8_lossy(&out.stdout),
            &String::from_utf8_lossy(&out.stderr),
        ),
        Ok(Err(e)) => Step::Unreachable {
            said: format!("{program} could not start: {e}"),
        },
        Err(_) => Step::Unreachable {
            said: "It took too long to answer.".to_owned(),
        },
    }
}

/// The fingerprints of the keys `target` offers, as `ssh-keygen -l` prints them. The host and port come from
/// `ssh -G`, so an alias from the person's config is followed.
async fn fingerprints(ssh: &str, target: &str) -> Vec<String> {
    let resolved = vivianne_tools::proc::quiet(ssh)
        .args(["-G", target])
        .output()
        .await;
    let text = resolved
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let value = |key: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(key).map(|v| v.trim().to_owned()))
    };
    let host = value("hostname ")
        .unwrap_or_else(|| target.rsplit('@').next().unwrap_or(target).to_owned());
    let port = value("port ").unwrap_or_else(|| "22".to_owned());
    if host.starts_with('-') || port.starts_with('-') {
        return Vec::new();
    }
    let Ok(Ok(scanned)) = tokio::time::timeout(
        std::time::Duration::from_secs(10),
        vivianne_tools::proc::quiet("ssh-keyscan")
            .args(["-T", "5", "-p", &port, &host])
            .output(),
    )
    .await
    else {
        return Vec::new();
    };
    let dir = std::env::temp_dir().join(format!("viv-keyscan-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("keys");
    if std::fs::write(&file, &scanned.stdout).is_err() {
        return Vec::new();
    }
    let listed = vivianne_tools::proc::quiet("ssh-keygen")
        .arg("-lf")
        .arg(&file)
        .output()
        .await;
    let _ = std::fs::remove_dir_all(&dir);
    listed
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_ssh_answers_becomes_one_step() {
        assert_eq!(
            interpret(Some(0), "\nviv 0.4.1\n", ""),
            Step::Ready {
                version: "viv 0.4.1".into()
            }
        );
        assert_eq!(
            interpret(Some(127), "", "bash: viv: command not found"),
            Step::NoViv
        );
        assert_eq!(
            interpret(
                Some(1),
                "",
                "viv : The term 'viv' is not recognized as the name of a cmdlet"
            ),
            Step::NoViv
        );
        assert_eq!(
            interpret(
                Some(255),
                "",
                "No ED25519 host key is known for box and you have requested strict checking.\r\nHost key verification failed."
            ),
            Step::NewHostKey {
                fingerprints: Vec::new()
            }
        );
        assert_eq!(
            interpret(
                Some(255),
                "",
                "@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@\nHost key verification failed."
            ),
            Step::ChangedHostKey
        );
        assert_eq!(
            interpret(
                Some(255),
                "",
                "me@box: Permission denied (publickey,password)."
            ),
            Step::SignIn
        );
        assert_eq!(
            interpret(
                Some(255),
                "",
                "ssh: connect to host box port 22: Connection timed out\n"
            ),
            Step::Unreachable {
                said: "ssh: connect to host box port 22: Connection timed out".into()
            }
        );
    }

    /// A stand-in for `ssh` that refuses an unknown host key until it is told to accept new ones, then answers.
    fn stand_in() -> String {
        let dir = std::env::temp_dir().join(format!("viv-fake-ssh-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        #[cfg(windows)]
        {
            let path = dir.join("ssh.cmd");
            std::fs::write(
                &path,
                "@echo off\r\nif \"%1\"==\"-G\" (echo hostname 127.0.0.1& echo port 1& exit /b 0)\r\necho %* | findstr /c:\"accept-new\" >nul && (echo viv 9.9.9& exit /b 0)\r\necho Host key verification failed. 1>&2\r\nexit /b 255\r\n",
            )
            .expect("a script");
            path.to_string_lossy().into_owned()
        }
        #[cfg(not(windows))]
        {
            let path = dir.join("ssh");
            std::fs::write(
                &path,
                "#!/bin/sh\n[ \"$1\" = -G ] && { echo hostname 127.0.0.1; echo port 1; exit 0; }\ncase \"$*\" in *accept-new*) echo viv 9.9.9; exit 0;; esac\necho 'Host key verification failed.' >&2\nexit 255\n",
            )
            .expect("a script");
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
                .expect("runnable");
            path.to_string_lossy().into_owned()
        }
    }

    #[tokio::test]
    async fn an_unknown_host_key_is_asked_about_and_works_once_trusted() {
        let ssh = stand_in();
        assert!(matches!(
            check_with(&ssh, "me@box", false).await,
            Step::NewHostKey { .. }
        ));
        assert_eq!(
            check_with(&ssh, "me@box", true).await,
            Step::Ready {
                version: "viv 9.9.9".into()
            }
        );
        assert!(matches!(
            check_with(&ssh, "-oProxyCommand=x", true).await,
            Step::Unreachable { .. }
        ));
    }
}
