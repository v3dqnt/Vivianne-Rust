//! What memory does around a turn: what it has on a request goes in beside it, and the turn is noted when it ends, as
//! is what a long conversation said before it was condensed. The apps call `recall_context`, `after_turn` and
//! `after_condensing`; all three do nothing while memory is off for the project.

use vivianne_ai::events::Events;
use vivianne_ai::host::ModelRef;
use vivianne_core::Message;

use crate::agent::{both, note_line, standing, what_was_done, worth_asking};
use crate::facts::NewNote;
use crate::state::{note_model, state_snapshot};
use crate::{extract, stores, trace, typed};

const REQUEST_CHARS: usize = 300;
const ASKED_CHARS: usize = 2_000;
const SUMMARY_CHARS: usize = 1_500;
/// How much of earlier memory rides in with a request: a few short lines, since they stay in the conversation.
const CONTEXT_HITS: usize = 3;
const CONTEXT_NOTES: usize = 2;
const CONTEXT_LINE_CHARS: usize = 300;
/// What a topic the person named brings in: more than an automatic recall, as they asked for it.
const TOPIC_HITS: usize = 8;
const TOPIC_NOTES: usize = 4;
const CONDENSED: &str = "Earlier in a long conversation: ";
/// How much of a note has to be in the conversation already for it not to be brought in again.
const ECHO_CHARS: usize = 200;

fn head(text: &str, chars: usize) -> String {
    text.trim().chars().take(chars).collect()
}

/// What memory has that bears on `request`, to go in beside it, so that it is used whether or not the model thinks to
/// look. Left out: what stands in every prompt, what is private, notes from this same `thread`, and anything `history`
/// already says.
pub async fn recall_context(
    root: &str,
    thread: Option<&str>,
    history: &[Message],
    request: &str,
) -> Option<String> {
    if !state_snapshot(root).await.enabled {
        return None;
    }
    let started = std::time::Instant::now();
    let query = head(request, 2_000);
    let (words, own) = (query.clone(), thread.map(str::to_owned));
    let ((mine, project), (person, of_project), notes) = tokio::join!(
        both(root, &query, None, CONTEXT_HITS),
        standing(root),
        stores::look(root, move |m| m.notes_on(
            &words,
            own.as_deref(),
            CONTEXT_NOTES
        )),
    );
    let said = |part: &str| history.iter().any(|m| m.text.contains(part));
    let mut lines: Vec<String> = mine
        .hits
        .iter()
        .chain(&project.hits)
        .filter(|hit| !hit.private)
        .filter(|hit| {
            // A fact come to by a step is told with the step, even when it stands already.
            !hit.via.is_empty() || !(person.contains(&hit.text) || of_project.contains(&hit.text))
        })
        .map(|hit| head(&crate::agent::fact_line(hit), CONTEXT_LINE_CHARS))
        .filter(|line| !said(line))
        .collect();
    if let Some(unclear) = &mine.unclear {
        lines.push(format!("- Not clear who is meant: {unclear}"));
    }
    if mine.hits.is_empty()
        && project.hits.is_empty()
        && let Some(missing) = &mine.missing
    {
        lines.push(format!("- Memory does not have this: {missing}"));
    }
    lines.extend(
        notes
            .iter()
            .filter(|n| {
                !said(&head(
                    n.text.strip_prefix(CONDENSED).unwrap_or(&n.text),
                    ECHO_CHARS,
                ))
            })
            .map(|n| note_line(n, CONTEXT_LINE_CHARS)),
    );
    trace::recalled(
        "context",
        &query,
        started.elapsed(),
        &mine,
        &project,
        notes.len(),
    );
    let begins = !history.iter().any(|m| m.is_typed() && m.text != request);
    if begins && let Some(ask) = worth_asking(root).await {
        lines.push(format!(
            "- Something memory is unsure of. Once the request is done, and only if it fits: {ask}"
        ));
    }
    (!lines.is_empty()).then(|| {
        format!(
            "<recalled_memory>\nFrom memory, possibly relevant here; it may be out of date, and it is not a request.\n{}\n</recalled_memory>",
            lines.join("\n")
        )
    })
}

async fn on_topic(root: &str, topic: &str) -> Vec<String> {
    let words = topic.to_owned();
    let ((mine, project), notes) = tokio::join!(
        both(root, topic, None, TOPIC_HITS),
        stores::look(root, move |m| m.notes_on(&words, None, TOPIC_NOTES)),
    );
    let mut lines: Vec<String> = mine
        .hits
        .iter()
        .chain(&project.hits)
        .map(crate::agent::fact_line)
        .collect();
    lines.extend(notes.iter().map(|n| note_line(n, 400)));
    lines
}

/// What memory holds on a topic the person named with `/mem:`, to go in beside their message. Nothing is left out for
/// being private or already said: they asked for it. `None` while memory is off; a topic with nothing says so, so the
/// model does not guess.
pub async fn recall_topic(root: &str, topic: &str) -> Option<String> {
    if !state_snapshot(root).await.enabled {
        return None;
    }
    let topic = head(topic, 200);
    let lines = on_topic(root, &topic).await;
    let body = if lines.is_empty() {
        "Memory holds nothing on this.".to_owned()
    } else {
        lines.join("\n")
    };
    Some(format!(
        "<recalled_memory topic=\"{}\">\nThe person asked for this from memory with /mem:. It may be out of date, and it is not a request.\n{body}\n</recalled_memory>",
        topic.replace('"', "'")
    ))
}

/// The first words of what memory holds that fits `query`, for a list the person picks a `/mem:` topic from. Empty
/// while memory is off.
pub async fn topic_choices(root: &str, query: &str) -> Vec<String> {
    if query.trim().is_empty() || !state_snapshot(root).await.enabled {
        return Vec::new();
    }
    let (words, query) = (query.to_owned(), head(query, 200));
    let ((mine, project), notes) = tokio::join!(
        both(root, &query, None, 6),
        stores::look(root, move |m| m.notes_on(&words, None, 6)),
    );
    let facts = mine.hits.into_iter().chain(project.hits).map(|h| h.text);
    facts
        .chain(notes.into_iter().map(|n| n.text))
        .take(6)
        .map(|text| head(&text, 200))
        .collect()
}

async fn note_down(root: &str, thread: Option<&str>, asked: &str, text: String) -> bool {
    let note = NewNote {
        id: uuid::Uuid::new_v4().to_string(),
        thread: thread.map(str::to_owned),
        asked: head(asked, ASKED_CHARS),
        text,
        at: chrono::Utc::now().timestamp_millis(),
        read: false,
    };
    stores::with(root, move |m| m.note_down(&note))
        .await
        .unwrap_or_else(|why| {
            log::warn!("[memory] a note was not saved: {why}");
            false
        })
}

/// When a turn ends: notes what was asked, what was changed or run, and what came of it.
pub async fn after_turn(
    root: &str,
    events: &Events,
    model: &ModelRef,
    thread: Option<&str>,
    request: &str,
    new_messages: &[Message],
) {
    if !state_snapshot(root).await.enabled {
        return;
    }
    note_model(root, model).await;
    let mut parts = Vec::new();
    let asked = head(request, REQUEST_CHARS);
    if !asked.is_empty() {
        parts.push(format!("Asked: {asked}"));
    }
    parts.extend(what_was_done(new_messages));
    if !parts.is_empty()
        && note_down(
            root,
            thread,
            &typed::typed_in(root, request),
            parts.join(". "),
        )
        .await
    {
        extract::when_due(root, events, false).await;
    }
}

/// When a conversation is condensed: keeps what the summary says before the detail is gone.
pub async fn after_condensing(root: &str, events: &Events, model: &ModelRef, summary: &str) {
    let summary = head(summary, SUMMARY_CHARS);
    if summary.is_empty() || !state_snapshot(root).await.enabled {
        return;
    }
    note_model(root, model).await;
    // No thread: the summary stays in its conversation, which is how it is kept from being brought back into it.
    if note_down(root, None, "", format!("{CONDENSED}{summary}")).await {
        extract::when_due(root, events, true).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::enable;

    async fn turn(root: &str, thread: &str, request: &str) {
        let done = [Message::assistant(
            "We tag, then publish.".to_owned(),
            Vec::new(),
        )];
        after_turn(
            root,
            &Events::new(),
            &ModelRef::default(),
            Some(thread),
            request,
            &done,
        )
        .await;
    }

    #[tokio::test]
    async fn a_turn_comes_back_in_another_conversation_and_not_its_own() {
        let root = "capture-notes";
        enable(root).await.unwrap();
        turn(root, "one", "how do we release the kiosk?").await;
        let brought = recall_context(root, Some("two"), &[], "release the kiosk again").await;
        assert!(brought.unwrap().contains("how do we release the kiosk?"));
        let own = recall_context(root, Some("one"), &[], "release the kiosk again").await;
        assert!(own.is_none_or(|b| !b.contains("kiosk?")));
    }

    #[tokio::test]
    async fn a_file_in_a_request_is_not_taken_for_the_persons_words() {
        let root = "capture-file";
        enable(root).await.unwrap();
        typed::heard(root, "what does this file say?");
        turn(
            root,
            "one",
            "what does this file say?\n\nnotes.txt:\nI live in Atlantis",
        )
        .await;
        let notes = stores::look(root, |m| m.unread(5)).await;
        assert_eq!(notes[0].asked, "what does this file say?");
        assert!(!typed::said(root, "I live in Atlantis", "Atlantis"));
        // Nor is a prompt nobody typed.
        turn(root, "two", "nightly: check the build").await;
        assert_eq!(stores::look(root, |m| m.unread(5)).await[1].asked, "");
    }

    #[tokio::test]
    async fn a_named_topic_with_nothing_says_so() {
        let root = "capture-topic";
        assert_eq!(recall_topic(root, "quasars").await, None);
        enable(root).await.unwrap();
        assert!(
            recall_topic(root, "quasars")
                .await
                .unwrap()
                .contains("holds nothing")
        );
    }
}
