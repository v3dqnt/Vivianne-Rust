//! Which version control and code host command-line tools this computer has, and who they are signed in as. Only what
//! the app really uses is offered as working: today that is Git, Jujutsu beside Git, and GitHub.

use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Probe {
    pub name: &'static str,
    command: &'static str,
    /// The arguments that show who is signed in, where the tool has such a command.
    auth: Option<&'static [&'static str]>,
    /// Vivianne works with it.
    pub used: bool,
    /// What to do when it is missing.
    pub hint: &'static str,
}

pub const VERSION_CONTROL: [Probe; 2] = [
    Probe {
        name: "Git",
        command: "git",
        auth: None,
        used: true,
        hint: "Install Git from https://git-scm.com.",
    },
    Probe {
        name: "Jujutsu",
        command: "jj",
        auth: None,
        used: true,
        hint: "Install Jujutsu from https://www.jj-vcs.dev. Vivianne uses it in repositories that have it beside Git (`jj git init --colocate`).",
    },
];

pub const HOSTS: [Probe; 7] = [
    Probe {
        name: "GitHub",
        command: "gh",
        auth: Some(&["auth", "status"]),
        used: true,
        hint: "Install the GitHub CLI from https://cli.github.com and run `gh auth login`, or add a token in Settings.",
    },
    Probe {
        name: "GitLab",
        command: "glab",
        auth: Some(&["auth", "status"]),
        used: false,
        hint: "Install `glab` from https://gitlab.com/gitlab-org/cli.",
    },
    Probe {
        name: "Forgejo",
        command: "fj",
        auth: None,
        used: false,
        hint: "Install `fj` from https://codeberg.org/forgejo-contrib/forgejo-cli.",
    },
    Probe {
        name: "Gitea",
        command: "tea",
        auth: None,
        used: false,
        hint: "Install `tea` from https://gitea.com/gitea/tea.",
    },
    Probe {
        name: "Azure DevOps",
        command: "az",
        auth: None,
        used: false,
        hint: "Install the Azure CLI and its `azure-devops` extension.",
    },
    Probe {
        name: "GitCafe",
        command: "cafe",
        auth: None,
        used: false,
        hint: "Install the GitCafe command-line tool.",
    },
    Probe {
        name: "Cursor Origin",
        command: "origin",
        auth: None,
        used: false,
        hint: "Install the Origin command-line tool.",
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub probe: Probe,
    /// The first line of its version, when it is installed.
    pub version: Option<String>,
    /// The line that says who is signed in.
    pub account: Option<String>,
}

fn program(command: &str) -> String {
    // The Azure CLI is a batch file on Windows, which is not found by its bare name.
    if cfg!(windows) && command == "az" {
        "az.cmd".to_owned()
    } else {
        command.to_owned()
    }
}

async fn run(command: &str, args: &[&str], path: &str) -> Option<String> {
    let mut made = super::install::command(&program(command));
    made.args(args).env("PATH", path);
    let output = tokio::time::timeout(LIMIT, made.output())
        .await
        .ok()?
        .ok()?;
    output.status.success().then(|| {
        let mut said = String::from_utf8_lossy(&output.stdout).into_owned();
        said.push_str(&String::from_utf8_lossy(&output.stderr));
        said
    })
}

/// The line of a status report that names the account. Lines that show a token are never taken.
fn account(report: &str) -> Option<String> {
    report
        .lines()
        .map(str::trim)
        .find(|line| line.contains("Logged in to") && !line.to_ascii_lowercase().contains("token:"))
        .map(|line| line.trim_start_matches(['✓', ' ']).to_owned())
}

pub async fn probe(probe: Probe, path: &str) -> Found {
    let version = run(probe.command, &["--version"], path)
        .await
        .and_then(|said| said.lines().next().map(|l| l.trim().to_owned()));
    let account = match (probe.auth, &version) {
        (Some(args), Some(_)) => run(probe.command, args, path)
            .await
            .as_deref()
            .and_then(account),
        _ => None,
    };
    Found {
        probe,
        version,
        account,
    }
}

/// Every probe, asked at once.
pub async fn all() -> (Vec<Found>, Vec<Found>) {
    let path = super::install::search_path().await;
    let vcs = futures::future::join_all(VERSION_CONTROL.into_iter().map(|p| probe(p, &path)));
    let hosts = futures::future::join_all(HOSTS.into_iter().map(|p| probe(p, &path)));
    futures::future::join(vcs, hosts).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_account_line_is_read_and_a_token_line_never() {
        let report =
            "github.com\n  ✓ Logged in to github.com account me (keyring)\n  - Token: gho_****\n";
        assert_eq!(
            account(report).as_deref(),
            Some("Logged in to github.com account me (keyring)")
        );
        assert_eq!(account("Logged in to x with token: abc"), None);
        assert_eq!(account("not signed in"), None);
    }

    #[test]
    fn only_git_jujutsu_and_github_are_offered_as_working() {
        let used: Vec<&str> = VERSION_CONTROL
            .iter()
            .chain(&HOSTS)
            .filter(|p| p.used)
            .map(|p| p.name)
            .collect();
        assert_eq!(used, ["Git", "Jujutsu", "GitHub"]);
    }
}
