//! Handing work over: the phone's `start_work`, `find_work` and `work_status`, on this computer. What the person picked
//! under the message box wins over what the model asks for, and what the card shows is exactly what runs: the policy
//! settles a call once ([`Stash`]) and the tool runs only that.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use serde_json::{Value, json};
use vivianne_bots::prompt::outside;
use vivianne_core::guarded::seen;
use vivianne_projects::jobs::{Folder, LEVELS, Order, Seat};
use vivianne_providers::acp;
use vivianne_runtime::store::{self, SavedThread};
use vivianne_tools::{Tool, ToolResult, Toolbox};

use super::page::Hand;
use crate::work::local::{self, Means, Work};
use crate::{account, work};

pub(super) const START: &str = "start_work";
/// A task longer than this cannot be shown whole, so it cannot be agreed to.
const MOST_TASK: usize = 4000;
const MOST_FOUND: usize = 8;
const MOST_MODELS: usize = 40;

/// A call as it was settled, ready to run.
#[derive(Debug, Clone)]
pub(super) struct Plan {
    pub work: Work,
    pub card: String,
}

/// The calls the policy settled and the tool has not yet run, by their arguments.
#[derive(Debug, Default)]
pub(super) struct Stash(Mutex<HashMap<String, Plan>>);

impl Stash {
    pub fn keep(&self, args: &Value, plan: Plan) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // Refused cards stay behind; they are settled again when asked again.
        if all.len() >= 20 {
            all.clear();
        }
        all.insert(args.to_string(), plan);
    }

    fn take(&self, args: &Value) -> Option<Plan> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.remove(&args.to_string())
    }
}

/// What there is to choose from.
pub(super) struct Choices {
    pub projects: Vec<(Folder, PathBuf)>,
    pub seats: Vec<Seat>,
    /// The model new work gets when none is named: the one a new thread would have.
    pub usual: Option<(String, String)>,
}

impl Choices {
    pub fn now() -> Self {
        let worker = work::id().unwrap_or_default();
        let mut projects = work::projects_of(&worker);
        projects.retain(|(_, path)| !super::owns(path));
        Self {
            projects,
            seats: account::seats(),
            usual: crate::chat::setup::usual_model().map(|s| (s.provider, s.model)),
        }
    }
}

struct Model {
    seat: String,
    id: String,
    sub: Option<String>,
    label: String,
    thinking: Vec<String>,
}

fn models(seats: &[Seat]) -> Vec<Model> {
    let mut all = Vec::new();
    for seat in seats {
        for model in &seat.models {
            all.push(Model {
                seat: seat.id.clone(),
                id: model.id.clone(),
                sub: None,
                label: format!("{} ({})", model.name, seat.name),
                thinking: model.thinking.clone(),
            });
            for child in &model.children {
                all.push(Model {
                    seat: seat.id.clone(),
                    id: model.id.clone(),
                    sub: Some(child.id.clone()),
                    label: format!("{} with {}", model.name, child.name),
                    thinking: Vec::new(),
                });
            }
        }
    }
    all
}

/// The one of `all` that `wanted` names: by its whole key or name, else as the only one holding all its words.
fn one<'a, T>(
    all: &'a [T],
    wanted: &str,
    keys: impl Fn(&T) -> Vec<String>,
    shown: impl Fn(&T) -> String,
    what: &str,
) -> Result<&'a T, String> {
    let wanted = wanted.to_lowercase();
    let exact: Vec<&T> = all
        .iter()
        .filter(|t| keys(t).iter().any(|k| k.to_lowercase() == wanted))
        .collect();
    let words: Vec<&str> = wanted.split_whitespace().collect();
    let loose: Vec<&T> = all
        .iter()
        .filter(|t| {
            let all = format!("{} {}", keys(t).join(" "), shown(t)).to_lowercase();
            !words.is_empty() && words.iter().all(|w| all.contains(w))
        })
        .collect();
    let found = if exact.is_empty() { loose } else { exact };
    match found.as_slice() {
        [only] => Ok(*only),
        [] => {
            let have: Vec<String> = all.iter().take(8).map(shown).collect();
            Err(format!(
                "There is no {what} \"{wanted}\" here. There is: {}.",
                have.join(", ")
            ))
        }
        many => {
            let close: Vec<String> = many.iter().take(6).map(|t| shown(t)).collect();
            Err(format!(
                "Which {what}? \"{wanted}\" could be: {}. Ask them.",
                close.join(", ")
            ))
        }
    }
}

fn place(wanted: Option<&str>) -> Result<(), String> {
    match wanted {
        None | Some("here" | "pc") => Ok(()),
        Some("cloud") => Err("Work cannot be handed to the cloud from this computer yet: from their phone only, for now. Do not run it here unless they say so.".to_owned()),
        Some(_) => Err("Work cannot be handed to another computer from this one yet: from their phone only, for now. Do not run it here unless they say so.".to_owned()),
    }
}

fn own_conversation(id: &str) -> Result<SavedThread, String> {
    let saved = store::load(id).ok_or_else(|| {
        "No conversation on this computer has that id. find_work gives them.".to_owned()
    })?;
    if saved.origin.bot || super::is_folder(std::path::Path::new(&saved.workspace)) {
        return Err("That is a conversation with you, not a piece of work.".to_owned());
    }
    Ok(saved)
}

/// Settles one call: `args` of the model's under the person's `hand`.
pub(super) fn resolve(
    args: &Value,
    hand: &Hand,
    choices: &Choices,
    asker: &str,
) -> Result<Plan, String> {
    let said = |key: &str| {
        let value = args[key].as_str().map(str::trim);
        value.filter(|v| !v.is_empty())
    };
    let task = said("task").ok_or("It needs a task.")?;
    if task.chars().count() > MOST_TASK {
        return Err(format!(
            "The task is longer than {MOST_TASK} characters, so it cannot be shown to them whole. Say it shorter."
        ));
    }
    place(hand.place.as_deref().or_else(|| said("place")))?;

    let project_of = |saved: &SavedThread| {
        choices
            .projects
            .iter()
            .find(|(_, p)| p.as_path() == std::path::Path::new(&saved.workspace))
    };
    let project = match hand.project.as_deref().or_else(|| said("project")) {
        None => None,
        // Offered by this computer's own search when nothing of theirs fits.
        Some(new) if new.starts_with("new-") => {
            Some((new.to_owned(), format!("new: {}", &new[4..])))
        }
        Some(wanted) => {
            let found = one(
                &choices.projects,
                wanted,
                |(f, _)| vec![f.id.clone(), f.name.clone()],
                |(f, _)| f.name.clone(),
                "project",
            )?;
            Some((found.0.id.clone(), found.0.name.clone()))
        }
    };
    let mut thread = match hand.thread.as_deref().or_else(|| said("thread")) {
        None => None,
        Some(id) => Some(own_conversation(id)?),
    };
    // Their project stands against a thread the bot named from another.
    if hand.thread.is_none()
        && let (Some(wanted), Some(saved)) = (&hand.project, &thread)
        && project_of(saved).is_none_or(|(f, _)| f.id != *wanted)
    {
        thread = None;
    }
    let code = said("kind") != Some("superbot") || project.is_some() || thread.is_some();
    let project = match &thread {
        Some(saved) => project_of(saved).map(|(f, _)| (f.id.clone(), f.name.clone())),
        None => project,
    };

    let all = models(&choices.seats);
    let label = |m: &Model| m.label.clone();
    let keys = |m: &Model| {
        let mut key = format!("{}/{}", m.seat, m.id);
        if let Some(sub) = &m.sub {
            key = format!("{key}/{sub}");
        }
        let mut keys = vec![key];
        if m.sub.is_none() {
            keys.push(m.id.clone());
        }
        keys.push(m.label.clone());
        keys
    };
    let wanted = hand
        .model
        .as_ref()
        .map(|m| format!("{}/{}", m.seat, m.id))
        .or_else(|| said("model").map(str::to_owned));
    let picked = match &wanted {
        None => None,
        Some(_) if all.is_empty() => {
            return Err(
                "The models on this computer are still being looked up. Try again in a moment."
                    .to_owned(),
            );
        }
        Some(wanted) => Some(one(&all, wanted, keys, label, "model")?),
    };
    let (seat, model, sub, shown) = match (picked, &thread) {
        (Some(m), _) => (m.seat.clone(), m.id.clone(), m.sub.clone(), m.label.clone()),
        (None, Some(saved)) => (
            saved.provider.clone(),
            saved.model.clone(),
            None,
            format!("the thread's own, {}/{}", saved.provider, saved.model),
        ),
        (None, None) => {
            let (seat, model) = choices
                .usual
                .clone()
                .ok_or("No model is set up on this computer.")?;
            let shown = format!("{seat}/{model}");
            (seat, model, None, shown)
        }
    };
    let thinking = hand
        .thinking
        .clone()
        .or_else(|| said("thinking").map(str::to_lowercase))
        .filter(|level| LEVELS.contains(&level.as_str()))
        .filter(|_| seat != acp::PROVIDER && picked.is_none_or(|m| !m.thinking.is_empty()));

    let title: String = said("title")
        .unwrap_or(task)
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(80)
        .collect();
    let where_ = match (&project, code) {
        (Some((_, name)), _) => name.clone(),
        (None, true) => "not named: this computer works out which".to_owned(),
        (None, false) => "none, a folder of its own".to_owned(),
    };
    let card = format!(
        "Hand over {} on this computer: {}\nProject: {}\nThread: {}\nModel: {}\nThinking: {}\nTask:\n{}",
        if code { "coding work" } else { "a task" },
        seen(&title),
        seen(&where_),
        seen(
            &thread
                .as_ref()
                .map_or_else(
                    || match (&project, code) {
                        // With no project named, what is found may be a conversation already going.
                        (None, true) => "a new one, or one already about this, which keeps its own model unless you picked one".to_owned(),
                        _ => "a new one".to_owned(),
                    },
                    |t| t.title.clone()
                )
        ),
        seen(&shown),
        thinking.as_deref().unwrap_or("as usual"),
        seen(task),
    );
    let order = Order {
        id: uuid::Uuid::new_v4().to_string(),
        chat: asker.to_owned(),
        text: task.to_owned(),
        seat,
        model,
        sub,
        switch_model: picked.is_some() && thread.is_some(),
        thread: thread.map(|t| t.id),
        worker: None,
        after: None,
        earlier: String::new(),
        files: Vec::new(),
        at: vivianne_runtime::store::now().saturating_mul(1000),
        project: project.map(|p| p.0),
        thinking,
        title: Some(title.clone()),
        place: None,
        mode: None,
        kind: None,
        find: false,
    };
    Ok(Plan {
        work: Work {
            asker: asker.to_owned(),
            title,
            order,
            code,
            picked: picked.is_some(),
        },
        card,
    })
}

#[derive(Debug, Clone, Copy)]
enum What {
    Start,
    Find,
    Status,
}

struct Hands {
    what: What,
    stash: Arc<Stash>,
}

pub(super) fn add(tools: &mut Toolbox, stash: &Arc<Stash>) {
    for what in [What::Start, What::Find, What::Status] {
        tools.add(Hands {
            what,
            stash: stash.clone(),
        });
    }
}

#[cfg(test)]
pub(super) static MEANS: Mutex<Option<Means>> = Mutex::new(None);

fn means() -> Means {
    #[cfg(test)]
    if let Some(means) = MEANS.lock().unwrap_or_else(PoisonError::into_inner).clone() {
        return means;
    }
    Means::default()
}

impl Hands {
    fn start(&self, args: &Value) -> Result<String, String> {
        let plan = self
            .stash
            .take(args)
            .ok_or("It was not settled. Call it again.")?;
        let app = crate::app::current().ok_or("Vivianne is still starting.")?;
        local::launch(&app, plan.work, means())?;
        Ok("Started. It goes on by itself; what comes of it arrives in this conversation. Do not wait for it or say it is done.".to_owned())
    }
}

fn lines_of(words: &str) -> Vec<(store::Summary, String)> {
    let choices = Choices::now();
    let wanted: Vec<String> = words
        .to_lowercase()
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let mut all: Vec<_> = store::list_everywhere()
        .into_iter()
        .filter(|(_, t)| !t.origin.bot && !t.title.is_empty())
        .map(|(folder, thread)| {
            let project = choices
                .projects
                .iter()
                .find(|(_, p)| p.as_path() == std::path::Path::new(&folder))
                .map_or_else(String::new, |(f, _)| f.name.clone());
            (thread, project)
        })
        .collect();
    all.retain(|(t, project)| {
        let text = format!("{} {project}", t.title).to_lowercase();
        wanted.is_empty() || wanted.iter().any(|w| text.contains(w))
    });
    all.sort_by_key(|(t, _)| std::cmp::Reverse(t.updated_at));
    all.truncate(MOST_FOUND);
    all
}

fn find(words: &str) -> String {
    let found = lines_of(words);
    if found.is_empty() {
        return "None.".to_owned();
    }
    let lines: Vec<String> = found
        .iter()
        .map(|(t, project)| {
            let project = if project.is_empty() { "none" } else { project };
            format!("- id {}: {}. Project {project}.", t.id, t.title)
        })
        .collect();
    outside("their computers", &lines.join("\n"))
}

fn status() -> String {
    let choices = Choices::now();
    let mut work: Vec<_> = store::list_everywhere()
        .into_iter()
        .filter_map(|(_, t)| Some((t.updated_at, t.title, t.origin.handed?.stands)))
        .collect();
    work.sort_by_key(|w| std::cmp::Reverse(w.0));
    let work: Vec<String> = work
        .iter()
        .take(MOST_FOUND)
        .map(|(_, title, stands)| format!("- {title}: {stands:?}"))
        .collect();
    let projects: Vec<&str> = choices
        .projects
        .iter()
        .map(|(f, _)| f.name.as_str())
        .collect();
    let all = models(&choices.seats);
    let names: Vec<&str> = all
        .iter()
        .take(MOST_MODELS)
        .map(|m| m.label.as_str())
        .collect();
    format!(
        "Work:\n{}\nThis computer's projects: {}\nModels here: {}\nOnly this computer can be handed work from here.",
        if work.is_empty() {
            "none".to_owned()
        } else {
            work.join("\n")
        },
        if projects.is_empty() {
            "none".to_owned()
        } else {
            projects.join(", ")
        },
        if names.is_empty() {
            "still being looked up".to_owned()
        } else {
            names.join("; ")
        },
    )
}

#[async_trait]
impl Tool for Hands {
    fn name(&self) -> &str {
        match self.what {
            What::Start => START,
            What::Find => "find_work",
            What::Status => "work_status",
        }
    }

    fn definition(&self) -> Option<Value> {
        let text = |about: &str| json!({ "type": "string", "description": about });
        let (description, properties, required): (&str, Value, &[&str]) = match self.what {
            What::Start => (
                "Give work to this computer. kind code is anything about a codebase or software project; kind superbot is other long work or work on files. It goes on by itself and what comes of it arrives in this conversation.",
                json!({
                    "kind": { "type": "string", "enum": ["code", "superbot"] },
                    "title": text("What it is, in a few words."),
                    "task": text("The whole job, for someone who has not seen this conversation."),
                    "project": text("The project they named. Leave it out if they named none."),
                    "thread": text("Only to go on in a conversation that exists: its id from find_work."),
                    "model": text("Only when they ask for a model or coding agent by name."),
                    "thinking": { "type": "string", "enum": LEVELS, "description": "Only when they say how hard to think." },
                    "place": { "type": "string", "enum": ["pc", "cloud"], "description": "Only when they say where." },
                }),
                &["kind", "title", "task"],
            ),
            What::Find => (
                "Find the person's conversations with coding agents and Vivianne on this computer, by title or project. Gives each one's id.",
                json!({ "words": text("Words of its title or project. Empty: the latest.") }),
                &[],
            ),
            What::Status => (
                "What was handed over lately and how it stands, and the projects and models there are.",
                json!({}),
                &[],
            ),
        };
        Some(json!({
            "name": self.name(),
            "description": description,
            "parameters": { "type": "object", "properties": properties, "required": required },
        }))
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        match self.what {
            What::Start => match self.start(args) {
                Ok(said) => ToolResult::ok(said),
                Err(why) => ToolResult::error(why),
            },
            What::Find => ToolResult::ok(find(args["words"].as_str().unwrap_or_default())),
            What::Status => ToolResult::ok(status()),
        }
    }
}
