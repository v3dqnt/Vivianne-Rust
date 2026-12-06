//! The version control and code host command-line tools: what is here, what each row says, and installing a missing one
//! after the person has seen the command.

use serde::Serialize;
use vivianne_runtime::source_control::detect::{self, Found};
use vivianne_runtime::source_control::install::{self, Manager, Plan};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Install {
    /// Shown before it runs.
    pub command: String,
    pub terms: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tool {
    pub name: String,
    pub version: Option<String>,
    pub said: String,
    pub about: String,
    pub install: Option<Install>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tools {
    pub version_control: Vec<Tool>,
    pub hosts: Vec<Tool>,
}

/// What one row says under its name.
#[must_use]
pub fn standing(found: &Found, token: bool) -> String {
    let probe = found.probe;
    match (probe.name, &found.version) {
        ("GitHub", _) if found.account.is_some() => found.account.clone().unwrap_or_default(),
        ("GitHub", _) if token => "Uses the token saved in Settings.".to_owned(),
        ("GitHub", Some(_)) => "The GitHub CLI is not signed in.".to_owned(),
        ("GitHub", None) => "Not set up.".to_owned(),
        ("Jujutsu", _) => "Coming soon.".to_owned(),
        (_, Some(_)) if probe.used => "Available.".to_owned(),
        (_, Some(_)) => "Found on this computer. Vivianne does not work with it yet.".to_owned(),
        (_, None) => "Not found. Vivianne does not work with it yet.".to_owned(),
    }
}

/// How to set a tool up; for GitHub, also what turning it off does.
#[must_use]
pub fn about(found: &Found) -> String {
    let probe = found.probe;
    if probe.name == "GitHub" {
        format!(
            "{} Off: Pull requests, Issues, Actions and Releases here ask GitHub nothing and no review starts. Commands your agents run are not affected.",
            probe.hint
        )
    } else {
        probe.hint.to_owned()
    }
}

/// What to say once a tool was installed.
#[must_use]
pub fn installed(name: &str) -> String {
    let next = if name == "GitHub" {
        " Then sign in with `gh auth login` in a terminal, or add a token in Settings."
    } else {
        ""
    };
    format!("Installed. Restart Vivianne to use it everywhere.{next}")
}

fn shown(found: &Found, manager: Option<Manager>, token: bool) -> Tool {
    let plan = manager
        .filter(|_| found.version.is_none())
        .and_then(|m| Plan::of(m, found.probe.name));
    Tool {
        name: found.probe.name.to_owned(),
        version: found.version.clone(),
        said: standing(found, token),
        about: about(found),
        install: plan.map(|plan| Install {
            command: plan.command(),
            terms: plan.terms().to_owned(),
        }),
    }
}

/// Looks for every tool on this computer.
pub async fn list() -> Tools {
    let ((vcs, hosts), manager) = tokio::join!(detect::all(), install::manager());
    // Only whether a token is saved; the token itself goes nowhere.
    let token = vivianne_ai::host::stored_api_key("github").is_some();
    let rows = |found: &[Found]| {
        found
            .iter()
            .map(|f| shown(f, manager, token && f.probe.name == "GitHub"))
            .collect()
    };
    Tools {
        version_control: rows(&vcs),
        hosts: rows(&hosts),
    }
}

/// Runs the command that was shown for `name`. What to say once it is done.
///
/// # Errors
/// A tool that cannot be installed from here, or an install that failed.
pub async fn install(name: &str) -> Result<String, String> {
    let probe = detect::VERSION_CONTROL
        .iter()
        .chain(detect::HOSTS.iter())
        .find(|probe| probe.name == name)
        .ok_or_else(|| format!("There is no tool called {name}."))?;
    let plan = install::manager()
        .await
        .and_then(|manager| Plan::of(manager, probe.name))
        .ok_or_else(|| format!("{name} cannot be installed from here."))?;
    install::install(plan).await?;
    Ok(installed(probe.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(at: usize, version: Option<&str>, account: Option<&str>) -> Found {
        Found {
            probe: detect::HOSTS[at],
            version: version.map(str::to_owned),
            account: account.map(str::to_owned),
        }
    }

    #[test]
    fn a_row_says_who_is_signed_in_or_what_is_missing() {
        assert_eq!(
            standing(&found(0, Some("gh 2"), Some("Logged in as a")), false),
            "Logged in as a"
        );
        assert_eq!(
            standing(&found(0, None, None), true),
            "Uses the token saved in Settings."
        );
        assert_eq!(
            standing(&found(0, Some("gh 2"), None), false),
            "The GitHub CLI is not signed in."
        );
        assert_eq!(
            standing(&found(1, None, None), false),
            "Not found. Vivianne does not work with it yet."
        );
    }

    #[test]
    fn only_a_missing_tool_is_offered_with_its_command() {
        let missing = shown(&found(0, None, None), Some(Manager::Winget), false);
        assert!(
            missing
                .install
                .is_some_and(|i| i.command.starts_with("winget install"))
        );
        assert!(
            shown(&found(0, Some("gh 2"), None), Some(Manager::Winget), false)
                .install
                .is_none()
        );
        assert!(shown(&found(0, None, None), None, false).install.is_none());
    }
}
