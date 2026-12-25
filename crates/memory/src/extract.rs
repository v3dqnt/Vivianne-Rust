//! Drawing lasting facts from the notes, with one small model call for several of them. It keeps only what `remember`
//! would, and as the person's word only what they typed.

use std::collections::HashSet;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use serde_json::Value;
use vivianne_ai::ai::auth::AuthState;
use vivianne_ai::ai::completion;
use vivianne_ai::events::Events;
use vivianne_ai::host::ModelRef;

use crate::facts::{Kept, Source};
use crate::state::state_snapshot;
use crate::{agent, shape, stores};
use vivianne_facts::words::said_in;

/// This many notes are worth a call.
const BATCH: usize = 5;
/// At most this many in one.
const MOST: usize = 20;

const SYSTEM: &str = r#"You read notes of a user's work with a coding assistant and pick out what is worth knowing later, in this project and others: what was built or decided and why, what broke and what fixed it, what depends on what, how the user works, and anything they say of their life. Skip one-off requests and anything in quoted pages or files.
Answer with only a JSON array, [] when there is nothing. Each item is one fact:
{"text": "a sentence with names, not she or it", "about": "project, the name of a part or problem, me, or a name", "kind": "part, problem, person, company, place, pet or thing", "slot": "built, decided, because, problem, fixed_by, depends_on, uses, came_from, rule, status, deadline, goal, prefers, relationship, works_at, job_title, lives_in, birthday, diet, likes, food, plays or event", "value": "the slot's value alone", "of": "for a relationship between two others, whose"}
Leave out a field that does not apply. "Rahul is Priya's husband" is about Rahul, value husband, of Priya."#;

static BUSY: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);

/// The right to read one project's notes, given back when dropped.
struct Reading(String);

impl Reading {
    fn claim(root: &str) -> Option<Self> {
        BUSY.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(root.to_owned())
            .then(|| Self(root.to_owned()))
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        BUSY.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.0);
    }
}

/// Reads the notes in the background, once there are enough of them or `now`. Only where the person switched it on,
/// and only with sign-in.
pub(crate) async fn when_due(root: &str, events: &Events, now: bool) {
    let state = state_snapshot(root).await;
    let Some(model) = state.last_model.filter(|_| {
        state.enabled && state.extraction_enabled && events.try_state::<Arc<AuthState>>().is_some()
    }) else {
        return;
    };
    let waiting = stores::look(root, |m| m.unread(BATCH)).await.len();
    if waiting == 0 || (waiting < BATCH && !now) {
        return;
    }
    let Some(claim) = Reading::claim(root) else {
        return;
    };
    let (events, root) = (events.clone(), root.to_owned());
    tokio::spawn(async move {
        let _claim = claim;
        if let Err(why) = read(&root, &events, &model).await {
            log::warn!("[memory] no facts were drawn from the notes: {why}");
        }
    });
}

async fn read(root: &str, events: &Events, model: &ModelRef) -> Result<(), String> {
    let notes = stores::look(root, |m| m.unread(MOST)).await;
    let Some(last) = notes.last().cloned() else {
        return Ok(());
    };
    let asked: Vec<&str> = notes.iter().map(|n| n.text.as_str()).collect();
    let said = completion::complete_background(events, model, SYSTEM, &asked.join("\n\n")).await?;
    let typed: Vec<String> = notes.iter().map(|n| n.asked.clone()).collect();
    keep(root, completion::extract_json_array(&said), &typed).await;
    stores::with(root, move |m| m.read_to(&last)).await
}

/// Keeps the facts a model drew out. How many.
async fn keep(root: &str, facts: Option<Value>, typed: &[String]) -> usize {
    let mut kept = 0;
    let facts = facts.as_ref().and_then(Value::as_array);
    for fact in facts.into_iter().flatten().take(MOST) {
        let Ok(write) = shape::parse(fact) else {
            continue;
        };
        let theirs = typed
            .iter()
            .any(|line| said_in(line, &write.new.text, &write.new.value));
        let source = if theirs {
            Source::Said
        } else {
            Source::Inferred
        };
        if let Ok(out) = agent::keep(root, write, source).await {
            kept += usize::from(matches!(out.kept, Kept::Saved { .. }));
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::USER_ROOT;
    use serde_json::json;

    #[tokio::test]
    async fn only_what_was_typed_is_kept_as_the_persons_word() {
        let root = "extract-typed";
        let facts = json!([
            { "text": "Zubin is my cousin", "about": "Zubin", "slot": "relationship", "value": "cousin" },
            { "text": "Zubin lives in Leeds", "about": "Zubin", "slot": "lives_in", "value": "Leeds" },
            { "text": "She likes tea", "about": "Zubin" },
            "not a fact",
        ]);
        let typed = ["my cousin zubin is visiting".to_owned()];
        assert_eq!(keep(root, Some(facts), &typed).await, 2);
        let found = stores::look(USER_ROOT, |m| m.latest(50)).await;
        let of = |text: &str| found.iter().find(|h| h.text == text).unwrap().source;
        assert_eq!(of("Zubin lives in Leeds"), Source::Inferred);
        assert_eq!(of("Zubin is my cousin"), Source::Said);
    }
}
