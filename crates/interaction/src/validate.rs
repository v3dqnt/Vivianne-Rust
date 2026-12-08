//! Every rule on a batch of questions and on the answer to it. Pure (R1.5): the messages say what to change, so the
//! model (for a question) or the surface (for an answer) can correct itself in one more try.

use std::collections::HashSet;

use crate::types::{Answer, Intent, Question};

pub const MAX_QUESTIONS: usize = 4;
pub const MIN_OPTIONS: usize = 2;
pub const MAX_OPTIONS: usize = 6;
const MAX_ID: usize = 64;
const MAX_QUESTION: usize = 300;
const MAX_HEADER: usize = 30;
const MAX_DETAIL: usize = 4000;
const MAX_LABEL: usize = 80;
const MAX_DESCRIPTION: usize = 200;
/// Longest free-text answer.
pub const MAX_CUSTOM: usize = 4000;

fn within(name: &str, text: &str, max: usize) -> Result<(), String> {
    let n = text.trim().chars().count();
    if n == 0 {
        return Err(format!("{name} must not be empty"));
    }
    if n > max {
        return Err(format!("{name} is {n} characters; the most is {max}"));
    }
    Ok(())
}

/// Why this batch may not be asked, or `Ok`.
pub fn check_questions(questions: &[Question]) -> Result<(), String> {
    if questions.is_empty() || questions.len() > MAX_QUESTIONS {
        return Err(format!(
            "ask 1 to {MAX_QUESTIONS} questions in one call; this has {}",
            questions.len()
        ));
    }
    let mut ids = HashSet::new();
    for q in questions {
        within("a question id", &q.id, MAX_ID)?;
        if !ids.insert(q.id.as_str()) {
            return Err(format!("question id {:?} is used twice", q.id));
        }
        let at = |what: &str| format!("question {:?}: {what}", q.id);
        within("the question", &q.question, MAX_QUESTION).map_err(|e| at(&e))?;
        if let Some(header) = &q.header {
            within("header", header, MAX_HEADER).map_err(|e| at(&e))?;
        }
        if let Some(detail) = &q.detail {
            within("detail", detail, MAX_DETAIL).map_err(|e| at(&e))?;
        }
        if let Some(diagram) = &q.diagram {
            diagram.check().map_err(|e| at(&e))?;
        }
        let labels = check_options(q).map_err(|e| at(&e))?;
        check_intent(q, &labels).map_err(|e| at(&e))?;
    }
    Ok(())
}

/// The option labels of `q`, once they pass.
fn check_options(q: &Question) -> Result<Vec<&str>, String> {
    let Some(options) = &q.options else {
        if q.multi_select == Some(true) {
            return Err("multiSelect needs options".to_owned());
        }
        return Ok(Vec::new());
    };
    if !(MIN_OPTIONS..=MAX_OPTIONS).contains(&options.len()) {
        return Err(format!(
            "give {MIN_OPTIONS} to {MAX_OPTIONS} options, or none for a written answer; this has {}",
            options.len()
        ));
    }
    let mut seen = HashSet::new();
    for option in options {
        within("an option label", &option.label, MAX_LABEL)?;
        if !seen.insert(option.label.as_str()) {
            return Err(format!("option {:?} is listed twice", option.label));
        }
        if let Some(description) = &option.description {
            within("an option description", description, MAX_DESCRIPTION)?;
        }
        if let Some(diagram) = &option.diagram {
            diagram
                .check()
                .map_err(|e| format!("option {:?}: {e}", option.label))?;
        }
    }
    Ok(options.iter().map(|o| o.label.as_str()).collect())
}

fn check_intent(q: &Question, labels: &[&str]) -> Result<(), String> {
    let named = |role: &str, label: &str| {
        if labels.contains(&label) {
            Ok(())
        } else {
            Err(format!("{role} {label:?} is not one of the options"))
        }
    };
    match &q.intent {
        None => Ok(()),
        Some(Intent::PlanReview { approve, .. }) => named("approve", approve),
        Some(Intent::Approval {
            approve,
            reject,
            always,
            ..
        }) => {
            named("approve", approve)?;
            named("reject", reject)?;
            if approve == reject {
                return Err("approve and reject must be different options".to_owned());
            }
            always.as_deref().map_or(Ok(()), |a| named("always", a))
        }
    }
}

/// Why this answer does not fit `questions`, or `Ok`. A question may be skipped, which is empty `selected` and no
/// `custom`.
pub fn check_answer(questions: &[Question], answer: &Answer) -> Result<(), String> {
    if answer.answers.len() != questions.len() {
        return Err(format!(
            "expected {} answers, got {}",
            questions.len(),
            answer.answers.len()
        ));
    }
    for q in questions {
        let mut found = answer.answers.iter().filter(|a| a.id == q.id);
        let (Some(item), None) = (found.next(), found.next()) else {
            return Err(format!("question {:?} needs exactly one answer", q.id));
        };
        if item.skipped() {
            continue;
        }
        let at = |what: &str| format!("question {:?}: {what}", q.id);
        let options = q.options.as_deref().unwrap_or_default();
        let mut seen = HashSet::new();
        for chosen in &item.selected {
            if !options.iter().any(|o| &o.label == chosen) {
                return Err(at(&format!("{chosen:?} is not one of the options")));
            }
            if !seen.insert(chosen.as_str()) {
                return Err(at(&format!("{chosen:?} was chosen twice")));
            }
        }
        if item.selected.len() > 1 && q.multi_select != Some(true) {
            return Err(at("only one option may be chosen"));
        }
        if let Some(custom) = &item.custom {
            if matches!(q.intent, Some(Intent::Approval { .. })) {
                return Err(at(
                    "this is a decision between fixed actions and takes no written answer",
                ));
            }
            within("the written answer", custom, MAX_CUSTOM).map_err(|e| at(&e))?;
            if q.multi_select != Some(true) && !item.selected.is_empty() {
                return Err(at(
                    "a written answer replaces the choice; send one or the other",
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "validate_tests.rs"]
mod tests;
