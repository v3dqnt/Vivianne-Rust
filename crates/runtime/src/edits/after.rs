//! What the agent ran after its last edit of a turn, as facts: which calls, in order, and whether each failed. It
//! never says anything was "verified": a listing command and a test run look the same here, so the person judges.

use serde_json::Value;
use vivianne_core::Message;

use super::record::origin_of;
use super::store::Origin;
use super::timeline::Moment;

/// The tools whose successful call changes files.
const EDITS: [&str; 3] = ["write", "edit", "lsp_edit"];
/// The longest summary line.
const SUMMARY_MOST: usize = 120;
/// Arguments that name a file, in the order they are looked for.
const FILE_ARGUMENTS: [&str; 3] = ["path", "file_path", "filePath"];

/// One tool call made after the turn's last edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RanAfter {
    pub tool: String,
    /// One line: a command for `shell`, else the file the call named (empty when it named none).
    pub summary: String,
    /// What the loop recorded for the result; a call with no result is not marked failed.
    pub failed: bool,
}

/// What a turn did after it edited.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AfterEdits {
    /// Whether the turn made an edit that did not fail. When false, `ran` is empty and there is nothing to say.
    pub edited: bool,
    /// Every call after the last such edit, in order. Empty with `edited` set means nothing was run.
    pub ran: Vec<RanAfter>,
}

fn summary(tool: &str, args: &Value) -> String {
    let text = if tool == "shell" {
        args.get("command").and_then(Value::as_str)
    } else {
        FILE_ARGUMENTS
            .iter()
            .find_map(|key| args.get(*key)?.as_str())
    };
    let masked = crate::secrets::mask(text.unwrap_or_default());
    let line = masked
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    if line.chars().count() > SUMMARY_MOST {
        let kept: String = line.chars().take(SUMMARY_MOST - 1).collect();
        format!("{kept}…")
    } else {
        line.to_owned()
    }
}

/// The tool calls made after the last successful `write`, `edit` or `lsp_edit` among `turn`, the messages of one
/// turn. A call whose result failed is not an edit, so it does not move the point the list starts from. Calls made
/// by subagents are not in these messages; the `task` call that started them is.
#[must_use]
pub fn after_last_edit(turn: &[Message]) -> AfterEdits {
    let calls: Vec<(&str, &Value, bool)> = turn
        .iter()
        .flat_map(|message| &message.tool_calls)
        .map(|call| {
            let failed = turn
                .iter()
                .find(|m| m.tool_call_id.as_deref() == Some(call.id.as_str()))
                .is_some_and(Message::failed);
            (call.name.as_str(), &call.args, failed)
        })
        .collect();
    let Some(last) = calls
        .iter()
        .rposition(|(tool, _, failed)| EDITS.contains(tool) && !failed)
    else {
        return AfterEdits {
            edited: false,
            ran: Vec::new(),
        };
    };
    let ran = calls[last + 1..]
        .iter()
        .map(|(tool, args, failed)| RanAfter {
            tool: (*tool).to_owned(),
            summary: summary(tool, args),
            failed: *failed,
        })
        .collect();
    AfterEdits { edited: true, ran }
}

/// The messages of turn `turn` (counted from 1 at each message the person typed, as the history's origins are):
/// from its typed message up to the next one.
fn messages_of(history: &[Message], turn: u64) -> Option<(usize, &[Message])> {
    let typed: Vec<usize> = history
        .iter()
        .enumerate()
        .filter(|(_, m)| m.is_typed())
        .map(|(i, _)| i)
        .collect();
    let start = *typed.get(usize::try_from(turn.checked_sub(1)?).ok()?)?;
    let end = typed
        .get(usize::try_from(turn).ok()?)
        .copied()
        .unwrap_or(history.len());
    Some((start, &history[start..end]))
}

/// [`after_last_edit`] for the turn `origin` names within a thread's `history`. `None` when the history has no such
/// turn, or its message is not the one the origin kept (the history was condensed or cut since, so counting turns
/// would point at another one).
#[must_use]
pub fn after_edits_in(history: &[Message], origin: &Origin) -> Option<AfterEdits> {
    let (start, turn) = messages_of(history, origin.turn?)?;
    if origin_of(None, &history[..=start]).prompt != origin.prompt {
        return None;
    }
    Some(after_last_edit(turn))
}

/// What ran after the edits of a moment: reads the moment's thread from the saved threads. `None` when the moment
/// has no thread or turn (a change made outside), the thread is not saved any more, or the turn cannot be found
/// as the moment saw it. Blocks.
#[must_use]
pub fn after_edits_of(moment: &Moment) -> Option<AfterEdits> {
    let thread = crate::store::load(moment.origin.thread.as_deref()?)?;
    after_edits_in(&thread.history, &moment.origin)
}

#[cfg(test)]
#[path = "after_tests.rs"]
mod tests;
