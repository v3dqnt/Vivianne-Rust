//! How hard a task is, so a model of the right size can take it.
//!
//! Routing by role (`routing::route`) sends background work to a small model.
//! This goes one step further for work that has a request in it, a subagent's
//! brief or a teammate's routine: read the request, call it easy, medium or
//! hard, and let the routing tiers pick a model for that level.
//!
//! Three deciders, tried in order, each optional:
//!
//! 1. **Laya**, the local decision engine, when it is installed and on. One
//!    forward pass of a small encoder, calibrated probabilities, no network.
//! 2. **Jev**, the hosted typed-decision model, when there is a key. Fast, but
//!    a round trip, so it has a tight budget and switches itself off if it
//!    keeps failing.
//! 3. **Rules**, always there: length, how many things are asked, and words
//!    that mean "think" or "just do".
//!
//! Anything uncertain falls through to the next. The result says which one
//! decided, so the UI can show it.

use std::time::Duration;

use serde::{Deserialize, Serialize};

mod words;
use words::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    pub fn parse(s: &str) -> Option<Difficulty> {
        match s.trim().to_ascii_lowercase().as_str() {
            "easy" => Some(Difficulty::Easy),
            "medium" => Some(Difficulty::Medium),
            "hard" => Some(Difficulty::Hard),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Verdict {
    pub level: Difficulty,
    /// "laya", "jev" or "rules": what decided.
    pub by: &'static str,
}

// The word lists are matched as whole words or whole phrases, never inside another word ("ci" is not in "decide",
// "app" is not in "happy"). An entry ending in `*` matches any word starting with it ("optimi*": optimise, optimize).

/// Greetings, thanks and one-word acknowledgements: no task in them, so no
/// model is needed to see they are easy.
pub fn is_small_talk(text: &str) -> bool {
    let t: String = text
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect();
    let words: Vec<&str> = t.split_whitespace().collect();
    if words.is_empty() {
        return true;
    }
    const TALK: &[&str] = &[
        "hi",
        "hello",
        "hey",
        "yo",
        "sup",
        "thanks",
        "thank",
        "you",
        "thx",
        "ok",
        "okay",
        "yes",
        "no",
        "yep",
        "nope",
        "sure",
        "cool",
        "nice",
        "great",
        "good",
        "morning",
        "evening",
        "afternoon",
        "night",
        "bye",
        "goodbye",
        "please",
        "lol",
        "hmm",
        "test",
        "testing",
        "there",
        "how",
        "are",
        "whats",
        "up",
        "again",
        "got",
        "it",
    ];
    words.len() <= 4 && words.iter().all(|w| TALK.contains(w))
}

/// The text split into lowercase words, with spaces round it, so a phrase is found only as whole words.
fn words_of(text: &str) -> String {
    let mut out = String::from(" ");
    for word in text
        .split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '\'' || c == ';'))
        .filter(|w| !w.is_empty())
    {
        out.push_str(word);
        out.push(' ');
    }
    out
}

/// Whether `entry` is in `words` (from [`words_of`]) as a whole word or phrase; `x*` matches any word starting `x`.
fn has(words: &str, entry: &str) -> bool {
    match entry.strip_suffix('*') {
        Some(prefix) => words.contains(&format!(" {prefix}")),
        None => words.contains(&format!(" {entry} ")),
    }
}

fn hits(words: &str, list: &[&str]) -> usize {
    list.iter().filter(|e| has(words, e)).count()
}

/// The parts of a request: its prose, and how much fenced code it carries.
struct Parts {
    prose: String,
    code_blocks: usize,
    code_lines: usize,
}

fn split_code(text: &str) -> Parts {
    let (mut prose, mut code_blocks, mut code_lines, mut inside) = (String::new(), 0, 0, false);
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            inside = !inside;
            if inside {
                code_blocks += 1;
            }
            continue;
        }
        if inside {
            code_lines += 1;
        } else {
            prose.push_str(line);
            prose.push('\n');
        }
    }
    Parts {
        prose,
        code_blocks,
        code_lines,
    }
}

/// Distinct files the request names: `src/main.rs`, `package.json`, `./app/x`.
fn files_named(prose: &str) -> usize {
    let mut seen = std::collections::BTreeSet::new();
    for word in prose
        .split(|c: char| c.is_whitespace() || matches!(c, '`' | '"' | '\'' | '(' | ')' | ',' | ':'))
    {
        let word = word.trim_end_matches(['.', '?', '!']);
        let ext = word.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
        let pathy = word.contains('/') && word.len() > 2 && !word.starts_with("http");
        if pathy
            || ext.is_some_and(|e| FILE_ENDINGS.contains(&e.as_str())) && !word.starts_with('.')
        {
            seen.insert(word.to_owned());
        }
    }
    seen.len()
}

/// Lines that look like an error or a stack trace pasted in.
fn error_lines(text: &str) -> usize {
    text.lines()
        .filter(|l| {
            let l = l.trim().to_ascii_lowercase();
            l.starts_with("error")
                || l.starts_with("at ")
                || l.starts_with("traceback")
                || l.contains("exception")
                || l.contains("panicked at")
                || l.starts_with("warning:")
                || l.contains("stack trace")
                || l.starts_with("file \"")
        })
        .count()
}

/// List items: `- x`, `* x`, `1. x`, `2) x`. A line that merely starts with a number ("2026 was…") is not one.
fn list_items(prose: &str) -> usize {
    prose
        .lines()
        .filter(|l| {
            let l = l.trim_start();
            if l.starts_with("- ") || l.starts_with("* ") {
                return true;
            }
            let digits = l.chars().take_while(char::is_ascii_digit).count();
            digits > 0
                && digits < 3
                && l[digits..].starts_with(['.', ')'])
                && l[digits + 1..].starts_with(' ')
        })
        .count()
}

/// How much thinking `text` deserves, from the rules: critical work thinks hard, trying things out thinks little, and
/// everything else follows how hard it is.
pub fn effort(text: &str, level: Difficulty) -> super::routing::Effort {
    use super::routing::Effort;
    let lower = text.trim().to_lowercase();
    if lower.is_empty() || is_small_talk(&lower) {
        return Effort::Off;
    }
    let w = words_of(&split_code(&lower).prose);
    if hits(&w, CRITICAL_WORDS) > 0 {
        return Effort::High;
    }
    let base = match level {
        Difficulty::Easy => Effort::Low,
        Difficulty::Medium => Effort::Medium,
        Difficulty::Hard => Effort::High,
    };
    if hits(&w, TRYING_WORDS) > 0 {
        return base.min(Effort::Low);
    }
    base
}

/// The rules, with no I/O.
pub fn rules(text: &str) -> Difficulty {
    let lower = text.trim().to_lowercase();
    if lower.is_empty() || is_small_talk(&lower) {
        return Difficulty::Easy;
    }
    let parts = split_code(&lower);
    let w = words_of(&parts.prose);
    let word_count = w.split_whitespace().count();
    // How many separate things are asked: questions, list items, "then" steps ("and then" is one of these, not two).
    let asks =
        parts.prose.matches('?').count() + list_items(&parts.prose) + w.matches(" then ").count();
    let makes = hits(&w, MAKE_VERBS) > 0;
    let fixes = hits(&w, FIX_VERBS) > 0;
    let big = hits(&w, BIG_THINGS) > 0;
    let files = files_named(&parts.prose);
    let errors = error_lines(text);

    let mut score: i32 = 0;
    // Asking for something to be built is at least a normal task, and a whole website, app or system is a big one.
    if makes && big {
        score += 2 + hits(&w, SCOPE_WORDS).min(2) as i32;
    } else if makes || fixes {
        score += 1;
    }
    score += match word_count {
        0..=10 => 0,
        11..=80 => 1,
        81..=200 => 2,
        _ => 3,
    };
    score += (asks.min(4) as i32) / 2;
    score += hits(&w, HARD_WORDS).min(3) as i32;
    score -= hits(&w, EASY_WORDS).min(2) as i32;
    // Work spread over several files, code to read, or an error to chase is more than a lookup.
    score += match files {
        0 | 1 => 0,
        2 | 3 => 1,
        _ => 2,
    };
    if parts.code_blocks > 0 {
        score += 1 + i32::from(parts.code_lines > 40);
    }
    if errors > 0 && (fixes || errors >= 3) {
        score += 1;
    }
    // A short question that wants only an answer.
    let asks_only = word_count <= 14
        && !makes
        && !fixes
        && QUESTION_STARTS
            .iter()
            .any(|q| w.starts_with(&format!(" {q} ")));
    if asks_only {
        score -= 1;
    }
    match score {
        i32::MIN..=0 => Difficulty::Easy,
        1..=2 => Difficulty::Medium,
        _ => Difficulty::Hard,
    }
}

/// The questions put to Laya. A three-way choice alone is weak for short
/// requests, so two yes/no questions go with it.
pub fn questions() -> serde_json::Value {
    serde_json::json!({
        "difficulty": {
            "type": "choice",
            "instructions": "How much work is this request for an AI agent that can read and write files and run commands?",
            "criteria": {
                "easy": "a greeting, a question with a short answer, or a tiny bounded job: a lookup, a rename, a summary, one file, one command",
                "medium": "a normal piece of work: a feature or fix in a few files, making a small page or script, a short investigation, several steps",
                "hard": "a large or demanding job: building a whole website, app or system, designing architecture, a subtle bug across many files, deep reasoning, many dependent steps"
            }
        },
        "build": {
            "type": "noul",
            "instructions": "Does the request ask for something to be created or built, such as a website, an app, a program, a document or a design?"
        },
        "talk": {
            "type": "noul",
            "instructions": "Is the request only a greeting, thanks, or small talk, with no work to do?"
        }
    })
}

fn p_of(answers: &serde_json::Value, q: &str) -> f64 {
    answers
        .pointer(&format!("/{q}/noul"))
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
}

/// Laya's reading, only when it is clearly sure: the winning level has at
/// least half the probability and leads the runner-up by a margin. Small talk
/// it recognises is easy whatever the choice said.
pub fn from_laya(answers: &serde_json::Value) -> Option<Difficulty> {
    if p_of(answers, "talk") >= 0.6 {
        return Some(Difficulty::Easy);
    }
    let choice = answers.pointer("/difficulty/choice")?.as_str()?;
    let level = Difficulty::parse(choice)?;
    let probs = answers.pointer("/difficulty/probabilities")?.as_object()?;
    let top = probs.get(choice).and_then(|v| v.as_f64()).unwrap_or(0.0);
    let second = probs
        .iter()
        .filter(|(k, _)| k.as_str() != choice)
        .filter_map(|(_, v)| v.as_f64())
        .fold(0.0_f64, f64::max);
    if top < 0.5 || top - second < 0.15 {
        return None;
    }
    // Asked to build something, "easy" is not believed.
    if level == Difficulty::Easy && p_of(answers, "build") >= 0.5 {
        return Some(Difficulty::Medium);
    }
    Some(level)
}

#[derive(Deserialize)]
struct JevAnswer {
    difficulty: String,
    #[serde(default)]
    confidence: f32,
}

/// Decide how hard `text` is, with the sorter the person chose. Never fails: the rules always answer. Only the
/// chosen model is asked: a Jev key alone never sends a request to Jev.
pub async fn classify(text: &str, sorter: super::routing::Sorter) -> Verdict {
    use super::routing::Sorter;
    // No task in it: nothing for a model to weigh.
    if is_small_talk(text) {
        return Verdict {
            level: Difficulty::Easy,
            by: "rules",
        };
    }
    // The rules are the floor: a model can say a task is harder than the words
    // suggest, but a request to build a website never reads as trivial.
    let floor = rules(text);
    if sorter == Sorter::Laya && crate::ai::laya::installed() && crate::ai::laya::enabled().await {
        if let Some(answers) =
            crate::ai::laya::ask(text, questions(), Duration::from_millis(1500)).await
        {
            if let Some(level) = from_laya(&answers) {
                return Verdict {
                    level: level.max(floor),
                    by: "laya",
                };
            }
        }
    }
    if sorter == Sorter::Jev && crate::ai::jev::available().await {
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "difficulty": { "type": "string", "enum": ["easy", "medium", "hard"], "description": "How hard is this task for an AI agent?" },
                "confidence": { "type": "number", "minimum": 0, "maximum": 1 }
            },
            "required": ["difficulty"]
        });
        if let Some(a) = crate::ai::jev::decide::<JevAnswer>(schema, text).await {
            if a.confidence >= 0.5 {
                if let Some(level) = Difficulty::parse(&a.difficulty) {
                    return Verdict {
                        level: level.max(floor),
                        by: "jev",
                    };
                }
            }
        }
    }
    Verdict {
        level: floor,
        by: "rules",
    }
}

/// The phrases of a condition the person wrote: split at commas, semicolons, new lines and the word "or".
pub fn phrases(when: &str) -> Vec<String> {
    let lower = when.to_lowercase().replace(" or ", ",");
    lower
        .split([',', ';', '\n'])
        .map(|p| words_of(p).trim().to_owned())
        .filter(|p| !p.is_empty())
        .collect()
}

/// Whether `text` names any phrase of the condition, as whole words.
pub fn meets(text: &str, when: &str) -> bool {
    let w = words_of(&text.to_lowercase());
    phrases(when).iter().any(|p| w.contains(&format!(" {p} ")))
}

/// The first of the person's conditions `text` meets, and what decided. The words of a condition are tried first;
/// with Laya or Jev chosen, it is then asked whether the request is about each condition.
pub async fn first_met(
    text: &str,
    conditions: &[String],
    sorter: super::routing::Sorter,
) -> Option<(usize, &'static str)> {
    use super::routing::Sorter;
    if conditions.is_empty() {
        return None;
    }
    if let Some(at) = conditions.iter().position(|c| meets(text, c)) {
        return Some((at, "rules"));
    }
    let question = |c: &str| format!("Is this request about: {c}?");
    match sorter {
        Sorter::Rules => None,
        Sorter::Laya => {
            if !(crate::ai::laya::installed() && crate::ai::laya::enabled().await) {
                return None;
            }
            let asks: serde_json::Map<String, serde_json::Value> = conditions
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    (
                        format!("c{i}"),
                        serde_json::json!({"type": "noul", "instructions": question(c)}),
                    )
                })
                .collect();
            let answers = crate::ai::laya::ask(
                text,
                serde_json::Value::Object(asks),
                Duration::from_millis(1500),
            )
            .await?;
            (0..conditions.len())
                .find(|i| p_of(&answers, &format!("c{i}")) >= 0.6)
                .map(|i| (i, "laya"))
        }
        Sorter::Jev => {
            if !crate::ai::jev::available().await {
                return None;
            }
            let properties: serde_json::Map<String, serde_json::Value> = conditions
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    (
                        format!("c{i}"),
                        serde_json::json!({"type": "boolean", "description": question(c)}),
                    )
                })
                .collect();
            let schema = serde_json::json!({"type": "object", "properties": properties});
            let answers: serde_json::Value = crate::ai::jev::decide(schema, text).await?;
            (0..conditions.len())
                .find(|i| {
                    answers
                        .get(format!("c{i}"))
                        .and_then(serde_json::Value::as_bool)
                        == Some(true)
                })
                .map(|i| (i, "jev"))
        }
    }
}

#[cfg(test)]
#[path = "difficulty_tests.rs"]
mod tests;
