//! Installing a tool the Source control page lists, with the system's package manager: winget on Windows, Homebrew on
//! macOS. Only the fixed packages below, only when the person asks, never through a shell. Linux package managers need
//! root, so nothing is offered there.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[allow(clippy::duration_suboptimal_units)]
const LIMIT: Duration = Duration::from_secs(600);
/// Lines of the manager's output kept to say why it failed.
const SAID: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Manager {
    Winget,
    Homebrew,
}

impl Manager {
    fn program(self) -> &'static str {
        match self {
            Self::Winget => "winget",
            Self::Homebrew => "brew",
        }
    }
}

/// The package that holds the tool the page calls `name`. Each id was looked up in that manager; a tool with none
/// listed there has no entry.
fn package(manager: Manager, name: &str) -> Option<&'static str> {
    Some(match (manager, name) {
        (Manager::Winget, "Git") => "Git.Git",
        (Manager::Winget, "GitHub") => "GitHub.cli",
        (Manager::Winget, "GitLab") => "GLab.GLab",
        (Manager::Winget, "Gitea") => "Gitea.tea",
        (Manager::Winget, "Azure DevOps") => "Microsoft.AzureCLI",
        (Manager::Winget, "Jujutsu") => "jj-vcs.jj",
        (Manager::Homebrew, "Git") => "git",
        (Manager::Homebrew, "GitHub") => "gh",
        (Manager::Homebrew, "GitLab") => "glab",
        (Manager::Homebrew, "Gitea") => "tea",
        (Manager::Homebrew, "Forgejo") => "forgejo-cli",
        (Manager::Homebrew, "Jujutsu") => "jj",
        _ => return None,
    })
}

/// One install that can be offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub manager: Manager,
    pub name: &'static str,
    package: &'static str,
}

impl Plan {
    #[must_use]
    pub fn of(manager: Manager, name: &'static str) -> Option<Self> {
        package(manager, name).map(|package| Self {
            manager,
            name,
            package,
        })
    }

    fn args(self) -> Vec<&'static str> {
        match self.manager {
            Manager::Winget => vec![
                "install",
                "--exact",
                "--id",
                self.package,
                "--source",
                "winget",
                "--silent",
                "--disable-interactivity",
                "--accept-source-agreements",
                "--accept-package-agreements",
            ],
            Manager::Homebrew => vec!["install", self.package],
        }
    }

    /// The command as the person is shown it before it runs.
    #[must_use]
    pub fn command(self) -> String {
        format!("{} {}", self.manager.program(), self.args().join(" "))
    }

    /// What agreeing to run it means.
    #[must_use]
    pub fn terms(self) -> &'static str {
        match self.manager {
            Manager::Winget => {
                "Installing accepts the package's license and winget's source terms. Windows may ask for permission."
            }
            Manager::Homebrew => {
                "Homebrew downloads and installs the formula and what it depends on."
            }
        }
    }
}

/// `%NAME%` replaced by that variable, as Windows does for a `Path` kept in the registry.
#[allow(clippy::format_push_string)]
fn expand(text: &str, var: impl Fn(&str) -> Option<String>) -> String {
    let mut parts = text.split('%');
    let mut out = parts.next().unwrap_or_default().to_owned();
    while let Some(name) = parts.next() {
        match (var(name), parts.next()) {
            (Some(value), Some(rest)) => {
                out.push_str(&value);
                out.push_str(rest);
            }
            (None, Some(rest)) => {
                out.push_str(&format!("%{name}%{rest}"));
            }
            (_, None) => {
                out.push('%');
                out.push_str(name);
            }
        }
    }
    out
}

/// The value in what `reg query ... /v Path` prints.
fn registry_value(printed: &str) -> Option<&str> {
    printed.lines().find_map(|line| {
        let line = line.trim();
        let rest = line
            .get(..4)
            .filter(|name| name.eq_ignore_ascii_case("path"))
            .map(|_| &line[4..])?;
        let rest = rest.trim_start();
        rest.strip_prefix("REG_EXPAND_SZ")
            .or_else(|| rest.strip_prefix("REG_SZ"))
            .map(str::trim)
    })
}

/// The folders of every list, each once, in order.
fn merged(lists: &[String], separator: char) -> String {
    let mut seen = Vec::new();
    for folder in lists.iter().flat_map(|list| list.split(separator)) {
        if !folder.trim().is_empty() && !seen.contains(&folder) {
            seen.push(folder);
        }
    }
    seen.join(&separator.to_string())
}

pub(super) fn command(program: &str) -> tokio::process::Command {
    let mut made = tokio::process::Command::new(program);
    made.stdin(std::process::Stdio::null()).kill_on_drop(true);
    #[cfg(windows)]
    made.creation_flags(0x0800_0000); // No console window.
    made
}

/// Where programs are looked for, read again: a tool installed while Vivianne runs is not on the PATH it started with.
pub(super) async fn search_path() -> String {
    let now = std::env::var("PATH").unwrap_or_default();
    if !cfg!(windows) {
        // An app started from the desktop often lacks Homebrew's folders.
        return merged(&[now, "/opt/homebrew/bin:/usr/local/bin".to_owned()], ':');
    }
    let mut lists = vec![now];
    for key in [
        r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
        r"HKCU\Environment",
    ] {
        if let Ok(output) = command("reg")
            .args(["query", key, "/v", "Path"])
            .output()
            .await
            && let Some(value) = registry_value(&String::from_utf8_lossy(&output.stdout))
        {
            lists.push(expand(value, |name| std::env::var(name).ok()));
        }
    }
    // Where winget links the programs of portable packages.
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        lists.push(format!(r"{local}\Microsoft\WinGet\Links"));
    }
    merged(&lists, ';')
}

/// The package manager this computer can be asked with, if it has one.
pub async fn manager() -> Option<Manager> {
    let wanted = if cfg!(windows) {
        Manager::Winget
    } else if cfg!(target_os = "macos") {
        Manager::Homebrew
    } else {
        return None;
    };
    let found = command(wanted.program())
        .arg("--version")
        .env("PATH", search_path().await)
        .output()
        .await;
    found.is_ok_and(|o| o.status.success()).then_some(wanted)
}

/// The last lines worth reading of what a manager printed; its progress bars are left out.
fn tail(printed: &str) -> String {
    let lines: Vec<&str> = printed
        .split(['\r', '\n'])
        .map(str::trim)
        .filter(|line| line.chars().any(char::is_alphabetic) && !line.contains(['█', '▒']))
        .collect();
    lines[lines.len().saturating_sub(SAID)..].join(" ")
}

async fn ran(program: &str, args: &[&str], path: &str) -> Result<(), String> {
    let output = tokio::time::timeout(
        LIMIT,
        command(program).args(args).env("PATH", path).output(),
    )
    .await
    .map_err(|_| format!("{program} took more than ten minutes and was stopped."))?
    .map_err(|why| format!("{program} could not be started: {why}"))?;
    if output.status.success() {
        return Ok(());
    }
    let mut printed = String::from_utf8_lossy(&output.stdout).into_owned();
    printed.push_str(&String::from_utf8_lossy(&output.stderr));
    let code = output
        .status
        .code()
        .map_or_else(|| "no code".to_owned(), |c| c.to_string());
    Err(format!("{program} stopped with {code}: {}", tail(&printed)))
}

static BUSY: AtomicBool = AtomicBool::new(false);

struct Turn;

impl Drop for Turn {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst);
    }
}

/// Runs the install. One at a time: package managers do not take two.
///
/// # Errors
/// Another install is running, or the manager fails.
pub async fn install(plan: Plan) -> Result<(), String> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("Another install is running.".to_owned());
    }
    let _turn = Turn;
    ran(plan.manager.program(), &plan.args(), &search_path().await).await?;
    if plan.name == "Azure DevOps" {
        // The Azure CLI works with Azure DevOps only through this extension of Microsoft's.
        let az = if cfg!(windows) { "az.cmd" } else { "az" };
        ran(
            az,
            &["extension", "add", "--name", "azure-devops"],
            &search_path().await,
        )
        .await
        .map_err(|why| {
            format!("The Azure CLI is installed, but its azure-devops extension is not. {why}")
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_install_is_one_exact_package_and_unlisted_tools_have_none() {
        let gh = Plan::of(Manager::Winget, "GitHub").expect("a plan");
        assert_eq!(
            gh.command(),
            "winget install --exact --id GitHub.cli --source winget --silent --disable-interactivity --accept-source-agreements --accept-package-agreements"
        );
        assert_eq!(
            Plan::of(Manager::Homebrew, "Forgejo")
                .expect("a plan")
                .command(),
            "brew install forgejo-cli"
        );
        for name in ["Forgejo", "GitCafe", "Cursor Origin", "Bitbucket"] {
            assert_eq!(Plan::of(Manager::Winget, name), None, "{name}");
        }
        assert_eq!(Plan::of(Manager::Homebrew, "Azure DevOps"), None);
    }

    #[test]
    fn the_path_is_read_from_the_registry_expanded_and_kept_once() {
        let printed = "\r\nHKEY_CURRENT_USER\\Environment\r\n    Path    REG_EXPAND_SZ    %HOME%\\bin;C:\\x;\r\n";
        let value = registry_value(printed).expect("a value");
        let expanded = expand(value, |name| (name == "HOME").then(|| "C:\\me".to_owned()));
        assert_eq!(
            merged(&["C:\\x".to_owned(), expanded], ';'),
            "C:\\x;C:\\me\\bin"
        );
        assert_eq!(expand("%NONE%\\a;50%", |_| None), "%NONE%\\a;50%");
    }

    #[test]
    fn progress_bars_are_not_the_reason_for_a_failure() {
        assert_eq!(
            tail("Found it\r  ██▒▒ 1 MB\r\n -\r\nInstaller failed with exit code: 5\r\n"),
            "Found it Installer failed with exit code: 5"
        );
    }
}
