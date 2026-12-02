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

/// The longest a review may take.
const LIMIT: Duration = Duration::from_secs(900);
const MOST_STEPS: usize = 30;

const READ_ONLY: &str = "# Read-only
You can only read and search the project's files. You cannot change anything or run anything.";

/// The reviews under way; `None` while one is being set up.
static RUNNING: LazyLock<Mutex<HashMap<(String, u64), Option<Arc<Handle>>>>> = LazyLock::new(Mutex::default);

/// A review to make.
#[derive(Debug, Clone)]
pub struct Request {
    pub folder: PathBuf,
    /// The thread that opened the pull request.
    pub thread: String,
    pub pull: PullRef,
    /// That thread's provider and model when the caller knows them; else they are read from the saved thread.
    pub author: Option<(String, String)>,
}

fn key(pull: &PullRef) -> (String, u64) {
    (pull.repo.to_ascii_lowercase(), pull.number)
}

fn all() -> std::sync::MutexGuard<'static, HashMap<(String, u64), Option<Arc<Handle>>>> {
    RUNNING.lock().unwrap_or_else(PoisonError::into_inner)
}

#[must_use]
pub fn running(pull: &PullRef) -> bool {
    all().contains_key(&key(pull))
}

/// Stops the review of `pull`, if one is under way.
pub fn stop(pull: &PullRef) -> bool {
    all().get(&key(pull)).and_then(Option::as_ref).is_some_and(|handle| handle.kill(Some("stopped on the Reviews page".to_owned())))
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
        let provider = env::provider_for(if provider == "local" { "openai" } else { &provider })?;
        let system = format!("{}\nThe project is in {}.", spec.system, spec.folder.display());
        let agent = Agent::new(provider, &model, Some(system), Toolbox::reviewing(&spec.folder))
            .with_max_steps(MOST_STEPS)
            .with_instructions(vec![spec.folder.display().to_string()]);
        agent.set_mode(Mode::Plan);
        // The person's Plan mode text would ask for a plan.
        agent.set_section("mode", order::MODE, READ_ONLY);
        Ok(agent)
    }
}

/// The author's model, as far as it is known.
fn author_of(request: &Request) -> Result<(String, String), String> {
    if let Some(author) = &request.author {
        return Ok(author.clone());
    }
    crate::store::load(&request.thread)
        .map(|saved| (saved.provider, saved.model))
        .ok_or_else(|| "The thread that opened this pull request is no longer saved. Choose another.".to_owned())
}

fn text(value: &serde_json::Value, pointer: &str) -> String {
    value.pointer(pointer).and_then(serde_json::Value::as_str).unwrap_or_default().to_owned()
}

/// Starts the review and returns once the reviewer is at work; what it finds is saved when it is done.
///
/// # Errors
/// No reviewer is chosen, it is the author's own model, one is under way, or GitHub or the model cannot be reached.
pub async fn start(request: Request) -> Result<(), String> {
    let reviewer: Reviewer = store::settings(&request.folder).reviewer.ok_or("Choose a reviewer model first.")?;
    let (_, author_model) = author_of(&request)?;
    if same_model(&author_model, &reviewer.model) {
        return Err(format!("{author_model} opened this pull request. Choose a different model to review it."));
    }
    let claim = Claim::take(&request.pull)?;
    let cwd = request.folder.display().to_string();
    let token = vivianne_ai::host::stored_api_key("github");
    let path = format!("/repos/{}/pulls/{}", request.pull.repo, request.pull.number);
    let found = github::request(token.clone(), &cwd, &path, "GET", None, false).await?;
    let diff = github::pull_diff(token, &cwd, &path).await?;
    let cut = prompt::cut(&diff);
    if cut.diff.is_empty() {
        return Err("There is no text change to review.".to_owned());
    }
    let head = text(&found, "/head/sha");
    let pull = Pull {
        number: request.pull.number,
        title: text(&found, "/title"),
        body: text(&found, "/body"),
        head: head.clone(),
        local_head: git(&cwd, &["rev-parse", "HEAD"]).await.ok().map(|s| s.trim().to_owned()),
    };
    let sandbox = Confinement::default();
    sandbox.set(SandboxMode::ReadOnly);
    let model = Some((reviewer.provider.clone(), reviewer.model.clone()));
    let caller = Caller {
        thread: request.thread.clone(),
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
            name: format!("review-{}", request.pull.number),
            description: format!("Review of pull request #{} by {}", request.pull.number, reviewer.model),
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
            },
        },
    )?;
    let key = claim.keep(handle.clone());
    tokio::spawn(async move {
        let outcome = match handle.wait(LIMIT).await {
            Status::Completed(answer) => findings::parse(&answer).map_or_else(Outcome::Failed, Outcome::Findings),
            Status::Failed(why) => Outcome::Failed(why),
            Status::Cancelled(_) => Outcome::Failed("The review was stopped.".to_owned()),
            Status::Running => {
                handle.kill(Some("it took too long".to_owned()));
                Outcome::Failed("The review took more than 15 minutes and was stopped.".to_owned())
            }
        };
        let review = Review { head, reviewer, thread: request.thread.clone(), at: now(), left_out: cut.left_out, outcome };
        if let Err(why) = store::set_review(&request.pull, review) {
            vivianne_core::debuglog::log("review", why);
        }
        all().remove(&key);
    });
    Ok(())
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Called after a tool of a thread's agent succeeded. A call that opened a pull request links it to the thread, and,
/// when the developer asked for it, starts the review.
pub fn opened_by_tool(thread: &str, folder: PathBuf, author: (String, String), call: &ToolCall, output: &str) {
    if thread.is_empty() {
        return;
    }
    let Some(pull) = created_by(call, output) else { return };
    if let Err(why) = store::set_link(&pull, thread) {
        vivianne_core::debuglog::log("review", why);
    }
    let settings = store::settings(&folder);
    if !settings.automatic || settings.reviewer.is_none() || store::review(&pull).is_some() {
        return;
    }
    let request = Request { folder, thread: thread.to_owned(), pull, author: Some(author) };
    if let Ok(runtime) = tokio::runtime::Handle::try_current() {
        runtime.spawn(async move {
            let pull = request.pull.clone();
            let head = String::new();
            if let Err(why) = start(request.clone()).await
                && let Some(reviewer) = store::settings(&request.folder).reviewer
            {
                // An automatic review that cannot start says why on the pull request.
                let review = Review { head, reviewer, thread: request.thread, at: now(), left_out: Vec::new(), outcome: Outcome::Failed(why) };
                let _ = store::set_review(&pull, review);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reviewer_can_only_read_and_a_second_review_of_the_same_pull_request_waits() {
        let tools: Vec<String> = Toolbox::reviewing(&std::env::temp_dir()).definitions().into_iter().map(|d| d.name).collect();
        assert!(!tools.is_empty());
        for tool in &tools {
            assert!(Mode::Plan.allows(tool), "{tool}");
            assert!(!["shell", "write", "edit", "lsp_edit", "task", "run_code", "debug"].contains(&tool.as_str()) && !tool.starts_with("mcp__"), "{tool}");
        }
        let pull = PullRef { repo: "me/claimed".into(), number: 1 };
        let first = Claim::take(&pull).unwrap();
        assert!(running(&pull) && Claim::take(&pull).is_err());
        drop(first);
        assert!(!running(&pull));
    }
}
