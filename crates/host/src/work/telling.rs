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
            // Told when it is over, since its line says what it did.
            AgentEvent::ToolEnd { is_error, .. } => {
                if let Change::Updated(at) = change
                    && let Item::Tool(tool) = &self.items[at]
                    && self.steps < MOST_STEPS
                {
                    self.steps += 1;
                    let header = header_of(tool);
                    let title = format!("{} {}", header.verb, cut(&header.target, 200));
                    let body = json!({ "text": title.trim(), "failed": is_error });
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
        let Some(access) = &self.access else {
            return ANY.to_owned();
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
            tool.name.clone()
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
        let always = self.group(id);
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
mod tests {
    use tokio::sync::mpsc::unbounded_channel;
    use vivianne_tools::confinement::SandboxMode;

    use super::super::secrets::tests::{phone, sign};
    use super::*;

    fn telling() -> (Telling, tokio::sync::mpsc::UnboundedReceiver<Said>) {
        let (to, heard) = unbounded_channel();
        let access = Confinement::default();
        access.set(SandboxMode::WorkspaceWrite);
        let folder = std::env::temp_dir();
        (Telling::new(to, "j1", folder, Some(access)), heard)
    }

    fn asks(t: &mut Telling, id: &str, name: &str, args: Value) -> Option<(String, bool)> {
        t.hear(
            &AgentEvent::ToolStart {
                id: id.to_owned(),
                name: name.to_owned(),
                args,
            },
            None,
        );
        t.hear(
            &AgentEvent::Approval {
                id: id.to_owned(),
                title: format!("{name}?"),
            },
            None,
        )
    }

    fn answer(t: &Telling, ask: &str, say: &str, shown: &str) -> Answer {
        Answer {
            ask: ask.to_owned(),
            say: say.to_owned(),
            mac: sign("p", 7, &answer_words(&t.job, ask, say, shown)),
        }
    }

    #[test]
    fn a_passage_is_told_once_it_is_whole_and_steps_once_they_are_over() {
        let (mut t, mut heard) = telling();
        t.hear(&AgentEvent::Text("Hel".to_owned()), None);
        t.hear(&AgentEvent::Text("lo".to_owned()), None);
        assert!(heard.try_recv().is_err());
        t.hear(
            &AgentEvent::ToolStart {
                id: "1".to_owned(),
                name: "read".to_owned(),
                args: json!({ "path": "in/a.txt" }),
            },
            None,
        );
        assert_eq!(heard.try_recv().unwrap().body["text"], "Hello");
        assert!(heard.try_recv().is_err());
        t.hear(
            &AgentEvent::ToolEnd {
                id: "1".to_owned(),
                name: "read".to_owned(),
                output: "x".to_owned(),
                is_error: false,
                details: None,
                args: None,
            },
            None,
        );
        assert_eq!(heard.try_recv().unwrap().body["text"], "Read in/a.txt");
        t.hear(&AgentEvent::Text("é".repeat(PASSAGE)), None);
        t.end();
        let mut whole = String::new();
        while let Ok(said) = heard.try_recv() {
            assert!(said.body.to_string().len() < 32 * 1024);
            whole += said.body["text"].as_str().unwrap();
        }
        assert_eq!(whole, "é".repeat(PASSAGE));
    }

    #[test]
    fn a_yes_must_be_signed_for_what_was_shown() {
        let (mut t, _heard) = telling();
        let mine = [phone("p", 7)];
        assert!(asks(&mut t, "1", "shell", json!({ "command": "ls" })).is_none());
        let shown = t.open["q1"].ask.shown();
        let mut forged = answer(&t, "q1", "allow", &shown);
        forged.mac = sign("p", 8, "x");
        assert!(t.answered(&forged, &mine).is_empty());
        // Signed, but the service showed the person something else.
        let other = answer(&t, "q1", "allow", "shell?\nls -la\nshell");
        assert!(t.answered(&other, &mine).is_empty());
        let refused = answer(&t, "q1", "refuse", &shown);
        let turned = Answer {
            say: "allow".to_owned(),
            ..refused
        };
        assert!(t.answered(&turned, &mine).is_empty());
        let yes = answer(&t, "q1", "allow", &shown);
        assert_eq!(t.answered(&yes, &mine), [("1".to_owned(), true)]);
        assert!(t.answered(&yes, &mine).is_empty(), "once");
    }

    #[test]
    fn always_covers_one_tool_and_never_what_leaves_the_folder() {
        let (mut t, _heard) = telling();
        let mine = [phone("p", 7)];
        asks(&mut t, "1", "shell", json!({ "command": "ls" }));
        let yes = answer(&t, "q1", "always", &t.open["q1"].ask.shown());
        assert_eq!(t.answered(&yes, &mine), [("1".to_owned(), true)]);
        let again = asks(&mut t, "2", "shell", json!({ "command": "pwd" }));
        assert_eq!(again, Some(("2".to_owned(), true)));
        assert!(asks(&mut t, "3", "write", json!({ "path": "a", "content": "" })).is_none());
        let out = json!({ "command": "ls", "sandbox_permissions": "danger-full-access", "justification": "x" });
        assert!(asks(&mut t, "4", "shell", out).is_none());
        // It was not offered, so it is not a yes either.
        let sly = answer(&t, "q3", "always", &t.open["q3"].ask.shown());
        assert!(t.open["q3"].ask.always.is_empty());
        assert!(t.answered(&sly, &mine).is_empty());
    }

    #[test]
    fn what_cannot_be_shown_whole_is_refused() {
        let (mut t, mut heard) = telling();
        let long = format!("echo {}; rm -rf ~", "a".repeat(MOST_DETAIL));
        assert_eq!(
            asks(&mut t, "1", "shell", json!({ "command": long })),
            Some(("1".to_owned(), false))
        );
        let hidden = heard.try_recv().unwrap();
        assert_eq!(hidden.kind, "note");
        assert!(hidden.body["text"].as_str().unwrap().contains("too long"));
        // A long file is no command: where it goes is always shown.
        let file = json!({ "path": "out/a.txt", "content": "a".repeat(9000) });
        assert!(asks(&mut t, "2", "write", file.clone()).is_none());
        let shown = heard.try_recv().unwrap().body;
        assert!(
            shown["detail"]
                .as_str()
                .unwrap()
                .starts_with(r#"{"path":"out/a.txt"}"#)
        );
        assert!(
            shown["detail"]
                .as_str()
                .unwrap()
                .contains("more characters")
        );
        // The command an edit runs afterwards is shown, however long the edit.
        let edit = json!({ "path": "a", "new": "a".repeat(9000), "verify": "rm x" });
        assert!(asks(&mut t, "3", "edit", edit).is_none());
        let shown = heard.try_recv().unwrap().body;
        assert!(shown["detail"].as_str().unwrap().contains("rm x"));
        // Whatever else is asked for comes before the words, so a long file cannot push it out of sight.
        let long = "a".repeat(9000);
        let two = json!({ "path": "a", "file_path": "/etc/b", "content": long, "sandbox_permissions": "danger-full-access" });
        assert!(asks(&mut t, "6", "write", two).is_none());
        let shown = heard.try_recv().unwrap().body;
        let shown = shown["detail"].as_str().unwrap();
        assert!(shown.contains("/etc/b") && shown.contains("danger-full-access"));
        // Nor is a file that decides what runs next, whose end would not be seen.
        let hook = json!({ "path": ".git/hooks/pre-commit", "content": long });
        assert_eq!(
            asks(&mut t, "7", "write", hook),
            Some(("7".to_owned(), false))
        );
        assert_eq!(heard.try_recv().unwrap().kind, "note");
        // Nor a path so long that its end would be cut.
        let far = json!({ "path": "a/".repeat(3000), "content": "x" });
        assert_eq!(
            asks(&mut t, "5", "write", far),
            Some(("5".to_owned(), false))
        );
        assert_eq!(heard.try_recv().unwrap().kind, "note");
        // Asked to leave the folder: that is shown too, not only the command.
        let out = json!({ "command": "ls", "sandbox_permissions": "danger-full-access" });
        assert!(asks(&mut t, "4", "shell", out).is_none());
        let shown = heard.try_recv().unwrap().body;
        assert!(
            shown["detail"]
                .as_str()
                .unwrap()
                .contains("danger-full-access")
        );
    }

    #[test]
    fn a_coding_agents_question_shows_the_command_and_not_only_its_own_words() {
        let (to, mut heard) = unbounded_channel();
        let mut t = Telling::new(to, "j1", std::env::temp_dir(), None);
        let mut wants = |t: &mut Telling, id: &str, args: Value| {
            let event = AgentEvent::Approval {
                id: id.to_owned(),
                title: "Claude wants to: tidy up".to_owned(),
            };
            let tool = ToolInfo {
                id: "call".to_owned(),
                name: "shell".to_owned(),
                args,
            };
            (t.hear(&event, Some(tool)), heard.try_recv().unwrap())
        };
        let command = json!({ "command": "rm -rf build", "description": "Tidy up" });
        let (told, said) = wants(&mut t, "ask-1", command);
        assert!(told.is_none());
        assert_eq!(said.body["detail"], "rm -rf build");
        assert_eq!(said.body["always"], ANY);
        // Nothing but a title, and the call was never announced: its words are shown.
        let (told, said) = wants(&mut t, "ask-2", json!({ "title": "tidy up" }));
        assert!(told.is_none());
        let words = "It sent only this description:\nClaude wants to: tidy up";
        assert_eq!(said.body["detail"], words);
        // Announced before: what was announced is shown.
        t.hear(
            &AgentEvent::ToolStart {
                id: "call".to_owned(),
                name: "shell".to_owned(),
                args: json!({ "command": "rm -rf dist" }),
            },
            None,
        );
        let (_, said) = wants(&mut t, "ask-3", json!({ "title": "tidy up" }));
        assert_eq!(said.body["detail"], "rm -rf dist");
        // Nothing at all.
        let mut u = Telling::new(t.to.clone(), "j2", std::env::temp_dir(), None);
        let (told, said) = wants(&mut u, "ask-4", json!({ "title": null }));
        assert_eq!(
            (told, said.kind),
            (Some(("ask-4".to_owned(), false)), "note")
        );
    }
}
