//! The Trace page: one conversation as a ledger of turns, replies and tool calls, a strip of when each happened, and
//! the record picked. What a record is comes from `vivianne_runtime::query::trajectory`, which masks credentials.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use vivianne_runtime::query::Query;
use vivianne_runtime::query::trajectory::{self, Kind, Line, Record};

use crate::text::plural;

/// The conversation file as last read: when it changed, and whether a run owned it.
pub type Stamp = (SystemTime, bool);

/// A time span as a person reads it.
#[must_use]
pub fn duration(ms: u64) -> String {
    match ms {
        0..1_000 => format!("{ms} ms"),
        1_000..60_000 => format!("{}.{} s", ms / 1_000, ms % 1_000 / 100),
        _ => format!("{}m {}s", ms / 60_000, ms % 60_000 / 1_000),
    }
}

fn clock(ms: u64) -> Option<String> {
    let at = DateTime::from_timestamp_millis(i64::try_from(ms).ok()?)?;
    Some(at.with_timezone(&Local).format("%H:%M:%S").to_string())
}

/// Reads the conversation if its file changed since `seen`. `None`: nothing changed.
#[allow(clippy::type_complexity)]
#[must_use]
pub fn read(
    query: &Query,
    thread: &str,
    running: bool,
    seen: Option<Stamp>,
) -> Option<(Option<Stamp>, Result<Vec<Record>, String>)> {
    let Some(changed) = vivianne_runtime::log::saved_file(query.dir(), thread)
        .and_then(|file| std::fs::metadata(file).and_then(|m| m.modified()).ok())
    else {
        // Never saved: an empty trace, not a failure.
        return Some((None, Ok(Vec::new())));
    };
    if seen == Some((changed, running)) {
        return None;
    }
    let records = query
        .read_thread(thread)
        .map(|saved| trajectory::records(&saved.history, running))
        .map_err(|error| error.to_string());
    Some((Some((changed, running)), records))
}

/// What stands at the end of a record's line.
#[must_use]
pub fn outcome(record: &Record) -> String {
    if record.failed {
        "failed".to_owned()
    } else if record.running {
        "running".to_owned()
    } else {
        record.took_ms.map(duration).unwrap_or_default()
    }
}

/// What the inspector says about a record above its input and output.
#[must_use]
pub fn facts(record: &Record) -> Vec<String> {
    let mut facts = vec![format!(
        "{} · turn {}, step {}",
        record.kind.label(),
        record.turn,
        record.step
    )];
    facts.extend(record.at.and_then(clock).map(|at| format!("at {at}")));
    facts.extend(record.took_ms.map(|ms| {
        let waits = if record.kind == Kind::Tool {
            " (with any wait for you)"
        } else {
            ""
        };
        format!("took {}{waits}", duration(ms))
    }));
    facts.extend(
        record
            .first_token_ms
            .map(|ms| format!("first token after {}", duration(ms))),
    );
    if record.images > 0 {
        facts.push(plural(record.images as u64, "image", "images"));
    }
    if record.files > 0 {
        facts.push(plural(record.files as u64, "file", "files"));
    }
    if record.failed {
        facts.push("failed".to_owned());
    } else if record.running {
        facts.push("still running".to_owned());
    }
    facts
}

/// The heading of a turn.
#[must_use]
pub fn turn_title(turn: u32) -> String {
    if turn == 0 {
        "Before the first message".to_owned()
    } else {
        format!("Turn {turn}")
    }
}

fn kind(kind: Kind) -> &'static str {
    match kind {
        Kind::User => "user",
        Kind::Context => "context",
        Kind::Assistant => "assistant",
        Kind::Tool => "tool",
        Kind::Checkpoint => "checkpoint",
    }
}

/// What the person has chosen on the page.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ask {
    pub folded: HashSet<u32>,
    /// Whether tool calls are listed.
    pub calls: bool,
    pub search: String,
    pub selected: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "row", rename_all = "camelCase")]
pub enum Row {
    Turn {
        turn: u32,
        title: String,
        records: usize,
        folded: bool,
    },
    Record {
        index: usize,
        kind: &'static str,
        name: String,
        summary: String,
        outcome: String,
        failed: bool,
    },
}

/// One bar of the strip, in fractions of the time its turn covers.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bar {
    pub record: usize,
    pub kind: &'static str,
    pub failed: bool,
    pub start: f32,
    pub width: f32,
    /// The part of the bar spent before the first token, from 0 to 1.
    pub waited: f32,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub rows: Vec<Row>,
    /// Every turn there is, to fold them all.
    pub turns: Vec<u32>,
    /// The turn the strip shows: the picked record's, else the newest.
    pub strip_turn: u32,
    pub bars: Vec<Bar>,
    pub records: usize,
    /// Why the conversation could not be read.
    pub problem: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Detail {
    pub name: String,
    pub facts: Vec<String>,
    pub input: String,
    pub output: String,
}

#[derive(Default)]
struct State {
    records: Arc<Vec<Record>>,
    seen: Option<Stamp>,
    problem: Option<String>,
}

pub struct Trace {
    query: Arc<Query>,
    thread: String,
    state: Mutex<State>,
}

impl std::fmt::Debug for Trace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Trace")
            .field("thread", &self.thread)
            .finish_non_exhaustive()
    }
}

impl Trace {
    /// The trace of a saved conversation of this computer.
    pub fn open(thread: &str) -> Result<Self, String> {
        Ok(Self::of(
            Query::standard().map_err(|error| error.to_string())?,
            thread,
        ))
    }

    #[must_use]
    pub fn of(query: Query, thread: &str) -> Self {
        Self {
            query: Arc::new(query),
            thread: thread.to_owned(),
            state: Mutex::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reads the conversation if it changed. `true` when the page should be drawn again.
    pub async fn refresh(&self, running: bool) -> bool {
        let (query, thread, seen) = (self.query.clone(), self.thread.clone(), self.state().seen);
        let Ok(Some((stamp, found))) =
            tokio::task::spawn_blocking(move || read(&query, &thread, running, seen)).await
        else {
            return false;
        };
        let mut state = self.state();
        state.seen = stamp;
        match found {
            Ok(records) => {
                let changed = state.problem.take().is_some() || *state.records != records;
                state.records = Arc::new(records);
                changed
            }
            Err(why) => {
                let changed = state.problem.as_ref() != Some(&why);
                state.problem = Some(why);
                changed
            }
        }
    }

    #[must_use]
    pub fn view(&self, ask: &Ask) -> View {
        let (records, problem) = {
            let state = self.state();
            (state.records.clone(), state.problem.clone())
        };
        let strip_turn = ask
            .selected
            .and_then(|i| records.get(i))
            .or_else(|| records.last())
            .map_or(0, |r| r.turn);
        let rows = trajectory::lines(&records, &ask.folded, ask.calls, &ask.search)
            .into_iter()
            .filter_map(|line| match line {
                Line::Turn { turn, records } => Some(Row::Turn {
                    turn,
                    title: turn_title(turn),
                    records,
                    folded: ask.folded.contains(&turn),
                }),
                Line::Record(index) => records.get(index).map(|record| Row::Record {
                    index,
                    kind: kind(record.kind),
                    name: record.name.clone(),
                    summary: record.summary.clone(),
                    outcome: outcome(record),
                    failed: record.failed,
                }),
            })
            .collect();
        let bars = trajectory::spans(&records, strip_turn)
            .into_iter()
            .filter_map(|span| {
                records.get(span.record).map(|record| Bar {
                    record: span.record,
                    kind: kind(record.kind),
                    failed: record.failed,
                    start: span.start,
                    width: span.width,
                    waited: if span.width > 0.0 {
                        span.waited / span.width
                    } else {
                        0.0
                    },
                    label: format!(
                        "{} {}",
                        record.name,
                        record.took_ms.map(duration).unwrap_or_default()
                    ),
                })
            })
            .collect();
        let mut turns: Vec<u32> = records.iter().map(|r| r.turn).collect();
        turns.dedup();
        View {
            rows,
            turns,
            strip_turn,
            bars,
            records: records.len(),
            problem,
        }
    }

    /// The record picked, for the inspector.
    #[must_use]
    pub fn detail(&self, index: usize) -> Option<Detail> {
        self.state().records.get(index).map(|record| Detail {
            name: record.name.clone(),
            facts: facts(record),
            input: record.input.clone(),
            output: record.output.clone(),
        })
    }
}

#[cfg(test)]
#[path = "trace_tests.rs"]
mod tests;
