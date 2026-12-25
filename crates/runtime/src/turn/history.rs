//! Keeps the conversation fit to send: every tool call answered, every answer attached to a call, and old bulky
//! tool output shrunk. Pure functions on the message list.

use std::collections::HashMap;

use vivianne_core::{Message, Role};

use crate::context::message_tokens;

/// What a call that has no recorded result is answered with, so the provider accepts the history.
const UNKNOWN_RESULT: &str = "error: no result was recorded for this call (the run was interrupted); its outcome is unknown, so check before assuming it did or did not happen";

const MASK_MARKER: &str = "[Earlier output elided";

/// Every tool call in the history, in order, with its arguments and whether it worked (it has a result that is not an
/// error). A call with no recorded result did not work as far as anyone can tell.
#[must_use]
pub fn calls_with_outcomes(history: &[Message]) -> Vec<(String, serde_json::Value, bool)> {
    let results: HashMap<&str, bool> = history
        .iter()
        .filter(|m| m.role == Role::Tool)
        .filter_map(|m| Some((m.tool_call_id.as_deref()?, !m.failed())))
        .collect();
    history
        .iter()
        .filter(|m| m.role == Role::Assistant)
        .flat_map(|m| m.tool_calls.iter())
        .map(|call| {
            (
                call.name.clone(),
                call.args.clone(),
                results.get(call.id.as_str()).copied().unwrap_or(false),
            )
        })
        .collect()
}

/// Makes the history acceptable to a provider: each assistant message's calls are answered right after it (a
/// missing result becomes an error saying the outcome is unknown), and a result with no call is dropped. A run
/// that was cut off (the app closed, a crash) leaves such holes, and a provider refuses the whole history for them.
pub fn repair(history: &mut Vec<Message>) {
    let mut out = Vec::with_capacity(history.len());
    let mut messages = std::mem::take(history).into_iter().peekable();
    while let Some(message) = messages.next() {
        match message.role {
            Role::Tool => {} // an orphan: its call was not directly before it
            Role::Assistant if !message.tool_calls.is_empty() => {
                let mut answers = HashMap::new();
                while let Some(next) = messages.next_if(|m| m.role == Role::Tool) {
                    if let Some(id) = next.tool_call_id.clone() {
                        answers.entry(id).or_insert(next);
                    }
                }
                let calls = message.tool_calls.clone();
                out.push(message);
                for call in calls {
                    out.push(
                        answers
                            .remove(&call.id)
                            .unwrap_or_else(|| Message::tool_result(&call.id, UNKNOWN_RESULT)),
                    );
                }
            }
            _ => out.push(message),
        }
    }
    *history = out;
}

/// Shrinks old, large tool results to a note saying what they were (a failure keeps its error lines). Does
/// nothing until enough has built up to be worth one cache rewrite. `true` if it changed anything.
pub fn mask_old_results(history: &mut [Message]) -> bool {
    // The desktop's snapshots are replaced as soon as a newer one exists, not when enough has piled up.
    let snapshots = mask_stale_snapshots(history);
    mask_by_size(history) || snapshots
}

/// The name of the tool that the call `id` made.
fn name_of(before: &[Message], id: Option<&str>) -> Option<String> {
    before
        .iter()
        .rev()
        .flat_map(|m| m.tool_calls.iter())
        .find(|c| Some(c.id.as_str()) == id)
        .map(|c| c.name.clone())
}

/// The tools whose result is the state of a screen or page at one moment.
const SNAPSHOT_TOOLS: [&str; 2] = [
    "mcp__computer__desktop_snapshot",
    "mcp__browser__agent_browser_snapshot",
];

/// A snapshot of an app is the state of its screen at one moment: once the agent has taken a newer one, an older one
/// only costs context (and is a picture of what was private). Every snapshot but the newest becomes a note.
fn mask_stale_snapshots(history: &mut [Message]) -> bool {
    let snapshots: Vec<usize> = (0..history.len())
        .filter(|&i| {
            history[i].role == Role::Tool
                && name_of(&history[..i], history[i].tool_call_id.as_deref())
                    .is_some_and(|n| SNAPSHOT_TOOLS.contains(&n.as_str()))
        })
        .collect();
    let mut changed = false;
    for &i in snapshots.iter().rev().skip(1) {
        if history[i].text.starts_with(MASK_MARKER) || history[i].text.chars().count() < 300 {
            continue;
        }
        history[i].text = format!(
            "{MASK_MARKER} to save context: a snapshot of an app, replaced by a newer one.]"
        );
        changed = true;
    }
    changed
}

#[allow(clippy::format_push_string)]
fn mask_by_size(history: &mut [Message]) -> bool {
    // The newest results kept in full; shorter ones stay too (cheap, often the whole point: "tests passed"); and the
    // rest are shrunk in one batch once enough has built up, since each change to an old message restarts the cache.
    let numbers = vivianne_lab::harness().masking;
    let results: Vec<usize> = (0..history.len())
        .filter(|&i| history[i].role == Role::Tool)
        .collect();
    let Some(old) = results
        .len()
        .checked_sub(numbers.keep_recent)
        .map(|n| &results[..n])
    else {
        return false;
    };
    let eligible: Vec<usize> = old
        .iter()
        .copied()
        .filter(|&i| {
            !history[i].text.starts_with(MASK_MARKER)
                && history[i].text.chars().count() > numbers.min_chars
        })
        .collect();
    let pending: usize = eligible.iter().map(|&i| history[i].text.len()).sum();
    if pending < numbers.batch_chars {
        return false;
    }
    for i in eligible {
        let what = call_of(&history[..i], history[i].tool_call_id.as_deref())
            .unwrap_or_else(|| "a tool call".to_owned());
        let mut note = format!(
            "{MASK_MARKER} to save context: {what} ({} KB). Run it again if you need it.]",
            history[i].text.len() / 1024 + 1
        );
        if let Some(id) = saved_id(&history[i].text) {
            note.push_str(&format!(
                "\nThe whole result is still saved: read_tool_result with id {id}."
            ));
        }
        if history[i].failed() {
            note.push_str("\nIt failed:\n");
            note.push_str(&error_lines(&history[i].text));
        }
        history[i].text = note;
    }
    true
}

/// What stands in a saved thread for what the desktop showed.
pub const DESKTOP_NOT_KEPT: &str = "[what the desktop showed here is not kept]";

/// The history as it may be kept: what the desktop tools returned (what an app showed, which windows were open, the
/// clipboard) is replaced by a note. It was private to the moment; saving it would put it on disk, in memory and in
/// anything that reads threads.
#[must_use]
pub fn without_desktop_content(history: &[Message]) -> Vec<Message> {
    history
        .iter()
        .enumerate()
        .map(|(i, m)| {
            if crate::seen::is_seen(m) {
                return Message {
                    text: DESKTOP_NOT_KEPT.to_owned(),
                    attachments: Vec::new(),
                    ..m.clone()
                };
            }
            let private = m.role == Role::Tool
                && name_of(&history[..i], m.tool_call_id.as_deref())
                    .is_some_and(|n| vivianne_core::returns_desktop_content(&n));
            if private {
                Message {
                    text: DESKTOP_NOT_KEPT.to_owned(),
                    ..m.clone()
                }
            } else {
                m.clone()
            }
        })
        .collect()
}

/// The messages a run added after `request`. Condensing during a run moves every position, so the request itself is
/// looked for; if it was condensed away too, everything left came after it.
#[must_use]
pub fn since_request<'a>(history: &'a [Message], request: &str) -> &'a [Message] {
    let typed = |m: &Message| m.role == Role::User && m.is_typed();
    history
        .iter()
        .rposition(|m| typed(m) && m.text == request)
        .or_else(|| history.iter().rposition(typed))
        .map_or(history, |at| &history[at + 1..])
}

/// `name arg` for the call that `id` answers, e.g. `read src/main.rs`.
fn call_of(before: &[Message], id: Option<&str>) -> Option<String> {
    let call = before
        .iter()
        .rev()
        .flat_map(|m| m.tool_calls.iter())
        .find(|c| Some(c.id.as_str()) == id)?;
    let arg = ["path", "command", "pattern", "query"]
        .iter()
        .find_map(|k| call.args[k].as_str())?;
    Some(format!(
        "{} {}",
        call.name,
        arg.chars().take(120).collect::<String>()
    ))
}

/// The id of the stored copy a too-large result was cut down to, from the note the tools put at its end.
fn saved_id(text: &str) -> Option<&str> {
    let after = text.rsplit_once("saved as tool result ")?.1;
    let id = after.split(';').next()?;
    (!id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
    .then_some(id)
}

/// The lines of a failure that say what failed: the first few and the last few, under about 800 characters.
fn error_lines(text: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let picked = if lines.len() <= 10 {
        lines
    } else {
        [&lines[..5], &["…"], &lines[lines.len() - 4..]].concat()
    };
    picked.join("\n").chars().take(800).collect()
}

/// Whether the history may be cut before message `at` without separating a call from its result.
fn is_balanced_cut(history: &[Message], at: usize) -> bool {
    let mut open = 0usize;
    for message in &history[..at] {
        match message.role {
            Role::Assistant => open += message.tool_calls.len(),
            Role::Tool => open = open.saturating_sub(1),
            _ => {}
        }
    }
    open == 0 && history.get(at).is_some_and(|m| m.role != Role::Tool)
}

/// Where to cut so about `keep_tokens` of the newest conversation survive: the balanced cut nearest the point
/// where that many tokens are kept, preferring to keep more. 0 when there is too little to be worth condensing.
#[must_use]
pub fn pick_cut(history: &[Message], keep_tokens: u32, min_messages: usize) -> usize {
    if history.len() < min_messages {
        return 0;
    }
    let mut kept = 0u32;
    let mut target = 0;
    for (i, message) in history.iter().enumerate().rev() {
        kept = kept.saturating_add(message_tokens(message));
        if kept > keep_tokens {
            target = i;
            break;
        }
    }
    if target == 0 {
        return 0;
    }
    let ok = |i: usize| i >= 1 && is_balanced_cut(history, i);
    let before = (1..=target).rev().find(|&i| ok(i));
    let after = (target..history.len()).find(|&i| ok(i));
    match (before, after) {
        (Some(b), Some(a)) => {
            if target - b <= a - target {
                b
            } else {
                a
            }
        }
        (b, a) => b.or(a).unwrap_or(0),
    }
}

#[cfg(test)]
mod outcome_tests {
    use serde_json::json;
    use vivianne_core::{Message, Role, ToolCall};

    use super::calls_with_outcomes;

    #[test]
    fn each_call_comes_back_with_whether_it_worked() {
        let call = |id: &str, name: &str| ToolCall {
            id: id.into(),
            name: name.into(),
            args: json!({ "path": id }),
        };
        let history = vec![
            Message::new(Role::User, "go"),
            Message::assistant(
                String::new(),
                vec![call("a", "x"), call("b", "y"), call("c", "z")],
            ),
            Message::tool_result("a", "fine".to_owned()),
            Message::tool_result("b", "error: no".to_owned()),
        ];
        let got = calls_with_outcomes(&history);
        assert_eq!(
            got.iter()
                .map(|(n, _, ok)| (n.as_str(), *ok))
                .collect::<Vec<_>>(),
            [("x", true), ("y", false), ("z", false)]
        );
        assert_eq!(got[0].1["path"], "a");
        assert!(calls_with_outcomes(&[]).is_empty());
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use vivianne_core::ToolCall;

    use super::*;

    #[test]
    fn a_runs_messages_are_found_even_after_the_conversation_got_shorter() {
        let history = vec![
            Message::new(Role::User, "<compacted_history>"),
            Message::new(Role::User, "fix it"),
            Message::context("hidden", vivianne_core::context::ContextSource::Memory),
            Message::assistant("done", vec![]),
        ];
        assert_eq!(since_request(&history, "fix it").len(), 2);
        // The request is gone: the last thing typed, else everything.
        assert_eq!(since_request(&history, "something else").len(), 2);
        assert_eq!(since_request(&history[3..], "fix it").len(), 1);
    }

    fn call(id: &str) -> ToolCall {
        ToolCall {
            id: id.into(),
            name: "read".into(),
            args: json!({"path": "a.rs"}),
        }
    }

    fn big(id: &str, n: usize) -> [Message; 2] {
        [
            Message::assistant("", vec![call(id)]),
            Message::tool_result(id, "x".repeat(n)),
        ]
    }

    #[test]
    fn repair_answers_missing_results_and_drops_orphans() {
        let mut history = vec![
            Message::new(Role::User, "go"),
            Message::assistant("", vec![call("a"), call("b")]),
            Message::tool_result("b", "got b"),
            Message::tool_result("zzz", "an orphan"),
            Message::new(Role::User, "next"),
        ];
        repair(&mut history);
        let shape: Vec<_> = history
            .iter()
            .map(|m| (m.tool_call_id.as_deref(), m.text.as_str()))
            .collect();
        assert_eq!(shape.len(), 5);
        assert_eq!(
            (shape[2].0, shape[3].0),
            (Some("a"), Some("b")),
            "answers follow the call, in its order"
        );
        assert!(shape[2].1.contains("unknown") && shape[3].1 == "got b" && shape[4].1 == "next");
        let again = history.clone();
        repair(&mut history);
        assert_eq!(
            history, again,
            "repairing a repaired history changes nothing"
        );
    }

    #[test]
    fn a_masked_result_that_was_saved_keeps_the_way_to_read_it_back() {
        let saved = format!(
            "{}\n\n[Result too large: 99999 bytes. It is saved as tool result abc123; read more with read_tool_result (id, offset, limit).]",
            "x".repeat(20_000)
        );
        let mut history = vec![Message::new(Role::User, "go")];
        history.extend(big("c0", 20_000));
        history[2].text = saved;
        for i in 1..20 {
            history.extend(big(&format!("c{i}"), 20_000));
        }
        assert!(mask_old_results(&mut history));
        assert!(
            history[2].text.contains("read_tool_result with id abc123"),
            "{}",
            history[2].text
        );
        assert!(
            !history[4].text.contains("read_tool_result"),
            "a result that was never cut has nothing to read back"
        );
        assert_eq!(saved_id("no note here"), None);
        assert_eq!(saved_id("saved as tool result ../etc; x"), None);
    }

    #[test]
    fn old_output_is_masked_in_one_batch_and_the_newest_stay() {
        let mut history = vec![Message::new(Role::User, "go")];
        for i in 0..20 {
            history.extend(big(&format!("c{i}"), 20_000));
        }
        assert!(mask_old_results(&mut history));
        let masked = history
            .iter()
            .filter(|m| m.text.starts_with(MASK_MARKER))
            .count();
        assert_eq!(masked, 10, "all but the newest ten");
        assert!(history[2].text.contains("read a.rs"));
        assert!(!mask_old_results(&mut history), "nothing left to do");
        let mut few = vec![Message::new(Role::User, "go")];
        for i in 0..20 {
            few.extend(big(&format!("c{i}"), 2_000));
        }
        assert!(
            !mask_old_results(&mut few),
            "not enough built up to be worth rewriting the cache"
        );
    }

    #[test]
    fn a_cut_never_separates_a_call_from_its_result() {
        let mut history = vec![Message::new(Role::User, "one")];
        for i in 0..6 {
            history.extend(big(&format!("c{i}"), 400));
        }
        history.push(Message::new(Role::User, "last"));
        for keep in [1, 100, 300, 600] {
            let cut = pick_cut(&history, keep, 4);
            assert!(cut == 0 || is_balanced_cut(&history, cut), "{keep}: {cut}");
        }
        assert_ne!(pick_cut(&history, 300, 4), 0);
        assert_eq!(pick_cut(&history, 300, 100), 0, "too short to be worth it");
    }

    fn desktop_call(id: &str, tool: &str) -> Message {
        Message::assistant(
            "",
            vec![vivianne_core::ToolCall {
                id: id.into(),
                name: tool.into(),
                args: serde_json::json!({}),
            }],
        )
    }

    fn result(id: &str, text: &str) -> Message {
        Message {
            role: Role::Tool,
            text: text.into(),
            tool_calls: vec![],
            tool_call_id: Some(id.into()),
            attachments: vec![],
            context: None,
            at: None,
            timing: None,
            failed: None,
        }
    }

    #[test]
    fn only_the_newest_snapshot_is_kept_in_full() {
        let big = "x".repeat(2_000);
        let mut history = vec![
            Message::new(Role::User, "go"),
            desktop_call("1", SNAPSHOT_TOOLS[0]),
            result("1", &big),
            desktop_call("2", "mcp__computer__desktop_click"),
            result("2", &big),
            desktop_call("3", SNAPSHOT_TOOLS[0]),
            result("3", &big),
        ];
        assert!(mask_old_results(&mut history));
        assert!(
            history[2].text.starts_with(MASK_MARKER),
            "the older snapshot becomes a note"
        );
        assert_eq!(history[4].text, big, "other results wait for the size rule");
        assert_eq!(history[6].text, big, "the newest snapshot stays");
        assert!(!mask_old_results(&mut history), "nothing more to do");
    }

    #[test]
    fn what_the_desktop_showed_is_not_in_what_is_kept_but_other_results_are() {
        let history = vec![
            Message::new(Role::User, "look"),
            desktop_call("1", SNAPSHOT_TOOLS[0]),
            result("1", "Notepad: meow (unsaved)"),
            desktop_call("2", "read"),
            result("2", "fn main() {}"),
            desktop_call("3", "mcp__computer__desktop_screenshot"),
            result("3", "base64..."),
        ];
        let kept = without_desktop_content(&history);
        assert_eq!(
            (
                kept[2].text.as_str(),
                kept[4].text.as_str(),
                kept[6].text.as_str()
            ),
            (DESKTOP_NOT_KEPT, "fn main() {}", DESKTOP_NOT_KEPT)
        );
        assert_eq!(
            history[2].text, "Notepad: meow (unsaved)",
            "the conversation in memory is untouched"
        );
    }
}

#[cfg(test)]
mod computer_use_tests {
    use vivianne_core::{Mode, is_look_only, returns_desktop_content};
    use vivianne_tools::computer::OFFERED;

    /// The tools crate decides what the model is offered, core decides what asks; they cannot see each other, so this
    /// pins them together: only the tools that merely observe run without asking.
    #[test]
    fn every_offered_desktop_tool_is_classified_the_way_it_should_be() {
        let looking = [
            "snapshot",
            "find",
            "get",
            "is",
            "wait",
            "list_apps",
            "list_windows",
        ];
        for tool in OFFERED {
            let name = format!("{}{tool}", vivianne_core::COMPUTER_PREFIX);
            assert_eq!(is_look_only(&name), looking.contains(&tool), "{tool}");
            assert_eq!(
                Mode::Ask.needs_approval(&name),
                !looking.contains(&tool),
                "{tool}"
            );
        }
        // The browser's tools: the same rule, with what a page said never kept.
        for tool in vivianne_tools::browser::OFFERED {
            let name = format!("{}{tool}", vivianne_core::BROWSER_PREFIX);
            assert!(returns_desktop_content(&name), "{tool}");
            let reads_the_open_page = vivianne_core::is_look_only(&name);
            assert_eq!(
                Mode::Ask.needs_approval(&name),
                !reads_the_open_page,
                "{tool}"
            );
        }
        // What a screenshot shows is private even though taking one asks.
        assert!(returns_desktop_content("mcp__computer__desktop_screenshot"));
    }
}
