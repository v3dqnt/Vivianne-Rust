//! The comb: where a subagent's whole answer and whole transcript are kept, so nothing it found is lost when what goes
//! back to the parent has to fit the parent's context. A long answer returns its first part and a pointer; the parent
//! reads the rest, in parts, with `comb_read`. One folder per subagent under `~/.viv/agent/comb/<thread>/<id>/`, only
//! readable from the conversation that started it.

use std::path::PathBuf;

use async_trait::async_trait;
use serde_json::{Value, json};
use vivianne_core::Message;
use vivianne_tools::{Tool, ToolResult};

use super::caller;

/// How much of a kept text one read returns: the same as what a subagent may hand back at once.
pub const PART_CHARS: usize = 30_000;

fn safe(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(80)
        .collect()
}

fn root() -> PathBuf {
    if cfg!(test) {
        return std::env::temp_dir().join(format!("viv-comb-test-{}", std::process::id()));
    }
    vivianne_ai::paths::viv_home_path(&["agent", "comb"])
}

fn folder(thread: &str, id: &str) -> PathBuf {
    root().join(safe(thread)).join(safe(id))
}

/// Keeps `answer` and `transcript` for the subagent `id` of `thread`. Failing to keep is logged, not fatal: the parent
/// still gets the first part.
pub fn keep(thread: &str, id: &str, answer: &str, transcript: &[Message]) -> bool {
    let dir = folder(thread, id);
    let kept = std::fs::create_dir_all(&dir)
        .and_then(|()| std::fs::write(dir.join("answer.md"), answer))
        .and_then(|()| {
            let text = serde_json::to_string(transcript).unwrap_or_default();
            std::fs::write(dir.join("transcript.json"), text)
        });
    if let Err(e) = &kept {
        eprintln!("[comb] could not keep {id}: {e}");
    }
    kept.is_ok()
}

/// What goes back to the parent for a whole `answer`: all of it when it fits, else its first part and how to read the
/// rest. The whole answer and transcript are kept either way.
pub fn hand_back(thread: &str, id: &str, answer: &str, transcript: &[Message]) -> String {
    let kept = keep(thread, id, answer, transcript);
    let total = answer.chars().count();
    if total <= PART_CHARS {
        return answer.to_owned();
    }
    let first: String = answer.chars().take(PART_CHARS).collect();
    let parts = total.div_ceil(PART_CHARS);
    if kept {
        format!(
            "{first}\n… (part 1 of {parts}; the whole answer is {total} characters. Read the rest with comb_read {{ \"id\": \"{id}\", \"part\": 2 }}, or its full transcript with \"what\": \"transcript\".)"
        )
    } else {
        format!("{first}\n… (the rest is left out)")
    }
}

/// Part `part` (from 1) of what was kept for `id` in `thread`.
///
/// # Errors
/// Nothing kept under that id in this conversation, or a part past the end.
pub fn read(thread: &str, id: &str, transcript: bool, part: usize) -> Result<String, String> {
    let file = folder(thread, id).join(if transcript {
        "transcript.json"
    } else {
        "answer.md"
    });
    let text = std::fs::read_to_string(&file)
        .map_err(|_| format!("nothing kept for '{id}' in this conversation"))?;
    let total = text.chars().count();
    let parts = total.div_ceil(PART_CHARS).max(1);
    if part == 0 || part > parts {
        return Err(format!("'{id}' has {parts} part(s)"));
    }
    let body: String = text
        .chars()
        .skip((part - 1) * PART_CHARS)
        .take(PART_CHARS)
        .collect();
    Ok(if parts > 1 {
        format!("{body}\n… (part {part} of {parts})")
    } else {
        body
    })
}

/// `comb_read`: the rest of a subagent's answer, or its whole transcript, in parts.
#[derive(Debug, Default)]
pub struct CombRead;

#[async_trait]
impl Tool for CombRead {
    #[allow(clippy::unnecessary_literal_bound)]
    fn name(&self) -> &str {
        "comb_read"
    }

    fn definition(&self) -> Option<Value> {
        Some(json!({
            "name": "comb_read",
            "description": "Read what a subagent of this conversation found, in full: the rest of a long answer, or its whole transcript. Use it when an answer says it continues.",
            "parameters": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "The subagent's id, as its answer names it." },
                    "part": { "type": "integer", "description": "Which part, from 1. Default 1." },
                    "what": { "type": "string", "enum": ["answer", "transcript"], "description": "Default answer." }
                },
                "required": ["id"]
            }
        }))
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let Some(caller) = caller() else {
            return ToolResult::failure("no conversation to look in.");
        };
        let Some(id) = args["id"].as_str() else {
            return ToolResult::failure("id is required.");
        };
        let part = args["part"]
            .as_u64()
            .map_or(1, |p| usize::try_from(p).unwrap_or(usize::MAX));
        let transcript = args["what"].as_str() == Some("transcript");
        match read(&caller.thread, id, transcript, part) {
            Ok(text) => ToolResult::ok(text),
            Err(why) => ToolResult::failure(why),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_answer_comes_back_in_part_and_the_rest_is_read_whole_from_its_own_conversation_only()
    {
        let answer: String = "a".repeat(PART_CHARS) + &"b".repeat(10);
        let back = hand_back("thread-1", "agent-1", &answer, &[]);
        assert!(
            back.contains("part 1 of 2") && back.contains("comb_read"),
            "{}",
            &back[back.len() - 200..]
        );
        assert_eq!(
            read("thread-1", "agent-1", false, 2)
                .expect("part 2")
                .split('\n')
                .next(),
            Some("bbbbbbbbbb")
        );
        assert!(
            read("thread-2", "agent-1", false, 1).is_err(),
            "another conversation can't read it"
        );
        assert!(read("thread-1", "agent-1", false, 3).is_err());
        assert_eq!(hand_back("thread-1", "agent-2", "short", &[]), "short");
        assert_eq!(read("thread-1", "agent-2", true, 1).as_deref(), Ok("[]"));
    }
}
