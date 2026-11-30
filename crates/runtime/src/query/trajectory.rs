//! A conversation as a ledger of what happened, turn by turn: what was said, each reply, each tool call with its
//! result, and when. For a screen, so credentials are masked. No number is shown that was not recorded.
//!
//! Port of the record projection of `ui-trajectory`.

use vivianne_core::attachment::AttachmentRef;
use vivianne_core::{Message, Role, is_parallel_safe};

use super::extract::kind_of;
use super::filters::Kind as EventKind;
use crate::secrets::mask;

/// The most of one input or output kept to be looked at.
const DETAIL_CHARS: usize = 20_000;
const SUMMARY_CHARS: usize = 160;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    User,
    /// Something the app added for the model.
    Context,
    Assistant,
    Tool,
    /// Where older history was condensed.
    Checkpoint,
}

impl Kind {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::User => "User",
            Self::Context => "Context",
            Self::Assistant => "Assistant",
            Self::Tool => "Tool",
            Self::Checkpoint => "Compacted",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub kind: Kind,
    /// Counted from 1 at each message of the person's; 0 before the first.
    pub turn: u32,
    /// Which model reply of the turn it belongs to, from 1.
    pub step: u32,
    /// The tool's name, else the kind's.
    pub name: String,
    /// One line.
    pub summary: String,
    pub input: String,
    pub output: String,
    /// When it ended, in milliseconds since the Unix epoch.
    pub at: Option<u64>,
    /// How long it took, when that can be told apart from its neighbours. A tool's includes waiting for approval.
    pub took_ms: Option<u64>,
    pub first_token_ms: Option<u64>,
    pub failed: bool,
    /// Called, no result yet, and a run is going.
    pub running: bool,
    pub images: usize,
    pub files: usize,
    /// Everything shown for it, lower case: built once so typing in the search box stays quick.
    searched: String,
}

impl Record {
    fn new(kind: Kind, turn: u32, step: u32, text: &str) -> Self {
        Self {
            kind,
            turn,
            step,
            name: kind.label().to_owned(),
            summary: one_line(text),
            input: String::new(),
            output: String::new(),
            at: None,
            took_ms: None,
            first_token_ms: None,
            failed: false,
            running: false,
            images: 0,
            files: 0,
            searched: String::new(),
        }
    }

    /// Whether `query` (lower case) is in anything shown for it.
    #[must_use]
    pub fn matches(&self, query: &str) -> bool {
        self.searched.contains(query)
    }
}

/// Masked, then cut: a cut must not leave half a credential unrecognised.
fn detail(text: &str) -> String {
    let masked = mask(text.trim());
    match masked.char_indices().nth(DETAIL_CHARS) {
        Some((end, _)) => format!("{}\n… cut here", &masked[..end]),
        None => masked,
    }
}

fn one_line(text: &str) -> String {
    let masked = mask(text.trim());
    let line = masked.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(SUMMARY_CHARS) {
        Some((end, _)) => format!("{}…", &line[..end]),
        None => line,
    }
}

/// The records of `history`, in order. `running`: a run owns this conversation now, so a call with no result is
/// still going rather than lost.
#[must_use]
pub fn records(history: &[Message], running: bool) -> Vec<Record> {
    let mut out = Vec::new();
    let (mut turn, mut step) = (0, 0);
    for (seq, message) in history.iter().enumerate() {
        match (kind_of(message), message.role) {
            // Results are shown with their calls.
            (EventKind::ToolResult, _) => {}
            (EventKind::Context, _) => {
                let mut record = Record::new(Kind::Context, turn, step, &message.text);
                record.input = detail(&message.text);
                record.at = message.at;
                out.push(record);
            }
            (EventKind::Checkpoint, _) => {
                let mut record =
                    Record::new(Kind::Checkpoint, turn, step, "Older history was condensed");
                record.input = detail(&message.text);
                record.at = message.at;
                out.push(record);
            }
            (_, Role::User) => {
                turn += 1;
                step = 0;
                let mut record = Record::new(Kind::User, turn, step, &message.text);
                record.input = detail(&message.text);
                record.at = message.at;
                record.images = message
                    .attachments
                    .iter()
                    .filter(|a| matches!(a, AttachmentRef::Image(_)))
                    .count();
                record.files = message.attachments.len() - record.images;
                out.push(record);
            }
            _ => {
                step += 1;
                let mut record = Record::new(Kind::Assistant, turn, step, &message.text);
                record.output = detail(&message.text);
                record.at = message.at;
                if let Some(timing) = message.timing {
                    record.first_token_ms = Some(timing.first_token_ms);
                    record.took_ms = Some(timing.first_token_ms + timing.decode_ms);
                }
                out.push(record);
                tool_records(history, seq, running, (turn, step), &mut out);
            }
        }
    }
    for record in &mut out {
        record.searched = [&record.name, &record.summary, &record.input, &record.output]
            .map(|text| text.to_lowercase())
            .join("\n");
    }
    out
}

/// The calls the reply at `seq` made, each with its result.
fn tool_records(
    history: &[Message],
    seq: usize,
    running: bool,
    (turn, step): (u32, u32),
    out: &mut Vec<Record>,
) {
    let reply = &history[seq];
    // Results are stamped as they are added, in call order, after a group of overlapping calls has all finished: a
    // call's own time can only be told when it ran alone.
    let mut started = reply.at;
    for (index, call) in reply.tool_calls.iter().enumerate() {
        let result = history[seq + 1..]
            .iter()
            .take_while(|m| m.role != Role::Assistant)
            .find(|m| m.tool_call_id.as_deref() == Some(call.id.as_str()));
        let neighbour = |i: usize| {
            reply
                .tool_calls
                .get(i)
                .is_some_and(|c| is_parallel_safe(&c.name))
        };
        let alone = !is_parallel_safe(&call.name)
            || !(neighbour(index + 1) || index > 0 && neighbour(index - 1));
        let args =
            serde_json::to_string_pretty(&call.args).unwrap_or_else(|_| call.args.to_string());
        let mut record = Record::new(Kind::Tool, turn, step, &call.args.to_string());
        record.name.clone_from(&call.name);
        record.input = detail(&args);
        match result {
            Some(result) => {
                record.output = detail(&result.text);
                record.failed = result.text.starts_with("error: ");
                record.at = result.at;
                if alone {
                    record.took_ms = result
                        .at
                        .zip(started)
                        .and_then(|(end, from)| end.checked_sub(from));
                }
                started = result.at;
            }
            None => record.running = running,
        }
        out.push(record);
    }
}

/// A line of the ledger as folded and searched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    /// A turn's heading, with how many records it holds.
    Turn { turn: u32, records: usize },
    /// Index into the records.
    Record(usize),
}

/// What to list. A folded turn shows its heading alone; `calls` off leaves tool calls out; a `query` shows what
/// matches, folded or not.
#[must_use]
pub fn lines<S: std::hash::BuildHasher>(
    records: &[Record],
    folded: &std::collections::HashSet<u32, S>,
    calls: bool,
    query: &str,
) -> Vec<Line> {
    let query = query.trim().to_lowercase();
    let searching = !query.is_empty();
    let mut out = Vec::new();
    let mut heading = None;
    for (index, record) in records.iter().enumerate() {
        let shown = if searching {
            record.matches(&query)
        } else {
            calls || record.kind != Kind::Tool
        };
        if !shown {
            continue;
        }
        if heading != Some(record.turn) {
            heading = Some(record.turn);
            let count = records.iter().filter(|r| r.turn == record.turn).count();
            out.push(Line::Turn {
                turn: record.turn,
                records: count,
            });
        }
        if searching || !folded.contains(&record.turn) {
            out.push(Line::Record(index));
        }
    }
    out
}

/// Where a record sits on the timing strip, as fractions of the time the records cover.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub record: usize,
    pub start: f32,
    pub width: f32,
    /// The part of `width` spent before the first token.
    pub waited: f32,
}

/// One turn's records whose start and length are both recorded, in real time. A turn at a time: across a whole
/// conversation an idle hour would leave every span a sliver.
#[must_use]
pub fn spans(records: &[Record], turn: u32) -> Vec<Span> {
    let timed: Vec<(usize, u64, u64, u64)> = records
        .iter()
        .enumerate()
        .filter(|(_, r)| r.turn == turn)
        .filter_map(|(i, r)| {
            let (end, took) = r.at.zip(r.took_ms)?;
            Some((
                i,
                end.saturating_sub(took),
                end,
                r.first_token_ms.unwrap_or(0).min(took),
            ))
        })
        .collect();
    let Some(first) = timed.iter().map(|t| t.1).min() else {
        return Vec::new();
    };
    let last = timed.iter().map(|t| t.2).max().unwrap_or(first);
    #[allow(clippy::cast_precision_loss)]
    let total = (last - first).max(1) as f32;
    #[allow(clippy::cast_precision_loss)]
    let part = |ms: u64| ms as f32 / total;
    timed
        .into_iter()
        .map(|(record, start, end, waited)| Span {
            record,
            start: part(start - first),
            width: part(end - start),
            waited: part(waited),
        })
        .collect()
}

#[cfg(test)]
#[path = "trajectory_tests.rs"]
mod tests;
