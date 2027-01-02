//! Putting a project in the marketplace: starting one from a folder on this computer, publishing through the
//! service's check, showing the latest check on the page, and the reviewers' queue. The check itself is the
//! service's (`vivianne_projects::review`); what is scanned here is sent with the request and can only add to it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use vivianne_hub_client::Error;
use vivianne_projects::model::ProjectId;
use vivianne_projects::permission::Permission;
use vivianne_projects::review::{Decision, Finding, PublishRequest, ReviewState};

use super::scan::{self, Scanned};
use super::words::allowed;
use super::{Explore, Front, Open, State};

/// A held project, as the reviewers' queue shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Queued {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub repository: Option<String>,
    pub sha: String,
    pub findings: Vec<Finding>,
}

/// The latest check, for those who may publish.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Checked {
    /// `checked`, `held`, `approved` or `refused`.
    pub state: ReviewState,
    pub said: String,
    pub findings: Vec<Finding>,
    pub note: String,
}

pub(super) fn checked(open: &Open) -> Option<Checked> {
    let review = open.review.as_ref()?;
    let short = |sha: &str| sha.chars().take(7).collect::<String>();
    let at = if review.sha.is_empty() {
        String::new()
    } else {
        format!(" at {}", short(&review.sha))
    };
    let said = match review.state {
        ReviewState::Checked => format!("Checked{at}: nothing needed a reviewer."),
        ReviewState::Approved => format!("Approved by a reviewer{at}. Publish it to list it."),
        ReviewState::Held => format!("Waiting for a reviewer{at}, for what the check found."),
        ReviewState::Refused => format!("Not listed{at}. Fix what was found, then publish again."),
    };
    Some(Checked {
        state: review.state,
        said,
        findings: review.findings.clone(),
        note: review.note.clone(),
    })
}

pub(super) fn queue(state: &State) -> Option<Vec<Queued>> {
    state.queue.as_ref().map(|held| {
        held.iter()
            .map(|h| Queued {
                id: h.project.id.0.clone(),
                name: h.project.name.clone(),
                summary: h.project.summary.clone(),
                repository: h.repository.clone(),
                sha: h.review.sha.clone(),
                findings: h.review.findings.clone(),
            })
            .collect()
    })
}

/// Which folder each project was started from, per service: `folders.json` beside the drafts.
fn folders_file(dir: &Path) -> PathBuf {
    dir.join("folders.json")
}

fn key(address: &str, project: &ProjectId) -> String {
    format!("{address} {}", project.0)
}

fn folders(dir: &Path) -> BTreeMap<String, String> {
    std::fs::read_to_string(folders_file(dir))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn remember_folder(
    dir: &Path,
    address: &str,
    project: &ProjectId,
    folder: &str,
) -> Result<(), String> {
    let mut known: BTreeMap<String, String> =
        vivianne_runtime::damaged::read_to_change(&folders_file(dir))?;
    known.insert(key(address, project), folder.to_owned());
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&known).map_err(|e| e.to_string())?;
    std::fs::write(folders_file(dir), text).map_err(|e| e.to_string())
}

fn folder_of(dir: &Path, address: &str, project: &ProjectId) -> Option<PathBuf> {
    folders(dir)
        .remove(&key(address, project))
        .map(PathBuf::from)
}

async fn scanned(folder: PathBuf) -> Scanned {
    tokio::task::spawn_blocking(move || scan::scan(&folder))
        .await
        .unwrap_or_default()
}

fn list(problems: &[String], findings: &[Finding]) -> String {
    problems
        .iter()
        .cloned()
        .chain(findings.iter().map(|f| format!("{}: {}", f.path, f.what)))
        .take(4)
        .collect::<Vec<_>>()
        .join(" · ")
}

impl Explore {
    /// Opens the new-project form filled in from `path`, with what was found there.
    pub async fn prepare_folder(&self, path: String) {
        let found = scanned(PathBuf::from(path)).await;
        let mut state = self.state();
        state.clear_messages();
        state.open = None;
        state.form = Some(super::actions::Form::from_folder(found));
    }

    /// After a project is made from a folder: links its repository, names it in the folder's `.vivianne` file, and
    /// remembers the folder for publishing.
    pub(super) async fn adopt_folder(
        &self,
        id: &ProjectId,
        revision: u64,
        local: &Scanned,
    ) -> Result<(), Error> {
        let Some((service, _)) = self.service() else {
            return Ok(());
        };
        if let Some(repository) = &local.repository {
            service
                .set_repository(id, revision, Some(repository))
                .await?;
        }
        let folder = PathBuf::from(&local.folder);
        let (dir, address) = self.state().drafts_dir();
        let project = id.0.clone();
        let kept = tokio::task::spawn_blocking(move || {
            scan::write_marker(&folder, &project)?;
            remember_folder(
                &dir,
                &address,
                &ProjectId(project.clone()),
                &folder.display().to_string(),
            )
        })
        .await
        .map_err(|e| Error::Refused(e.to_string()))?;
        kept.map_err(Error::Refused)
    }

    /// Publishes the open project through the check: with the folder it came from scanned again when it is known
    /// here, else the service reads the repository's default branch.
    pub(super) async fn publish_checked(&self) {
        let Some((service, _)) = self.service() else {
            return;
        };
        let (id, folder) = {
            let mut state = self.state();
            state.clear_messages();
            let Some(id) = state.open.as_ref().map(|o| o.listing.id.clone()) else {
                return;
            };
            let (dir, address) = state.drafts_dir();
            (id.clone(), folder_of(&dir, &address, &id))
        };
        let mut asked = PublishRequest::default();
        if let Some(folder) = folder.filter(|f| f.is_dir()) {
            let found = scanned(folder).await;
            if found.blocked() {
                let blocking: Vec<Finding> = found
                    .findings
                    .iter()
                    .filter(|f| f.severity == vivianne_projects::review::Severity::Block)
                    .cloned()
                    .collect();
                self.state().problem = Some(format!(
                    "Not sent. Fix this in the folder first: {}",
                    list(&found.problems, &blocking)
                ));
                return;
            }
            asked.sha = found.sha.unwrap_or_default();
            asked.findings = found.findings;
        }
        let result = service.publish(&id, &asked).await;
        {
            let mut state = self.state();
            match result {
                Ok(published) => {
                    let said = match published.review.state {
                        ReviewState::Checked => {
                            "Published: the check found nothing to look at.".to_owned()
                        }
                        ReviewState::Approved => "Published, as a reviewer approved.".to_owned(),
                        ReviewState::Held => format!(
                            "Sent for review before it's listed: {}",
                            list(&[], &published.review.findings)
                        ),
                        ReviewState::Refused => {
                            state.problem = Some(format!(
                                "Not listed: {}",
                                list(&[], &published.review.findings)
                            ));
                            String::new()
                        }
                    };
                    if !said.is_empty() {
                        state.notice = Some(said);
                    }
                    if let Some(open) = state.open.as_mut().filter(|o| o.listing.id == id) {
                        open.review = Some(published.review);
                    }
                }
                // An older service publishes without a check.
                Err(Error::NotFound) => {
                    state.problem =
                        Some("This service can't publish yet. Update it first.".to_owned());
                }
                Err(error) => state.failed(&error),
            }
        }
        self.changed().await;
    }

    /// Reads the open project's latest check, for those who may publish it.
    pub(super) async fn load_review(&self, id: &ProjectId) {
        let may = {
            let state = self.state();
            state.open.as_ref().is_some_and(|o| {
                allowed(
                    o.record.as_deref(),
                    o.standing.as_ref(),
                    Permission::EditSettings,
                )
            })
        };
        let Some((service, generation)) = self.service().filter(|_| may) else {
            return;
        };
        // An older service has no checks: there is nothing to show.
        if let Ok(review) = service.review(id).await
            && let Some(open) = self.state().open_at(generation, id)
        {
            open.review = review;
        }
    }

    /// Reads the reviewers' queue; for anyone else there is none.
    pub(super) async fn load_queue(&self) {
        let Some((service, generation)) = self.service().filter(|(s, _)| s.signed_in()) else {
            return;
        };
        let held = service.held().await;
        let mut state = self.state();
        if state.generation != generation {
            return;
        }
        state.queue = held.ok();
        if state.queue.is_none() && state.front == Front::Review {
            state.front = Front::Discover;
        }
    }

    /// A reviewer's answer for a held project.
    pub async fn decide(&self, id: String, approve: bool, note: String) {
        let Some((service, _)) = self.service() else {
            return;
        };
        self.state().clear_messages();
        let decided = service
            .decide_review(&ProjectId(id), &Decision { approve, note })
            .await;
        match decided {
            Ok(review) => {
                self.state().notice = Some(if review.state == ReviewState::Approved {
                    "Approved. The owner can publish it now.".to_owned()
                } else {
                    "Refused. The owner is told what was found.".to_owned()
                });
            }
            Err(error) => self.state().failed(&error),
        }
        self.load_queue().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_remembered_per_service_and_project() {
        let dir = std::env::temp_dir().join(format!("viv-folders-{}", uuid::Uuid::new_v4()));
        let p = ProjectId("p1".into());
        remember_folder(&dir, "https://a", &p, "C:/work/charts").unwrap();
        assert_eq!(
            folder_of(&dir, "https://a", &p),
            Some(PathBuf::from("C:/work/charts"))
        );
        assert_eq!(folder_of(&dir, "https://b", &p), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn damaged_folders_list_is_kept_aside() {
        let dir = std::env::temp_dir().join(format!(
            "viv-damaged_fold-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&dir).expect("a folder");
        let file = folders_file(&dir);
        std::fs::write(&file, "not json").expect("written");
        remember_folder(&dir, "a", &ProjectId("p".into()), "f").expect("saved");
        let mut aside = file.into_os_string();
        aside.push(".damaged");
        assert_eq!(std::fs::read(aside).expect("kept"), b"not json");
        let _ = std::fs::remove_dir_all(dir);
    }
}
