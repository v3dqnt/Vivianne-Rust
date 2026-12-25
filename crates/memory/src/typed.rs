//! What the person typed lately, so that whether they said something is decided here and not by the model. A model that
//! read a page may save what the page claims; only the person's own words make a fact theirs, and only theirs stand in
//! every prompt.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex, PoisonError};

use vivianne_facts::words::{said_in, telling};

/// How many messages of a project are kept in mind.
const KEPT: usize = 40;

#[derive(Default)]
struct Heard {
    /// Messages so far, to tell whether the person spoke since.
    count: u64,
    lines: VecDeque<String>,
    /// Questions shown to the model, and the count when they were.
    shown: HashMap<String, u64>,
}

static HEARD: LazyLock<Mutex<HashMap<PathBuf, Heard>>> = LazyLock::new(Default::default);

fn with<T>(root: &str, work: impl FnOnce(&mut Heard) -> T) -> T {
    let mut all = HEARD.lock().unwrap_or_else(PoisonError::into_inner);
    work(all.entry(crate::state::dir(root)).or_default())
}

/// The person typed `text` in this project: a message, or an answer to a question. Call it where the typing happens and
/// nowhere else: never with a file's text, an agent's message or a scheduled prompt.
pub fn heard(root: &str, text: &str) {
    if text.trim().is_empty() {
        return;
    }
    with(root, |h| {
        h.count += 1;
        h.lines.push_back(text.to_owned());
        if h.lines.len() > KEPT {
            h.lines.pop_front();
        }
    });
}

/// The words of `request` that the person typed: a request can also hold a file's text, or be another agent's.
pub(crate) fn typed_in(root: &str, request: &str) -> String {
    with(root, |h| {
        let lines = h.lines.iter().rev().map(|line| line.trim());
        lines
            .filter(|line| !line.is_empty())
            .find(|line| request.contains(line))
            .unwrap_or_default()
            .to_owned()
    })
}

/// The model was given this question to ask.
pub(crate) fn shown(root: &str, question: &str) {
    with(root, |h| {
        let count = h.count;
        h.shown.entry(question.to_owned()).or_insert(count);
    });
}

/// Whether the person spoke since the model was given this question. One it was not given here counts as given now.
pub(crate) fn answered(root: &str, question: &str) -> bool {
    with(root, |h| {
        let count = h.count;
        *h.shown.entry(question.to_owned()).or_insert(count) < count
    })
}

/// Whether the person said what is in `text`, whose heart is `value`, in one message or two in a row.
pub(crate) fn said(root: &str, text: &str, value: &str) -> bool {
    let lines: Vec<String> = with(root, |h| h.lines.iter().cloned().collect());
    lines.iter().enumerate().any(|(at, line)| {
        let before = at.checked_sub(1).and_then(|b| lines.get(b));
        let both = before.map_or_else(|| line.clone(), |b| format!("{b}\n{line}"));
        said_in(&both, text, value)
    })
}

/// Whether the person spoke of `name` lately.
pub(crate) fn spoke_of(root: &str, name: &str) -> bool {
    let name = telling(name);
    with(root, |h| {
        h.lines
            .iter()
            .any(|line| telling(line).intersection(&name).next().is_some())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_counts_only_after_the_person_spoke_again() {
        let root = "typed-answer";
        heard(root, "Priya's birthday is May 3");
        shown(root, "q");
        assert!(!answered(root, "q"));
        heard(root, "my sister");
        assert!(answered(root, "q"));
    }
}
