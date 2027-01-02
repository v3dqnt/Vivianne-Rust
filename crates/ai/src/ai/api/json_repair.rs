//! Mending a tool call's arguments when the model got them nearly right: leaked closing tags after the object
//! (`{"path":"a"}</parameter>`) or missing closing brackets after a finished value. A string cut off in the middle is
//! never closed, because the call would run with half a value. Valid JSON is never touched.

use serde_json::Value;

/// The arguments `text` was meant to be, or `None` when it cannot be read without guessing.
#[must_use]
pub fn repair(text: &str) -> Option<Value> {
    let mut rest = text.trim_end();
    // Leaked closing tags: `</parameter>`, `</tool_call>`, `</function>`.
    while let Some(at) = rest.rfind("</") {
        let tag = &rest[at + 2..];
        if tag.ends_with('>')
            && tag[..tag.len() - 1]
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            rest = rest[..at].trim_end();
        } else {
            break;
        }
    }
    if let Ok(value) = serde_json::from_str(rest) {
        return Some(value);
    }
    let closers = missing_closers(rest)?;
    serde_json::from_str(&format!("{rest}{closers}")).ok()
}

/// The brackets that close what `text` leaves open, or `None` when it ends inside a string or after a comma or colon:
/// there the value is missing, not just its brackets.
fn missing_closers(text: &str) -> Option<String> {
    let (mut open, mut in_string, mut escaped) = (Vec::new(), false, false);
    for c in text.chars() {
        if in_string {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '{' => open.push('}'),
            '[' => open.push(']'),
            '}' | ']' => {
                if open.pop() != Some(c) {
                    return None;
                }
            }
            _ => {}
        }
    }
    if in_string || open.is_empty() || matches!(text.trim_end().chars().last(), Some(',' | ':')) {
        return None;
    }
    Some(open.into_iter().rev().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn leaked_tags_and_missing_closers_are_mended() {
        assert_eq!(
            repair(r#"{"path":"a.rs"}</parameter>"#),
            Some(json!({"path": "a.rs"}))
        );
        assert_eq!(
            repair("{\"a\":1}\n</tool_call></function>"),
            Some(json!({"a": 1}))
        );
        assert_eq!(
            repair(r#"{"a":{"b":[1,2]"#),
            Some(json!({"a": {"b": [1, 2]}}))
        );
    }

    #[test]
    fn a_cut_off_value_is_never_invented() {
        assert_eq!(repair(r#"{"content":"half a fi"#), None);
        assert_eq!(repair(r#"{"a":1,"#), None);
        assert_eq!(repair(r#"{"a":"#), None);
        assert_eq!(repair(r#"{"a":1]"#), None);
        assert_eq!(repair(""), None);
    }

    #[test]
    fn a_bracket_inside_a_string_is_not_a_bracket() {
        assert_eq!(
            repair(r#"{"a":"}{[","b":2"#),
            Some(json!({"a": "}{[", "b": 2}))
        );
    }
}
