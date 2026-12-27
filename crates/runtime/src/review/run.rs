//! Runs a review: a read-only subagent on the reviewer model, registered under the thread that opened the pull
//! request, so what it costs is that thread's and its agent can look the subagent up. The diff comes from GitHub; the
//! reviewer has no shell, no edits, no network and no connected servers, because what it reads may try to use them.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use vivianne_core::{Mode, ToolCall};
use vivianne_providers::env;
use vivianne_tools::Toolbox;
use vivianne_tools::confinement::{Confinement, SandboxMode};
use vivianne_tools::git::{git, github};

use super::author::{PullRef, created_by, same_model};
use super::findings;
use super::prompt::{self, Pull};
use super::store::{self, Outcome, Review, Reviewer};
use crate::Agent;
use crate::orchestration::{AgentSpec, Caller, Handle, Spawner, Start, Status};
use crate::sections::order;
use crate::source_control::settings::ReviewThread;

/// The longest a review may take.
#[allow(clippy::duration_suboptimal_units)]
const LIMIT: Duration = Duration::from_secs(900);
const MOST_STEPS: usize = 30;

const READ_ONLY: &str = "# Read-only
You can only read and search the project's files. You cannot change anything or run anything.";

/// The reviews under way by repository and number; `None` while one is being set up.
type Running = HashMap<(String, u64), Option<Arc<Handle>>>;

static RUNNING: LazyLock<Mutex<Running>> = LazyLock::new(Mutex::default);

/// A review to make. Which thread it runs in follows the project's settings.
#[derive(Debug, Clone)]
pub struct Request {
    pub folder: PathBuf,
    pub pull: PullRef,
    /// The thread known to have opened the pull request, when the caller saw it do so.
    pub opened_in: Option<String>,
    /// That thread's provider and model when the caller knows them; else they are read from the saved thread.
    pub author: Option<(String, String)>,
}

/// The saved threads searched for the one that opened a pull request, newest first.
const SEARCHED: usize = 60;

/// The thread that opened `pull`: the saved link, else the thread of `folder` whose own call opened it (a mention is
/// not evidence). What is found is saved.
#[must_use]
pub fn creator(folder: &std::path::Path, pull: &PullRef) -> Option<String> {
    if let Some(linked) = store::link(pull) {
        return Some(linked);
    }
    let found = crate::store::list(&folder.display().to_string())
        .into_iter()
        .take(SEARCHED)
        .find(|t| {
            crate::store::load(&t.id)
                .is_some_and(|saved| super::author::opened(&saved.history, pull))
        })?;
    let _ = store::set_link(pull, &found.id);
    Some(found.id)
}

/// The existing thread a review runs in, or `None` when a new one is to be made.
fn place(mode: ReviewThread, opened_in: Option<String>) -> Result<Option<String>, String> {
    match mode {
        ReviewThread::New => Ok(None),
        ReviewThread::Author => opened_in.map(Some).ok_or_else(|| {
            "No thread of this project is known to have opened this pull request. In Settings > Source control, choose a new thread for reviews.".to_owned()
        }),
    }
}

/// Saves an empty thread in `folder` for a review of pull request `number`, answering with the app's default model.
fn new_thread(
    folder: &std::path::Path,
    title: String,
    reviewer: &Reviewer,
) -> Result<String, String> {
    let (provider, model) = env::selection().map_or_else(
        |_| (reviewer.provider.clone(), reviewer.model.clone()),
        |s| (s.provider, s.model),
    );
    let saved = crate::store::SavedThread {
        origin: crate::threads::origin::Origin::default(),
        id: crate::orchestration::new_thread_id(),
        workspace: folder.display().to_string(),
        title,
        title_source: "user".to_owned(),
        provider,
        model,
        mode: Mode::Ask,
        updated_at: crate::store::now(),
        history: Vec::new(),
        parent: None,
    };
    crate::store::save(&saved)?;
    Ok(saved.id)
}

fn key(pull: &PullRef) -> (String, u64) {
    (pull.repo.to_ascii_lowercase(), pull.number)
}

fn all() -> std::sync::MutexGuard<'static, Running> {
    RUNNING.lock().unwrap_or_else(PoisonError::into_inner)
}

#[must_use]
pub fn running(pull: &PullRef) -> bool {
    all().contains_key(&key(pull))
}

/// Stops the review of `pull`, if one is under way.
pub fn stop(pull: &PullRef) -> bool {
    all()
        .get(&key(pull))
        .and_then(Option::as_ref)
        .is_some_and(|handle| handle.kill(Some("stopped on the Reviews page".to_owned())))
}

/// Takes the one place there is for a review of `pull`; the place is given back when this is dropped without `keep`.
struct Claim(Option<(String, u64)>);

impl Claim {
    fn take(pull: &PullRef) -> Result<Self, String> {
        let mut all = all();
        let key = key(pull);
        if all.contains_key(&key) {
            return Err("This pull request is being reviewed already.".to_owned());
        }
        all.insert(key.clone(), None);
        Ok(Self(Some(key)))
    }

    fn keep(mut self, handle: Arc<Handle>) -> (String, u64) {
        let key = self.0.take().unwrap_or_default();
        all().insert(key.clone(), Some(handle));
        key
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        if let Some(key) = &self.0 {
            all().remove(key);
        }
    }
}

/// The reviewer's agent: its own tools and a sandbox of its own, never the author thread's.
struct Reviewing;

impl Spawner for Reviewing {
    fn build(&self, spec: &AgentSpec) -> Result<Agent, String> {
        let (provider, model) = spec.model.clone().ok_or("there is no reviewer model")?;
        let provider = env::provider_for(if provider == "local" {
            "openai"
        } else {
            &provider
        })?;
        let system = format!(
            "{}\nThe project is in {}.",
            spec.system,
            spec.folder.display()
        );
        let agent = Agent::new(
            provider,
            &model,
            Some(system),
            Toolbox::reviewing(&spec.folder),
        )
        .with_max_steps(MOST_STEPS)
        .with_instructions(vec![spec.folder.display().to_string()]);
        agent.set_mode(Mode::Plan);
        // The person's Plan mode text would ask for a plan.
        agent.set_section("mode", order::MODE, READ_ONLY);
        Ok(agent)
    }
}

/// The author's model, when a thread is known to have opened the pull request.
fn author_model(author: Option<&(String, String)>, opened_in: Option<&str>) -> Option<String> {
    author
        .map(|(_, model)| model.clone())
        .or_else(|| crate::store::load(opened_in?).map(|saved| saved.model))
}

fn text(value: &serde_json::Value, pointer: &str) -> String {
    value
        .pointer(pointer)
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The pull request and its diff as a model gets them.
///
/// # Errors
/// GitHub is off for the project or cannot be reached, or there is no text change.
pub(super) async fn change(
    folder: &std::path::Path,
    wanted: &PullRef,
) -> Result<(Pull, prompt::Cut), String> {
    crate::source_control::settings::github_allowed(folder)?;
    let cwd = folder.display().to_string();
    let token = vivianne_ai::host::stored_api_key("github");
    let path = format!("/repos/{}/pulls/{}", wanted.repo, wanted.number);
    let found = github::request(token.clone(), &cwd, &path, "GET", None, false).await?;
    let diff = github::pull_diff(token, &cwd, &path).await?;
    let cut = prompt::cut(&diff);
    if cut.diff.is_empty() {
        return Err("There is no text change to read.".to_owned());
    }
    let pull = Pull {
        number: wanted.number,
        title: text(&found, "/title"),
        body: text(&found, "/body"),
        head: text(&found, "/head/sha"),
        local_head: git(&cwd, &["rev-parse", "HEAD"])
            .await
            .ok()
            .map(|s| s.trim().to_owned()),
        local: false,
    };
    Ok((pull, cut))
}

/// Starts the review and returns once the reviewer is at work; what it finds is saved when it is done.
///
/// # Errors
/// No reviewer is chosen, it is the author's own model, one is under way, or GitHub or the model cannot be reached.
pub async fn start(request: Request) -> Result<(), String> {
    start_with(request, None).await
}

/// [`start`], or with `local` (the files to look at, none for all) a review of the folder's uncommitted changes, which
/// asks nothing of GitHub and is kept apart from the reviews of pull requests.
///
/// # Errors
/// As [`start`], or there is nothing uncommitted to read.
pub(super) async fn start_with(request: Request, local: Option<Vec<String>>) -> Result<(), String> {
    let settings = store::settings(&request.folder);
    let reviewer: Reviewer = settings
        .reviewer
        .ok_or("Choose a reviewer model in Settings > Source control.")?;
    let opened_in = request.opened_in.clone().or_else(|| {
        local
            .is_none()
            .then(|| creator(&request.folder, &request.pull))
            .flatten()
    });
    if let Some(model) = author_model(request.author.as_ref(), opened_in.as_deref())
        && same_model(&model, &reviewer.model)
    {
        return Err(format!(
            "{model} opened this pull request. Choose a different reviewer model in Settings > Source control."
        ));
    }
    let existing = if local.is_some() {
        opened_in
    } else {
        place(settings.thread, opened_in)?
    };
    let claim = Claim::take(&request.pull)?;
    let (pull, cut, files) = match &local {
        None => {
            let (pull, cut) = change(&request.folder, &request.pull).await?;
            (pull, cut, std::collections::BTreeMap::new())
        }
        Some(only) => super::local::prepare(&request.folder, only).await?,
    };
    let head = pull.head.clone();
    let (title, about) = if local.is_some() {
        (
            "Review of uncommitted changes".to_owned(),
            format!("Review of uncommitted changes by {}", reviewer.model),
        )
    } else {
        (
            format!("Review of pull request #{}", request.pull.number),
            format!(
                "Review of pull request #{} by {}",
                request.pull.number, reviewer.model
            ),
        )
    };
    // Made only now, so a review that cannot start leaves no empty thread behind.
    let thread = match existing {
        Some(thread) => thread,
        None => new_thread(&request.folder, title, &reviewer)?,
    };
    let sandbox = Confinement::default();
    sandbox.set(SandboxMode::ReadOnly);
    let model = Some((reviewer.provider.clone(), reviewer.model.clone()));
    let caller = Caller {
        thread: thread.clone(),
        mode: Mode::Plan,
        folder: request.folder.clone(),
        model: model.clone(),
        provider: None,
        confinement: sandbox.clone(),
        team: false,
        member: None,
        depth: 0,
    };
    let handle = crate::orchestration::start(
        &Reviewing,
        &caller,
        Start {
            name: if local.is_some() {
                "review-working-tree".to_owned()
            } else {
                format!("review-{}", request.pull.number)
            },
            description: about,
            profile: "code-reviewer".to_owned(),
            prompt: prompt::build(&pull, &cut),
            spec: AgentSpec {
                folder: request.folder.clone(),
                mode: Mode::Plan,
                system: crate::orchestration::REVIEWER.to_owned(),
                model,
                provider: None,
                confinement: sandbox,
                team: false,
                foreman: false,
            },
        },
    )?;
    let key = claim.keep(handle.clone());
    tokio::spawn(async move {
        let outcome = match handle.wait(LIMIT).await {
            Status::Completed(answer) => {
                findings::parse(&answer).map_or_else(Outcome::Failed, Outcome::Findings)
            }
            Status::Failed(why) => Outcome::Failed(why),
            Status::Cancelled(_) => Outcome::Failed("The review was stopped.".to_owned()),
            Status::Running => {
                handle.kill(Some("it took too long".to_owned()));
                Outcome::Failed("The review took more than 15 minutes and was stopped.".to_owned())
            }
        };
        let review = Review {
            head,
            reviewer,
            thread,
            at: now(),
            left_out: cut.left_out,
            files,
            outcome,
        };
        if let Err(why) = store::set_review(&request.pull, review) {
            vivianne_core::debuglog::log("review", why);
        }
        all().remove(&key);
    });
    Ok(())
}

pub(super) fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Called after a tool of a thread's agent succeeded. A call that opened a pull request links it to the thread, and,
/// when the developer asked for it, starts the review.
pub fn opened_by_tool(
    thread: &str,
    folder: PathBuf,
    author: (String, String),
    call: &ToolCall,
    output: &str,
) {
    if thread.is_empty() {
        return;
    }
    let Some(pull) = created_by(call, output) else {
        return;
    };
    if let Err(why) = store::set_link(&pull, thread) {
        vivianne_core::debuglog::log("review", why);
    }
    let settings = store::settings(&folder);
    if !settings.automatic
        || settings.reviewer.is_none()
        || crate::source_control::settings::github_allowed(&folder).is_err()
        || store::review(&pull).is_some()
    {
        return;
    }
    let request = Request {
        folder,
        pull,
        opened_in: Some(thread.to_owned()),
        author: Some(author),
    };
    let thread = thread.to_owned();
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        runtime.spawn(async move {
            let pull = request.pull.clone();
            let head = String::new();
            if let Err(why) = start(request.clone()).await
                && let Some(reviewer) = store::settings(&request.folder).reviewer
            {
                // An automatic review that cannot start says why on the pull request.
                let review = Review {
                    head,
                    reviewer,
                    thread,
                    at: now(),
                    left_out: Vec::new(),
                    files: std::collections::BTreeMap::new(),
                    outcome: Outcome::Failed(why),
                };
                let _ = store::set_review(&pull, review);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_review_runs_where_the_setting_says() {
        assert_eq!(place(ReviewThread::New, Some("t".into())), Ok(None));
        assert_eq!(place(ReviewThread::New, None), Ok(None));
        assert_eq!(
            place(ReviewThread::Author, Some("t".into())),
            Ok(Some("t".into()))
        );
        assert!(place(ReviewThread::Author, None).is_err_and(|why| why.contains("Settings")));
    }

    #[test]
    fn a_reviewer_can_only_read_and_a_second_review_of_the_same_pull_request_waits() {
        let tools: Vec<String> = Toolbox::reviewing(&std::env::temp_dir())
            .definitions()
            .into_iter()
            .map(|d| d.name)
            .collect();
        assert!(!tools.is_empty());
        for tool in &tools {
            assert!(Mode::Plan.allows(tool), "{tool}");
            assert!(
                ![
                    "shell", "write", "edit", "lsp_edit", "task", "run_code", "debug"
                ]
                .contains(&tool.as_str())
                    && !tool.starts_with("mcp__"),
                "{tool}"
            );
        }
        let pull = PullRef {
            repo: "me/claimed".into(),
            number: 1,
        };
        let first = Claim::take(&pull).unwrap();
        assert!(running(&pull) && Claim::take(&pull).is_err());
        drop(first);
        assert!(!running(&pull));
    }
}
