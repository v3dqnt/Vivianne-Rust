//! A second model's review on a pull request's page, and its guide. The model, the trigger and the thread are chosen
//! in Settings; the work is in `vivianne_runtime::review`. The repository is always the folder's own.

use std::path::{Path, PathBuf};

use serde::Serialize;
use vivianne_runtime::review::{self, Outcome, PullRef, Request, Review, findings, guide, store};

use crate::text::plural;

async fn pull_ref(root: &str, number: u64) -> Result<PullRef, String> {
    Ok(PullRef {
        repo: super::github::repository(root).await?,
        number,
    })
}

/// One line saying where the review stands against the pull request's newest commit.
fn standing(result: &Review, head: &str) -> String {
    let mut said = format!("Reviewed by {}", result.reviewer.model);
    if !head.is_empty() && !result.head.is_empty() && result.head != head {
        said.push_str(" for an older commit");
    }
    if !result.left_out.is_empty() {
        said.push_str(&format!(
            ". Partial: {} changed file(s) were not shown to it",
            result.left_out.len()
        ));
    }
    said.push('.');
    said
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub severity: &'static str,
    pub location: String,
    /// The file the location names, when it names one inside the project.
    pub path: Option<String>,
    /// The line of the file's new side, when the location gave one.
    pub line: Option<u32>,
    /// Markdown.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    /// The model that reviewed.
    pub reviewer: String,
    /// The pull request has newer commits than the ones reviewed.
    pub stale: bool,
    pub standing: String,
    pub findings: Vec<Finding>,
    pub failed: Option<String>,
}

pub(super) fn found(result: &Review, head: &str) -> Found {
    let (findings, failed) = match &result.outcome {
        Outcome::Failed(why) => (Vec::new(), Some(why.clone())),
        Outcome::Findings(all) => (
            all.iter()
                .map(|f| {
                    let place = f.place();
                    Finding {
                        severity: f.severity.label(),
                        location: f.location.clone(),
                        line: place.as_ref().and_then(|p| p.line),
                        path: place.map(|p| p.path),
                        text: f.text.clone(),
                    }
                })
                .collect(),
            None,
        ),
    };
    Found {
        reviewer: result.reviewer.model.clone(),
        stale: !head.is_empty() && !result.head.is_empty() && result.head != head,
        standing: standing(result, head),
        findings,
        failed,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pane {
    /// Reviews start by themselves; there is no button then.
    pub automatic: bool,
    pub reviewer_chosen: bool,
    pub running: bool,
    /// Review guides are on for the project.
    pub guides: bool,
    pub found: Option<Found>,
}

/// What the page shows about reviewing pull request `number`, whose newest commit is `head`.
pub async fn pane(root: &str, number: u64, head: &str) -> Result<Pane, String> {
    let pull = pull_ref(root, number).await?;
    let (folder, asked) = (PathBuf::from(root), pull.clone());
    let (settings, result, guides) = tokio::task::spawn_blocking(move || {
        let guides = vivianne_runtime::source_control::settings::effective(&folder).review_guides;
        (store::settings(&folder), store::review(&asked), guides)
    })
    .await
    .map_err(|error| error.to_string())?;
    Ok(Pane {
        automatic: settings.automatic,
        reviewer_chosen: settings.reviewer.is_some(),
        running: review::running(&pull),
        guides,
        found: result.map(|r| found(&r, head)),
    })
}

pub async fn start(root: &str, number: u64) -> Result<(), String> {
    let pull = pull_ref(root, number).await?;
    review::start(Request {
        folder: PathBuf::from(root),
        pull,
        opened_in: None,
        author: None,
    })
    .await
}

pub async fn stop(root: &str, number: u64) -> Result<(), String> {
    review::stop(&pull_ref(root, number).await?);
    Ok(())
}

/// The chosen findings as a message for the thread the review ran in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Handover {
    pub thread: String,
    pub text: String,
    /// What to say once it is delivered.
    pub said: String,
}

fn handover(result: &Review, number: u64, chosen: &[usize]) -> Option<Handover> {
    let Outcome::Findings(all) = &result.outcome else {
        return None;
    };
    let picked: Vec<_> = all
        .iter()
        .enumerate()
        .filter(|(at, _)| chosen.contains(at))
        .map(|(_, f)| f.clone())
        .collect();
    if picked.is_empty() {
        return None;
    }
    let count = u64::try_from(picked.len()).unwrap_or(0);
    Some(Handover {
        thread: result.thread.clone(),
        text: findings::to_author(number, &result.reviewer.model, &picked),
        said: format!(
            "Sent {} to the author's thread.",
            plural(count, "finding", "findings")
        ),
    })
}

/// What to deliver for the findings at these places in the list.
pub async fn send(root: &str, number: u64, chosen: &[usize]) -> Result<Handover, String> {
    let pull = pull_ref(root, number).await?;
    let result = store::review(&pull).ok_or("There is no review of this pull request.")?;
    handover(&result, number, chosen).ok_or_else(|| "Choose a finding first.".to_owned())
}

/// A writer model's explanation of the change, in Markdown.
pub async fn explain(root: &str, number: u64) -> Result<String, String> {
    let pull = pull_ref(root, number).await?;
    let events = crate::services::get()
        .ok_or("The background services did not start.")?
        .events
        .clone();
    guide::explain(events, Path::new(root), &pull).await
}

#[cfg(test)]
mod tests {
    use vivianne_runtime::review::Reviewer;
    use vivianne_runtime::review::findings::{Finding as Raw, Severity};

    use super::*;

    fn result(outcome: Outcome) -> Review {
        Review {
            head: "a".into(),
            reviewer: Reviewer {
                provider: "p".into(),
                model: "m".into(),
            },
            thread: "t".into(),
            at: 0,
            left_out: Vec::new(),
            files: std::collections::BTreeMap::new(),
            outcome,
        }
    }

    #[test]
    fn an_old_or_partial_review_says_so() {
        let mut result = result(Outcome::Findings(Vec::new()));
        assert_eq!(standing(&result, "a"), "Reviewed by m.");
        result.left_out.push("Cargo.lock".into());
        let said = standing(&result, "b");
        assert!(
            said.contains("older commit") && said.contains("Partial"),
            "{said}"
        );
    }

    #[test]
    fn a_finding_carries_its_file_and_line_and_a_new_commit_makes_the_review_older() {
        let one = |location: &str| Raw {
            severity: Severity::High,
            location: location.into(),
            text: "x".into(),
        };
        let result = result(Outcome::Findings(vec![
            one("src/a.rs:12-14"),
            one("../x:1"),
            one("everywhere"),
        ]));
        let shown = found(&result, "b");
        assert!(shown.stale && !found(&result, "a").stale && !found(&result, "").stale);
        let places: Vec<_> = shown
            .findings
            .iter()
            .map(|f| (f.path.clone(), f.line))
            .collect();
        assert_eq!(
            places,
            [
                (Some("src/a.rs".to_owned()), Some(12)),
                (None, None),
                (Some("everywhere".to_owned()), None)
            ]
        );
    }

    #[test]
    fn only_the_chosen_findings_are_handed_to_the_author() {
        let one = |location: &str| Raw {
            severity: Severity::High,
            location: location.into(),
            text: "x".into(),
        };
        let result = result(Outcome::Findings(vec![one("a.rs:1"), one("b.rs:2")]));
        let sent = handover(&result, 3, &[1]).expect("sent");
        assert_eq!(
            (sent.thread.as_str(), sent.said.as_str()),
            ("t", "Sent 1 finding to the author's thread.")
        );
        assert!(
            sent.text.contains("b.rs:2") && !sent.text.contains("a.rs:1"),
            "{}",
            sent.text
        );
        assert_eq!(handover(&result, 3, &[]), None);
    }
}
