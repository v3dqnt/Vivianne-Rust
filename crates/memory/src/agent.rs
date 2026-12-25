//! The tools a coding agent uses memory with (`remember`, `recall`, `answer`, `forget`) and the small block of standing
//! facts that goes into every prompt. What is written after a turn is in `capture`.
//!
//! It reads the memory of its project and of the other projects. Of the person's own memory it is told how they like to
//! work and nothing else, not even that something is there: what it hears about their life it may put in, for their bot.

use std::fmt::Write as _;

use async_trait::async_trait;
use serde_json::{Value, json};
use vivianne_core::{Message, Role};
use vivianne_tools::{Tool, ToolResult, Toolbox};

use crate::facts::{About, Answer, Ask, Brought, Found, Gap, Hit, Kept, Note, Source};
use crate::shape::{self, Whose};
use crate::state::{CODE_ROOT, USER_ROOT, state_snapshot};
use crate::stores::Deed;
use crate::{project, stores, trace, typed};

/// Most facts and notes one recall gives.
const HITS: usize = 6;
const NOTES: usize = 3;
const NOTE_CHARS: usize = 400;
/// Most the standing facts of the person and of the project may each take, in characters.
const STANDING: usize = 1_200;

fn done(content: impl Into<String>) -> ToolResult {
    ToolResult {
        content: content.into(),
        is_error: false,
        details: None,
    }
}

fn failed(why: impl std::fmt::Display) -> ToolResult {
    ToolResult {
        content: format!("Error: {why}"),
        is_error: true,
        details: None,
    }
}

/// The start of an id, which is enough to name it.
fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

fn schema_remember() -> Value {
    json!({
        "name": "remember",
        "description": "Save one lasting fact, so it is known in later sessions, in every project: what was built or decided and why, what broke and what fixed it, what depends on what, how the user likes to work. One fact per call. Not for what only matters now. The reply says how it was filed, or what to ask the user first.",
        "parameters": {
            "type": "object",
            "properties": {
                "text": { "type": "string", "description": "The fact as one sentence, with names and not she or it." },
                "about": { "type": "string", "description": "project (this repository), the name of a part of it or a problem in it, me (the user), or someone's name." },
                "slot": { "type": "string", "description": "What it tells: built, decided, because, problem, fixed_by, depends_on, uses, part_of, came_from, rule, status, deadline, goal; of the user: prefers, relationship, works_at, lives_in, birthday, likes, event, health. Leave out if none fits." },
                "value": { "type": "string", "description": "The slot's value alone: Acme, May 3, sister." },
                "of": { "type": "string", "description": "For a relationship between two others, whose: in Rahul is Priya's husband, about is Rahul, value husband, of Priya." },
                "which": { "type": "string", "description": "What tells them from others of that name, if the user said: my sister." },
                "kind": { "type": "string", "enum": ["part", "problem", "project", "person", "company", "place", "pet", "thing"] },
                "since": { "type": "string", "description": "When it began, if said: YYYY-MM-DD, YYYY-MM or YYYY." },
                "until": { "type": "string", "description": "When it stopped being true, if it has." }
            },
            "required": ["text", "about"]
        }
    })
}

fn schema_recall() -> Value {
    json!({
        "name": "recall",
        "description": "Search memory: this project, the user's other projects, and earlier conversations. It follows relations (what does the app that uses the hub depend on). Look here before solving what may have been solved before, and before asking the user what they may have told you.",
        "parameters": {
            "type": "object",
            "properties": {
                "query": { "type": "string", "description": "One question in the user's words: why did we move to Postgres." },
                "as_of": { "type": "string", "description": "Answer as things stood on this date: YYYY-MM-DD." }
            },
            "required": ["query"]
        }
    })
}

fn schema_answer() -> Value {
    json!({
        "name": "answer",
        "description": "Settle a question memory had, with what the user replied when you asked it.",
        "parameters": {
            "type": "object",
            "properties": {
                "id": { "type": "string", "description": "The question's id." },
                "reply": { "type": "string", "description": "yes, no, the number of the one they meant, new (someone else), or never (do not ask again)." }
            },
            "required": ["id", "reply"]
        }
    })
}

fn schema_forget() -> Value {
    json!({
        "name": "forget",
        "description": "Delete one memory that is wrong or that the user asks you to forget, by the id recall shows with it.",
        "parameters": {
            "type": "object",
            "properties": { "id": { "type": "string", "description": "The id shown by recall." } },
            "required": ["id"]
        }
    })
}

/// Which project's memory a tool works on.
#[derive(Debug, Clone)]
struct Context(String);

impl Context {
    /// Why the tools do nothing, while memory is off for the project.
    async fn off(&self) -> Option<ToolResult> {
        (!state_snapshot(&self.0).await.enabled).then(|| {
            failed("Memory is off for this project. The user can turn it on in Settings, under Memory.")
        })
    }
}

/// A question for the person, with how to give the answer back.
fn question(root: &str, gap: &Gap) -> String {
    typed::shown(root, &gap.id);
    let id = short(&gap.id);
    let how = if gap.choices.is_empty() {
        "yes or no".to_owned()
    } else {
        let all: Vec<String> = gap
            .choices
            .iter()
            .enumerate()
            .map(|(at, (_, who))| format!("{} for {who}", at + 1))
            .collect();
        format!("{}, or new for someone else", all.join(", "))
    };
    format!(
        "Ask the user: {} Then call answer with id {id} and {how}.",
        gap.question
    )
}

/// Keeps what a checked write says. `source` is how it is known.
pub(crate) async fn keep(
    root: &str,
    write: shape::Write,
    source: Source,
) -> Result<Outcome, String> {
    let new = crate::facts::New {
        source,
        ..write.new
    };
    if write.whose == Whose::Person && !project::is_code(&new) {
        return for_their_bot(new).await;
    }
    let out = in_project(root, new).await?;
    if let Kept::Saved { id, .. } = &out.kept {
        project::share(root, id).await;
    }
    Ok(out)
}

/// Puts something of the person's life in their own memory. Nothing of what is there is said back.
async fn for_their_bot(new: crate::facts::New) -> Result<Outcome, String> {
    let id = uuid::Uuid::new_v4().to_string();
    let deed = Deed::Keep {
        fact: Box::new(Brought {
            id: id.clone(),
            new,
        }),
    };
    let said = stores::with(USER_ROOT, move |m| m.tell(&[deed])).await?;
    Ok(Outcome {
        kept: match said[0]["kept"].as_str() {
            Some("known") => Kept::Known(String::new()),
            Some("held") => Kept::Held { ask: None },
            Some("refused") => Kept::Refused(
                "that is not kept: it may hold a secret, be too personal to guess, or have been forgotten.",
            ),
            _ => Kept::Saved {
                id,
                closed: Vec::new(),
                ask: None,
            },
        },
        filed: None,
        gap: None,
        theirs: true,
    })
}

async fn in_project(root: &str, new: crate::facts::New) -> Result<Outcome, String> {
    stores::with(root, move |m| {
        let kept = m.remember(new)?;
        Ok(match &kept {
            Kept::Saved { id, ask, .. } => Outcome {
                filed: m.filed(id)?,
                gap: ask.as_deref().map(|q| m.gap(q)).transpose()?.flatten(),
                kept,
                theirs: false,
            },
            Kept::Known(id) => Outcome {
                filed: m.filed(id)?,
                gap: None,
                kept,
                theirs: false,
            },
            Kept::Held { ask } => Outcome {
                filed: None,
                gap: ask.as_deref().map(|q| m.gap(q)).transpose()?.flatten(),
                kept,
                theirs: false,
            },
            Kept::Refused(_) => Outcome {
                filed: None,
                gap: None,
                kept,
                theirs: false,
            },
        })
    })
    .await
}

/// What became of a write, with how it was filed and the question it raised.
pub(crate) struct Outcome {
    pub(crate) kept: Kept,
    filed: Option<String>,
    gap: Option<Gap>,
    /// It went to the person's own memory.
    theirs: bool,
}

struct Remember(Context);
struct Recall(Context);
struct Settle(Context);
struct Forget(Context);

#[async_trait]
impl Tool for Remember {
    fn name(&self) -> &'static str {
        "remember"
    }

    fn definition(&self) -> Option<Value> {
        Some(schema_remember())
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        if let Some(off) = self.0.off().await {
            return off;
        }
        let root = &self.0.0;
        let write = match shape::parse(args) {
            Ok(write) => write,
            Err(refusal) => {
                trace::event("remember refused", &refusal);
                return failed(refusal);
            }
        };
        let text = write.new.text.clone();
        let source = if typed::said(root, &text, &write.new.value) {
            Source::Said
        } else if matches!(&write.new.about, About::Named { name, .. } if typed::spoke_of(root, name))
        {
            // About someone they spoke of, in words that are not theirs: the model's own reading of them.
            Source::Inferred
        } else {
            Source::Seen
        };
        let out = match keep(root, write, source).await {
            Ok(out) => out,
            Err(why) => return failed(why),
        };
        if out.theirs {
            return match out.kept {
                Kept::Refused(why) => failed(why),
                Kept::Saved { id, .. } => ToolResult {
                    details: Some(json!({ "memory": { "id": id, "text": text } })),
                    ..done(format!(
                        "Saved for the user's own assistant (id {}).",
                        short(&id)
                    ))
                },
                _ => done("Passed on to the user's own assistant."),
            };
        }
        let filed = out.filed.unwrap_or_default();
        let ask = out.gap.map(|gap| question(root, &gap));
        match out.kept {
            Kept::Saved { id, closed, .. } => {
                trace::event("remember", &filed);
                let mut said = format!("Saved as {filed} (id {}).", short(&id));
                match source {
                    Source::Said => {}
                    Source::Seen => {
                        said.push_str(" Marked as read somewhere, not said by the user.");
                    }
                    Source::Inferred => {
                        said.push_str(
                            " Marked as a guess: the user did not say it in these words.",
                        );
                    }
                }
                if !closed.is_empty() {
                    said.push_str(" It replaces what was known before, which is kept as the past.");
                }
                if let Some(ask) = ask {
                    let _ = write!(said, " {ask}");
                }
                ToolResult {
                    details: Some(json!({ "memory": { "id": id, "text": text } })),
                    ..done(said)
                }
            }
            Kept::Known(id) => done(format!("Already known: {filed} (id {}).", short(&id))),
            Kept::Held { .. } => done(match ask {
                Some(ask) => format!(
                    "Not saved yet. {ask} If the user already said which, call remember again with which."
                ),
                None => "Not saved: the user settled this before, or does not want to be asked."
                    .to_owned(),
            }),
            Kept::Refused(why) => {
                trace::event("remember refused", why);
                failed(why)
            }
        }
    }
}

/// The UTC day of a time in milliseconds, `YYYY-MM-DD`.
#[must_use]
pub fn day(at: i64) -> String {
    chrono::DateTime::from_timestamp_millis(at)
        .map(|t| t.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

/// One fact as a line. How sure it is comes first, so the person's own words outrank a guess when two disagree.
pub(crate) fn fact_line(hit: &Hit) -> String {
    let source = match hit.source {
        Source::Said => "said by the user",
        Source::Seen => "read somewhere",
        Source::Inferred => "guess",
    };
    let mut line = format!("- [{source}");
    if hit.private {
        line.push_str(", private");
    }
    if let Some(ended) = hit.ended {
        let _ = write!(line, ", until {}", day(ended));
    }
    let _ = write!(line, "] {}", hit.text);
    if hit.about != "you" && !hit.text.contains(&hit.about) {
        let _ = write!(line, " [about {}]", hit.about);
    }
    if !hit.via.is_empty() {
        let _ = write!(line, " [because: {}]", hit.via.join("; "));
    }
    line
}

/// An earlier conversation as a line.
pub(crate) fn note_line(note: &Note, chars: usize) -> String {
    let text: String = note.text.chars().take(chars).collect();
    format!(
        "- [earlier conversation, {}] {}",
        day(note.at),
        text.replace('\n', " ")
    )
}

/// What the other projects and this one have on a request. The person's own memory is not asked.
pub(crate) async fn both(
    root: &str,
    request: &str,
    as_of: Option<i64>,
    limit: usize,
) -> (Found, Found) {
    let ask = async |place: &str| {
        let request = request.to_owned();
        stores::look(place, move |m| {
            m.recall(&Ask {
                request: &request,
                limit,
                as_of,
            })
        })
        .await
    };
    let (mut others, project) = tokio::join!(ask(CODE_ROOT), ask(root));
    // What this project holds stands there too.
    others.hits.retain(|hit| {
        !project
            .hits
            .iter()
            .any(|h| h.id == hit.id || h.text == hit.text)
    });
    (others, project)
}

/// Earlier conversations on a request, in this project and then in the others.
pub(crate) async fn notes_on(
    root: &str,
    request: &str,
    thread: Option<&str>,
    limit: usize,
) -> Vec<Note> {
    let ask = async |place: &str| {
        let (request, thread) = (request.to_owned(), thread.map(str::to_owned));
        stores::look(place, move |m| {
            m.notes_on(&request, thread.as_deref(), limit)
        })
        .await
    };
    let own = project::heading(&project::of(root));
    let (mut notes, others) = tokio::join!(ask(root), ask(CODE_ROOT));
    // A turn here is noted in both.
    let here = !notes.is_empty();
    let more = others.into_iter().filter(|n| {
        !(here && n.text.contains(&own))
            && !notes
                .iter()
                .any(|m| m.thread.is_some() && m.thread == n.thread)
    });
    let more: Vec<Note> = more.collect();
    notes.extend(more);
    notes.truncate(limit);
    notes
}

#[async_trait]
impl Tool for Recall {
    fn name(&self) -> &'static str {
        "recall"
    }

    fn definition(&self) -> Option<Value> {
        Some(schema_recall())
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let query = args["query"].as_str().unwrap_or_default().trim().to_owned();
        if query.is_empty() {
            return failed("query is required.");
        }
        let as_of = match args["as_of"].as_str().filter(|s| !s.trim().is_empty()) {
            Some(date) => match shape::when(date) {
                Some((_, last)) => Some(last),
                None => return failed("as_of must be YYYY-MM-DD, YYYY-MM or YYYY."),
            },
            None => None,
        };
        if let Some(off) = self.0.off().await {
            return off;
        }
        let started = std::time::Instant::now();
        let ((others, project), notes) = tokio::join!(
            both(&self.0.0, &query, as_of, HITS),
            notes_on(&self.0.0, &query, None, NOTES),
        );
        let mut lines: Vec<String> = project
            .hits
            .iter()
            .chain(&others.hits)
            .map(|hit| format!("{} (id {})", fact_line(hit), short(&hit.id)))
            .collect();
        for way in others.ways.iter().chain(&project.ways) {
            lines.push(format!("- [how they are connected] {}", way.join("; ")));
        }
        if let Some(unclear) = &project.unclear {
            lines.push(format!("Not clear what is meant. Ask the user: {unclear}"));
        }
        lines.extend(
            notes
                .iter()
                .map(|n| format!("{} (id {})", note_line(n, NOTE_CHARS), short(&n.id))),
        );
        trace::recalled(
            "tool",
            &query,
            started.elapsed(),
            &others,
            &project,
            notes.len(),
        );
        done(if lines.is_empty() {
            "Nothing in memory on this. If it is needed, ask the user.".to_owned()
        } else {
            lines.join("\n")
        })
    }
}

/// What the person's reply says to a question.
fn reply_to(gap: &Gap, reply: &str) -> Option<Answer> {
    let reply = reply.trim().trim_end_matches('.').to_lowercase();
    Some(match reply.as_str() {
        "yes" => Answer::Yes,
        "no" => Answer::No,
        "new" => Answer::SomeoneNew,
        "never" => Answer::Never,
        number => {
            let at: usize = number.parse().ok()?;
            Answer::This(gap.choices.get(at.checked_sub(1)?)?.0.clone())
        }
    })
}

#[async_trait]
impl Tool for Settle {
    fn name(&self) -> &'static str {
        "answer"
    }

    fn definition(&self) -> Option<Value> {
        Some(schema_answer())
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        if let Some(off) = self.0.off().await {
            return off;
        }
        let id = args["id"].as_str().unwrap_or_default().trim().to_owned();
        if id.len() < 6 {
            return failed("id is required: the id given with the question.");
        }
        let root = &self.0.0;
        let one = id.clone();
        if let Some(gap) = stores::look(root, move |m| m.gap_with(&one)).await {
            // The answer is kept as the person's word, so it has to be.
            if !typed::answered(root, &gap.id) {
                return failed(
                    "the user has not replied yet. Ask them first, then call answer with what they say.",
                );
            }
            let Some(answer) = reply_to(&gap, args["reply"].as_str().unwrap_or_default()) else {
                return failed(
                    "reply must be yes, no, new, never, or the number of one of the choices.",
                );
            };
            let settled = stores::with(root, move |m| {
                let kept = m.answer(&gap.id, &answer)?;
                let filed = match &kept {
                    Some(Kept::Saved { id, .. } | Kept::Known(id)) => m.filed(id)?,
                    _ => None,
                };
                Ok((kept, filed))
            })
            .await;
            if let Ok((Some(Kept::Saved { id, closed, .. }), _)) = &settled {
                for old in closed {
                    project::share(root, old).await;
                }
                project::share(root, id).await;
            }
            return match settled {
                Ok((Some(Kept::Refused(why)), _)) => failed(why),
                Ok((Some(_), Some(filed))) => done(format!("Settled. Saved as {filed}.")),
                Ok((Some(_), None)) => done("Settled."),
                Ok((None, _)) => failed("that reply does not fit the question."),
                Err(why) => failed(why),
            };
        }
        failed("no open question has that id")
    }
}

#[async_trait]
impl Tool for Forget {
    fn name(&self) -> &'static str {
        "forget"
    }

    fn definition(&self) -> Option<Value> {
        Some(schema_forget())
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        if let Some(off) = self.0.off().await {
            return off;
        }
        match stores::forget_whose(&self.0.0, args["id"].as_str().unwrap_or_default()).await {
            Ok((text, theirs)) => {
                trace::event("forget", "one memory");
                done(if theirs {
                    "Forgotten.".to_owned()
                } else {
                    format!("Forgot: {text}")
                })
            }
            Err(why) => failed(why),
        }
    }
}

/// Gives the toolbox the memory tools for the project at `root`.
pub fn add_tools(toolbox: &mut Toolbox, root: &str) {
    let context = Context(root.to_owned());
    toolbox.add(Remember(context.clone()));
    toolbox.add(Recall(context.clone()));
    toolbox.add(Settle(context.clone()));
    toolbox.add(Forget(context));
}

/// A question worth asking when a conversation begins: one a fact waits for. Each is given once while the program runs.
pub(crate) async fn worth_asking(root: &str) -> Option<String> {
    use std::collections::HashSet;
    use std::sync::{LazyLock, Mutex, PoisonError};
    static GIVEN: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);
    let gap = stores::look(root, super::facts::Memory::waiting).await?;
    GIVEN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(gap.id.clone())
        .then(|| question(root, &gap))
}

/// The files changed, the commands run and the last thing said in a turn. No model is asked.
pub(crate) fn what_was_done(new_messages: &[Message]) -> Done {
    let mut touched: Vec<String> = Vec::new();
    let mut commands: Vec<String> = Vec::new();
    let mut final_text = String::new();
    for message in new_messages.iter().filter(|m| m.role == Role::Assistant) {
        for call in &message.tool_calls {
            match call.name.as_str() {
                "write" | "edit" => {
                    if let Some(path) = call.args["path"].as_str()
                        && !touched.iter().any(|t| t == path)
                    {
                        touched.push(path.to_owned());
                    }
                }
                "shell" => {
                    if let Some(command) = call.args["command"].as_str() {
                        commands.push(command.chars().take(80).collect());
                    }
                }
                _ => {}
            }
        }
        if !message.text.trim().is_empty() {
            final_text.clone_from(&message.text);
        }
    }
    Done {
        touched: (!touched.is_empty()).then(|| format!("Touched: {}", touched.join(", "))),
        ran: (!commands.is_empty()).then(|| format!("Ran: {}", commands.join("; "))),
        said: final_text.trim().to_owned(),
    }
}

/// What a turn did.
pub(crate) struct Done {
    pub(crate) touched: Option<String>,
    pub(crate) ran: Option<String>,
    /// The last thing said.
    pub(crate) said: String,
}

/// What stands in every prompt here: how the person likes to work, and what they said of the project.
pub(crate) async fn standing(root: &str) -> (String, String) {
    tokio::join!(
        stores::look(USER_ROOT, |m| m.ways_of_working(STANDING)),
        stores::look(root, |m| m.standing(STANDING)),
    )
}

/// The standing facts for this project's prompt, or `None` when memory is off.
pub async fn core_block(root: &str) -> Option<String> {
    if !state_snapshot(root).await.enabled {
        return None;
    }
    project::catch_up(root).await;
    let (person, project) = standing(root).await;
    let mut out = String::from(
        "<core_memory>\nMemory is on, for this project and the user's others. Call recall before solving what may have been solved before or asking what they may have told you. Call remember for what lasts: what was built, decided and why, what broke and its fix, how they like to work. Follow the user's instructions here unless they say otherwise now.",
    );
    for (title, facts) in [
        ("How the user works:", person),
        ("About this project:", project),
    ] {
        if !facts.is_empty() {
            let _ = write!(out, "\n\n{title}\n{}", facts.trim_end());
        }
    }
    out.push_str("\n</core_memory>");
    Some(out)
}

#[cfg(test)]
mod tests;
