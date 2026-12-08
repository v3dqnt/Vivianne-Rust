//! A question on a terminal: how it is written out with its options numbered and its diagrams as lines of text, and
//! how a typed line reads back as an answer. Pure; the caller does the printing and the reading.

use std::fmt::Write as _;

use crate::types::{AnswerItem, Question};

/// The question as lines to print: heading, question, detail, picture, then the numbered options.
#[must_use]
pub fn show(q: &Question) -> String {
    let mut out = String::new();
    if let Some(header) = &q.header {
        let _ = writeln!(out, "== {header} ==");
    }
    let _ = writeln!(out, "{}", q.question);
    if let Some(detail) = &q.detail {
        let _ = writeln!(out, "{detail}");
    }
    if let Some(diagram) = &q.diagram {
        for line in diagram.as_lines() {
            let _ = writeln!(out, "    {line}");
        }
    }
    for (n, option) in q.options.iter().flatten().enumerate() {
        let _ = write!(out, "  {}. {}", n + 1, option.label);
        if let Some(description) = &option.description {
            let _ = write!(out, " - {description}");
        }
        out.push('\n');
        for line in option
            .diagram
            .iter()
            .flat_map(crate::diagram::Diagram::as_lines)
        {
            let _ = writeln!(out, "       {line}");
        }
    }
    out
}

/// What to say after the question about how to answer it.
#[must_use]
pub fn hint(q: &Question) -> &'static str {
    match (&q.options, q.multi_select == Some(true)) {
        (None, _) => "your answer (empty to skip): ",
        (Some(_), true) => "numbers separated by commas, or your own words (empty to skip): ",
        (Some(_), false) => "a number, or your own words (empty to skip): ",
    }
}

/// A typed line as the answer to `q`: empty is a skip, numbers pick options, anything else is the person's own words.
pub fn read(q: &Question, line: &str) -> Result<AnswerItem, String> {
    let line = line.trim();
    let item = |selected: Vec<String>, custom: Option<String>| AnswerItem {
        id: q.id.clone(),
        selected,
        custom,
    };
    if line.is_empty() {
        return Ok(item(Vec::new(), None));
    }
    let options = q.options.as_deref().unwrap_or_default();
    let numbers: Vec<&str> = line.split(',').map(str::trim).collect();
    if !options.is_empty()
        && numbers
            .iter()
            .all(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    {
        let mut selected = Vec::new();
        for n in numbers {
            let option = n
                .parse::<usize>()
                .ok()
                .and_then(|n| n.checked_sub(1))
                .and_then(|n| options.get(n))
                .ok_or_else(|| format!("{n} is not one of the numbers 1 to {}", options.len()))?;
            selected.push(option.label.clone());
        }
        if selected.len() > 1 && q.multi_select != Some(true) {
            return Err("pick one option".to_owned());
        }
        return Ok(item(selected, None));
    }
    Ok(item(Vec::new(), Some(line.to_owned())))
}

#[cfg(test)]
#[path = "terminal_tests.rs"]
mod tests;
