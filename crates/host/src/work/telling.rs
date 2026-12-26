//! What a run does, as the phone hears it: whole passages rather than tokens, one line a step, and the questions.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedSender;
use vivianne_projects::jobs::{Answer, Ask, Device, answer_words};
use vivianne_providers::acp::ToolInfo;
use vivianne_runtime::AgentEvent;
use vivianne_tools::confinement::Confinement;

use super::secrets::signer;
use crate::chat::headers::header_of;
use crate::chat::items::{self, Change, Item, ToolItem};

/// How long a question waits for the person before it is refused.
pub(super) const PATIENCE: Duration = Duration::from_mins(10);
/// The bytes of words in one event: well under what the service takes, however the JSON turns out.
const PASSAGE: usize = 12 * 1024;
/// A long job says its last words even when it took very many steps.
const MOST_STEPS: usize = 600;
const MOST_DETAIL: usize = 4000;
/// What a coding agent's requests are all filed under: it says what it wants, not which tool of ours it is.
const ANY: &str = "everything it asks";
/// The longest command "for this job" can stand for.
const MOST_COVERED: usize = 200;

/// What a file holds or will hold: the only words of a request that may be cut when shown.
const FILE_WORDS: [&str; 9] = [
    "content",
    "old",
    "new",
    "old_string",
    "new_string",
    "old_text",
    "new_text",
    "oldText",
    "newText",
];

/// One event for the phone, under a mark that makes sending it twice harmless.
#[derive(Debug)]
pub(super) struct Said {
    pub mark: String,
    pub kind: &'static str,
    pub body: Value,
}

struct Open {
    /// The run's own id for it.
    id: String,
    ask: Ask,
    since: Instant,
}

pub(super) struct Telling {
    /// The task said it belongs in a project, so it ends here.
    pub moved: bool,
    pub to: UnboundedSender<Said>,
    pub job: String,
    pub folder: PathBuf,
    /// The file mode our own agent is held to; `None` for a coding agent.
    pub access: Option<Confinement>,
    items: Vec<Item>,
    /// The items before this one have been told.
    told: usize,
    steps: usize,
    asked: usize,
    open: BTreeMap<String, Open>,
    always: HashSet<String>,
    /// Questions a yes for the whole job must not cover, by the run's own id.
    once_only: HashSet<String>,
}

/// A step as the person reads it on their phone: what was done, to what, with no tool's own name and no path of this
/// computer. A path under the job's folder is said from there; any other by its name alone.
fn plain_step(tool: &ToolItem, folder: &std::path::Path) -> String {
    let header = header_of(tool);
    let verb = match (header.verb, tool.name.as_str()) {
        ("Used", "run_code") => return "Ran a script".to_owned(),
        ("Used", _) => return format!("Used {}", tool.name.replace('_', " ")),
        ("Ran", _) => return "Ran a command".to_owned(),
        (verb, _) => verb,
    };
    let target = header.target.replace('\\', "/");
    let under = format!("{}/", folder.display().to_string().replace('\\', "/"));
    let shown = match target.strip_prefix(&under) {
        Some(rest) => rest,
        None if std::path::Path::new(&header.target).is_absolute() => {
            target.rsplit('/').next().unwrap_or_default()
        }
        None => &target,
    };
    format!("{verb} {}", cut(shown, 200)).trim().to_owned()
}

fn cut(text: &str, most: usize) -> String {
    let out: String = text.chars().take(most).collect();
    match text.chars().count().saturating_sub(most) {
        0 => out,
        more => format!("{out}\n… and {more} more characters"),
    }
}

/// `text` in pieces of at most `most` bytes, split between characters.
fn pieces(text: &str, most: usize) -> Vec<&str> {
    let (mut rest, mut out) = (text, Vec::new());
    while !rest.is_empty() {
        let (piece, after) = rest.split_at(rest.floor_char_boundary(most));
        out.push(piece);
        rest = after;
    }
    out
}

impl Telling {
    pub fn new(
        to: UnboundedSender<Said>,
        job: &str,
        folder: PathBuf,
        access: Option<Confinement>,
    ) -> Self {
        Self {
            moved: false,
            to,
            job: job.to_owned(),
            folder,
            access,
            items: Vec::new(),
            told: 0,
            steps: 0,
            asked: 0,
            open: BTreeMap::new(),
            always: HashSet::new(),
            once_only: HashSet::new(),
        }
    }

    pub fn each_time(&mut self, id: &str, so: bool) {
        if so {
            self.once_only.insert(id.to_owned());
        }
    }

    pub fn say(&self, mark: String, kind: &'static str, body: Value) {
        let _ = self.to.send(Said { mark, kind, body });
    }

    pub fn note(&self, mark: &str, text: &str) {
        self.say(format!("note:{mark}"), "note", json!({ "text": text }));
    }

    /// Hears one event, with what a coding agent's question is about. The answer, when the run can be told at once:
    /// `(id, allow)`.
    pub fn hear(&mut self, event: &AgentEvent, wanted: Option<ToolInfo>) -> Option<(String, bool)> {
        let change = items::apply(&mut self.items, event);
        if let Change::Appended = change {
            let last = self.items.len() - 1;
            // What came before the newest item will not change any more.
            self.tell_until(last);
        }
        match event {
            AgentEvent::Approval { id, title } => self.ask(id, title, wanted),
            // Told as its own kind, so the phone can put its coding card up.
            AgentEvent::ToolStart { id, name, args } if name == crate::superbot::NEEDS_PROJECT => {
                let why = cut(args["why"].as_str().unwrap_or_default(), 500);
                self.moved = true;
                self.say(format!("coding:{id}"), "coding", json!({ "why": why }));
                None
            }
            // A plan sent as a card is what a plan job is for: the reply only mentions it.
            AgentEvent::ToolStart { id, name, args } if name == "present_plan" => {
                if let Some(plan) = args["plan"].as_str() {
                    for (n, piece) in pieces(plan.trim(), PASSAGE).into_iter().enumerate() {
                        self.say(format!("plan:{id}:{n}"), "text", json!({ "text": piece }));
                    }
                }
                None
            }
            // Told when it is over, since its line says what it did.
            AgentEvent::ToolEnd { is_error, .. } => {
                if let Change::Updated(at) = change
                    && let Item::Tool(tool) = &self.items[at]
                    && self.steps < MOST_STEPS
                {
                    self.steps += 1;
                    let title = plain_step(tool, &self.folder);
                    let body = json!({ "text": title, "failed": is_error });
                    self.say(format!("step:{at}"), "step", body);
                }
                None
            }
            _ => None,
        }
    }

    fn tell_until(&mut self, end: usize) {
        for at in self.told..end {
            if let Item::Assistant(text) = &self.items[at] {
                for (n, piece) in pieces(text.trim(), PASSAGE).into_iter().enumerate() {
                    self.say(format!("text:{at}:{n}"), "text", json!({ "text": piece }));
                }
            }
        }
        self.told = self.told.max(end);
    }

    /// Nothing more is coming.
    pub fn end(&mut self) {
        self.tell_until(self.items.len());
    }

    fn tool(&self, id: &str) -> Option<&ToolItem> {
        self.items.iter().rev().find_map(|item| match item {
            Item::Tool(tool) if tool.id == id => Some(tool),
            _ => None,
        })
    }

    /// What `always` would cover, or nothing where each time has to be asked: leaving the job's folder, or changing a
    /// file that decides what runs next.
    fn group(&self, id: &str) -> String {
        if self.once_only.contains(id) {
            return String::new();
        }
        // A command is covered only as it stands: what is on the list of outward ones is never all of them.
        let command = self
            .tool(id)
            .and_then(|tool| tool.args["command"].as_str().map(str::to_owned));
        if let Some(command) = command.as_deref() {
            if command.chars().count() > MOST_COVERED {
                return String::new();
            }
        }
        let Some(access) = &self.access else {
            return command.map_or_else(|| ANY.to_owned(), |c| format!("this command: {c}"));
        };
        let Some(tool) = self.tool(id) else {
            return String::new();
        };
        let inside = matches!(
            access.asked_in(&self.folder, &tool.name, &tool.args),
            Ok(None)
        );
        let changes = vivianne_providers::acp::changes_what_runs(&tool.name, &tool.args);
        if inside && !changes && access.is_confined() {
            command.map_or_else(|| tool.name.clone(), |c| format!("this command: {c}"))
        } else {
            String::new()
        }
    }

    /// What a question is about: what has to be shown whole, then a file's words, which may be cut. `None` when there is
    /// nothing to show.
    fn detail(&self, id: &str, title: &str, wanted: Option<ToolInfo>) -> Option<(String, String)> {
        // An agent may ask with a title alone, having said the rest when it announced the call.
        let bare = |args: &Value| {
            args.as_object()
                .is_none_or(|a| a.keys().all(|k| ["title", "path"].contains(&k.as_str())))
        };
        let (name, mut args) = match wanted {
            Some(asked) if bare(&asked.args) => match self.tool(&asked.id) {
                Some(tool) if !bare(&tool.args) => (tool.name.clone(), tool.args.clone()),
                // Its own words are all there is, and the person is told so.
                _ => {
                    let path = asked.args["path"].as_str().unwrap_or_default();
                    return asked.args["title"].is_string().then(|| {
                        let whole = format!("It sent only this description:\n{title}\n{path}");
                        (whole.trim_end().to_owned(), String::new())
                    });
                }
            },
            Some(asked) => (asked.name, asked.args),
            None => {
                let tool = self.tool(id)?;
                (tool.name.clone(), tool.args.clone())
            }
        };
        let decides = vivianne_providers::acp::changes_what_runs(&name, &args);
        let fields = args.as_object_mut()?;
        let only_command = fields
            .keys()
            .all(|k| ["command", "description", "title"].contains(&k.as_str()));
        if let (Some(command), true) = (fields.get("command").and_then(Value::as_str), only_command)
        {
            return Some((command.to_owned(), String::new()));
        }
        let mut words = String::new();
        if ["write", "edit"].contains(&name.as_str()) && !decides {
            for key in FILE_WORDS {
                if let Some(Value::String(text)) = fields.get(key) {
                    words.extend(["\n", key, ": ", text.as_str()]);
                    fields.remove(key);
                }
            }
        }
        Some((args.to_string(), words))
    }

    fn ask(&mut self, id: &str, title: &str, wanted: Option<ToolInfo>) -> Option<(String, bool)> {
        // A coding agent doing work apart edits its own folder without a word from the person.
        let own_edit = self.access.is_none()
            && crate::superbot::is_job(&self.folder)
            && wanted.as_ref().is_some_and(|tool| {
                ["write", "edit"].contains(&tool.name.as_str())
                    && vivianne_core::held::inside(&tool.args, &self.folder)
                    && !vivianne_providers::acp::changes_what_runs(&tool.name, &tool.args)
            });
        if own_edit {
            return Some((id.to_owned(), true));
        }
        // A coding agent says what it wants; ours was judged by its own loop.
        let outward = self.access.is_none()
            && wanted.as_ref().is_some_and(|tool| {
                vivianne_core::delegated::asks_every_time(&tool.name, &tool.args)
                    || vivianne_providers::acp::changes_what_runs(&tool.name, &tool.args)
            });
        let always = if outward {
            String::new()
        } else {
            self.group(id)
        };
        if self.always.contains(&always) {
            return Some((id.to_owned(), true));
        }
        // Nobody can agree to what they were not shown.
        let shown = self.detail(id, title, wanted);
        let shown = shown.filter(|(whole, _)| whole.chars().count() <= MOST_DETAIL);
        let Some((whole, words)) = shown else {
            self.note(
                &format!("hidden:{id}"),
                "It wanted to do something that is too long to show here, or did not say what, so it was not allowed. \
                 Ask it to work in smaller steps, or to put a long command in a file first.",
            );
            return Some((id.to_owned(), false));
        };
        self.asked += 1;
        let ask = Ask {
            ask: format!("q{}", self.asked),
            title: cut(title, 500),
            detail: cut(&(whole + &words), MOST_DETAIL),
            always,
        };
        self.say(format!("ask:{}", ask.ask), "ask", json!(ask));
        self.open.insert(
            ask.ask.clone(),
            Open {
                id: id.to_owned(),
                ask,
                since: Instant::now(),
            },
        );
        None
    }

    /// The person's answer to an open question, if one of their `devices` gave it: what the run is to be told.
    pub fn answered(&mut self, answer: &Answer, devices: &[Device]) -> Vec<(String, bool)> {
        let Some(open) = self.open.get(&answer.ask) else {
            return Vec::new();
        };
        let words = answer_words(&self.job, &answer.ask, &answer.say, &open.ask.shown());
        let always = answer.say == "always" && !open.ask.always.is_empty();
        let yes = answer.say == "allow" || always;
        if signer(devices, &words, &answer.mac).is_none() || !(yes || answer.say == "refuse") {
            self.note(
                &format!("unsigned:{}", answer.ask),
                "An answer that did not come from a phone of yours was ignored.",
            );
            return Vec::new();
        }
        let mut told = Vec::new();
        if let Some(open) = self.open.remove(&answer.ask) {
            if always {
                // The others of the same kind that already wait are answered by this too.
                let also: Vec<String> = self
                    .open
                    .iter()
                    .filter(|(_, o)| o.ask.always == open.ask.always)
                    .map(|(ask, _)| ask.clone())
                    .collect();
                told.extend(
                    also.iter()
                        .filter_map(|ask| self.open.remove(ask))
                        .map(|o| (o.id, true)),
                );
                self.always.insert(open.ask.always);
            }
            told.push((open.id, yes));
        }
        told
    }

    /// The person answered at this computer. `false`: that question is not open any more.
    pub fn answered_here(&mut self, id: &str, allow: bool) -> bool {
        let Some(ask) = self
            .open
            .iter()
            .find_map(|(ask, o)| (o.id == id).then(|| ask.clone()))
        else {
            return false;
        };
        self.open.remove(&ask);
        let said = if allow { "Allowed" } else { "Refused" };
        self.say(
            format!("note:here:{ask}"),
            "note",
            json!({ "ask": ask, "text": format!("{said} on the computer.") }),
        );
        true
    }

    /// The questions nobody answered in time.
    pub fn given_up(&mut self) -> Vec<(String, bool)> {
        let late: Vec<String> = self
            .open
            .iter()
            .filter(|(_, o)| o.since.elapsed() >= PATIENCE)
            .map(|(ask, _)| ask.clone())
            .collect();
        late.iter()
            .filter_map(|ask| {
                self.say(
                    format!("note:late:{ask}"),
                    "note",
                    json!({ "ask": ask, "text": "Nobody answered in 10 minutes, so it was not allowed." }),
                );
                self.open.remove(ask).map(|o| (o.id, false))
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "telling_tests.rs"]
mod tests;

#[cfg(test)]
mod plain_tests {
    use super::*;

    #[test]
    fn a_step_names_no_tool_and_no_path_of_this_computer() {
        let folder = std::env::temp_dir().join("job");
        let step = |name: &str, args: Value| {
            let mut items = Vec::new();
            let start = AgentEvent::ToolStart {
                id: "1".to_owned(),
                name: name.to_owned(),
                args,
            };
            items::apply(&mut items, &start);
            let Some(Item::Tool(tool)) = items.pop() else {
                panic!("a tool row");
            };
            plain_step(&tool, &folder)
        };
        let inside = folder.join(".scratch").join("list.md");
        assert_eq!(
            step("write", json!({ "path": inside.display().to_string() })),
            "Wrote .scratch/list.md"
        );
        let outside = std::env::temp_dir().join("elsewhere.txt");
        assert_eq!(
            step("read", json!({ "path": outside.display().to_string() })),
            "Read elsewhere.txt"
        );
        assert_eq!(step("run_code", json!({ "code": "x" })), "Ran a script");
        assert_eq!(
            step("shell", json!({ "command": "dir C:/x" })),
            "Ran a command"
        );
    }
}
