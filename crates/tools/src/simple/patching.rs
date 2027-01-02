//! What `edit` and `write` do to the text itself, apart from the files they touch: several replacements applied
//! together or not at all, a short account of what changed, and a rewrite that keeps the file's line endings.

use serde_json::Value;

use super::{ToolError, string_arg};

/// The replacements one `edit` call asks for: the `edits` list, or the single `old_string` and `new_string`.
pub(super) fn pairs_of(args: &Value) -> Result<Vec<(String, String)>, ToolError> {
    let Some(list) = args["edits"].as_array() else {
        let (old, new) = (
            string_arg(args, "old_string")?,
            string_arg(args, "new_string")?,
        );
        return Ok(vec![(old.to_owned(), new.to_owned())]);
    };
    if list.is_empty() {
        return Err(ToolError::BadArgs("`edits` is empty".to_owned()));
    }
    list.iter()
        .enumerate()
        .map(|(i, entry)| {
            let text = |key: &str| {
                entry[key].as_str().map(str::to_owned).ok_or_else(|| {
                    ToolError::BadArgs(format!("edit {}: `{key}` must be a string", i + 1))
                })
            };
            Ok((text("old_string")?, text("new_string")?))
        })
        .collect()
}

/// `text` with every replacement applied in order, how many were made, and a short account of them. Nothing is
/// returned unless every replacement could be made: a missing or ambiguous one fails the whole call.
pub(super) fn apply(
    text: &str,
    pairs: &[(String, String)],
    replace_all: bool,
    hints: bool,
) -> Result<(String, usize, String), ToolError> {
    let mut work = text.to_owned();
    let (mut made, mut account) = (0, String::new());
    for (i, (old, new)) in pairs.iter().enumerate() {
        let which = if pairs.len() > 1 {
            format!("edit {}: ", i + 1)
        } else {
            String::new()
        };
        if old.is_empty() {
            return Err(ToolError::Failed(format!("{which}`old_string` is empty")));
        }
        let found = work.matches(old.as_str()).count();
        match found {
            0 => {
                return Err(ToolError::Failed(format!(
                    "{which}`old_string` not found{}",
                    if hints {
                        super::near::hint(&work, old)
                    } else {
                        String::new()
                    }
                )));
            }
            1 => {}
            n if !replace_all => {
                let at: Vec<String> = super::near::places(&work, old)
                    .iter()
                    .map(ToString::to_string)
                    .collect();
                return Err(ToolError::Failed(format!(
                    "{which}`old_string` matches {n} times (lines {}{}); add context, or set replace_all to change every one",
                    at.join(", "),
                    if n > at.len() { ", …" } else { "" }
                )));
            }
            _ => {}
        }
        work = work.replace(old.as_str(), new);
        made += found;
        account.push_str(&show(old, new));
    }
    Ok((work, made, account))
}

/// In a file whose line endings are all CRLF, the asked-for texts get CRLF too, so that an `old_string` written with
/// LF is found and new lines keep the file's ending.
pub(super) fn in_crlf(text: &str, pairs: &mut [(String, String)]) {
    if !text.contains("\r\n") || text.replace("\r\n", "").contains('\n') {
        return;
    }
    for (old, new) in pairs {
        for side in [old, new] {
            *side = side.replace("\r\n", "\n").replace('\n', "\r\n");
        }
    }
}

const SHOWN_LINES: usize = 8;

/// The lines taken out and put in, each side cut short.
fn show(old: &str, new: &str) -> String {
    let side = |sign: char, text: &str| {
        let lines: Vec<&str> = text.lines().collect();
        let mut out: String = lines
            .iter()
            .take(SHOWN_LINES)
            .map(|l| format!("{sign} {l}\n"))
            .collect();
        if lines.len() > SHOWN_LINES {
            out.push_str(&format!(
                "{sign} ... {} more lines\n",
                lines.len() - SHOWN_LINES
            ));
        }
        out
    };
    format!("{}{}", side('-', old), side('+', new))
}

/// `text` with `found` (what a check had to say) under it, if it said anything.
pub(super) fn joined(text: String, found: Option<String>) -> String {
    match found {
        Some(block) if !block.trim().is_empty() => format!("{text}\n{block}"),
        _ => text,
    }
}

/// `new` written over a file that held `old`, in the file's own style: a file with CRLF line endings stays one,
/// and a byte-order mark stays.
pub(super) fn in_the_files_style(old: &str, new: &str) -> (String, bool) {
    let mut text = new.to_owned();
    let mut kept = false;
    if old.contains("\r\n") && !new.contains("\r\n") {
        text = new.replace('\n', "\r\n");
        kept = true;
    }
    if old.starts_with('\u{feff}') && !text.starts_with('\u{feff}') {
        text.insert(0, '\u{feff}');
        kept = true;
    }
    (text, kept)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::{EditFile, Workspace, WriteFile};
    use super::*;
    use crate::builtin::Tool;

    fn scratch(name: &str) -> Workspace {
        let dir = std::env::temp_dir().join(format!("viv-patch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Workspace::new(&dir)
    }

    fn pair(a: &str, b: &str) -> (String, String) {
        (a.to_owned(), b.to_owned())
    }

    #[test]
    fn several_replacements_apply_together_or_not_at_all() {
        let (out, made, account) =
            apply("a b c", &[pair("a", "x"), pair("c", "z")], false, false).unwrap();
        assert_eq!((out.as_str(), made), ("x b z", 2));
        assert!(
            account.contains("- a") && account.contains("+ x"),
            "{account}"
        );
        let failed = apply("a b c", &[pair("a", "x"), pair("q", "z")], false, false)
            .unwrap_err()
            .to_string();
        assert!(
            failed.contains("edit 2") && failed.contains("not found"),
            "{failed}"
        );
        // An earlier edit's output can be what a later one matches; an ambiguous one needs replace_all.
        assert_eq!(apply("a a", &[pair("a", "b")], true, false).unwrap().1, 2);
        assert!(
            apply("a a", &[pair("a", "b")], false, false)
                .unwrap_err()
                .to_string()
                .contains("replace_all")
        );
        assert!(apply("a", &[pair("", "b")], false, false).is_err());
    }

    #[test]
    fn what_a_check_found_goes_under_the_result_and_silence_adds_nothing() {
        assert_eq!(joined("edited".to_owned(), None), "edited");
        assert_eq!(joined("edited".to_owned(), Some("  ".to_owned())), "edited");
        assert_eq!(
            joined("edited".to_owned(), Some("1 error: x".to_owned())),
            "edited\n1 error: x"
        );
    }

    #[test]
    fn a_rewrite_keeps_the_files_line_endings_and_mark() {
        assert_eq!(
            in_the_files_style("a\r\nb\r\n", "x\ny\n"),
            ("x\r\ny\r\n".to_owned(), true)
        );
        assert_eq!(
            in_the_files_style("\u{feff}a", "b"),
            ("\u{feff}b".to_owned(), true)
        );
        assert_eq!(
            in_the_files_style("a\nb", "x\ny"),
            ("x\ny".to_owned(), false)
        );
        assert_eq!(
            in_the_files_style("a\r\n", "x\r\ny"),
            ("x\r\ny".to_owned(), false)
        );
    }

    #[tokio::test]
    async fn the_tools_use_them() {
        let ws = scratch("tools");
        let write = WriteFile::new(ws.clone());
        let file = ws.root().join("f.txt");
        std::fs::write(&file, "one\r\ntwo\r\n").unwrap();
        let out = write
            .execute(&json!({"path": "f.txt", "content": "uno\ndos\n"}), "")
            .await;
        assert!(!out.is_error, "{}", out.content);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "uno\r\ndos\r\n");
        let again = write
            .execute(
                &json!({"path": "f.txt", "content": "x", "create_only": true}),
                "",
            )
            .await;
        assert!(
            again.is_error && again.content.contains("already exists"),
            "{}",
            again.content
        );
        let fresh = write
            .execute(
                &json!({"path": "g.txt", "content": "x", "create_only": true}),
                "",
            )
            .await;
        assert!(!fresh.is_error, "{}", fresh.content);

        let edit = EditFile::new(ws.clone());
        let two = json!({"path": "f.txt", "edits": [{"old_string": "uno", "new_string": "1"}, {"old_string": "dos", "new_string": "2"}]});
        let done = edit.execute(&two, "").await;
        assert!(
            !done.is_error && done.content.contains("2 replacement"),
            "{}",
            done.content
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "1\r\n2\r\n");
        let bad = json!({"path": "f.txt", "edits": [{"old_string": "1", "new_string": "one"}, {"old_string": "zzz", "new_string": "q"}]});
        assert!(edit.execute(&bad, "").await.is_error);
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "1\r\n2\r\n",
            "a failed call changes nothing"
        );
        std::fs::write(&file, "x x").unwrap();
        crate::files::guard::observe(&file);
        let all =
            json!({"path": "f.txt", "old_string": "x", "new_string": "y", "replace_all": true});
        assert!(!edit.execute(&all, "").await.is_error);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "y y");
        let _ = std::fs::remove_dir_all(ws.root());
    }
}
