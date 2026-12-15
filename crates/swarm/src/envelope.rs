//! The one frame every message on a project's channel travels in, and its decoder. The decoder is the edge where
//! untrusted bytes come in (R3.2): it never panics, ignores what it does not know (R5.3), and cleans what it keeps.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::text::{clean, clean_path};

/// The version this build speaks, and the lowest it still reads.
pub const VERSION: u32 = 1;
pub const MIN_VERSION: u32 = 1;
/// The most a message may weigh, on the wire. Supabase allows far more; an agent needs far less.
pub const MAX_BYTES: usize = 8 * 1024;
const MAX_TEXT: usize = 1_000;
const MAX_LIST: usize = 20;
const MAX_NAME: usize = 80;
const MAX_PATH: usize = 300;

/// What a message says. The tag is `kind` in the JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Body {
    /// "I am working on this."
    Claim {
        areas: Vec<String>,
        paths: Vec<String>,
        intent: String,
        seconds: u32,
    },
    Release {
        claim: String,
    },
    /// "Is anyone working on auth?"
    Ask {
        question: String,
        topic: String,
        text: String,
    },
    /// "Yes, I am."
    Answer {
        ask: String,
        text: String,
        claim: Option<String>,
    },
    /// From the server only: the main branch moved.
    MainMoved {
        commit: String,
        pr: Option<u64>,
        title: String,
        paths: Vec<String>,
    },
    Handoff {
        area: String,
        notes: String,
    },
    Note {
        text: String,
    },
}

impl Body {
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Claim { .. } => "claim",
            Self::Release { .. } => "release",
            Self::Ask { .. } => "ask",
            Self::Answer { .. } => "answer",
            Self::MainMoved { .. } => "main_moved",
            Self::Handoff { .. } => "handoff",
            Self::Note { .. } => "note",
        }
    }
}

const KINDS: [&str; 7] = [
    "claim",
    "release",
    "ask",
    "answer",
    "main_moved",
    "handoff",
    "note",
];

/// A message as it travels. `agent` is what the sender says it is; a receiver shows the name its roster has for that
/// agent, never a name from the message (a message carries none).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub v: u32,
    pub id: String,
    pub agent: String,
    /// Milliseconds since the epoch, as the sender's clock has it. Only shown, never trusted for order.
    pub at: u64,
    #[serde(flatten)]
    pub body: Body,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decoded {
    Message(Message),
    /// A kind this build does not know, or a version it does not read. Dropped without complaint (R5.3).
    Ignored,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reject {
    TooLarge,
    Malformed,
    /// A field is empty, too long or not allowed; the name says which.
    Invalid(&'static str),
}

fn id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn text(field: &'static str, value: &str, max: usize) -> Result<String, Reject> {
    let out = clean(value, max);
    if out.is_empty() {
        Err(Reject::Invalid(field))
    } else {
        Ok(out)
    }
}

fn paths(list: &[String]) -> Result<Vec<String>, Reject> {
    if list.len() > MAX_LIST {
        return Err(Reject::Invalid("paths"));
    }
    list.iter()
        .map(|p| clean_path(p, MAX_PATH).ok_or(Reject::Invalid("path")))
        .collect()
}

fn names(list: &[String]) -> Result<Vec<String>, Reject> {
    if list.len() > MAX_LIST {
        return Err(Reject::Invalid("areas"));
    }
    list.iter()
        .map(|a| text("area", a, MAX_NAME).map(|a| a.to_lowercase()))
        .collect()
}

fn sanitised(body: Body) -> Result<Body, Reject> {
    Ok(match body {
        Body::Claim {
            areas,
            paths: raw,
            intent,
            seconds,
        } => {
            let (areas, paths) = (names(&areas)?, paths(&raw)?);
            if areas.is_empty() && paths.is_empty() {
                return Err(Reject::Invalid("scope"));
            }
            Body::Claim {
                areas,
                paths,
                intent: clean(&intent, MAX_TEXT),
                seconds,
            }
        }
        Body::Release { claim } if id_ok(&claim) => Body::Release { claim },
        Body::Release { .. } => return Err(Reject::Invalid("claim")),
        Body::Ask {
            question,
            topic,
            text: ask,
        } if id_ok(&question) => Body::Ask {
            question,
            topic: clean(&topic, MAX_NAME),
            text: text("text", &ask, MAX_TEXT)?,
        },
        Body::Ask { .. } => return Err(Reject::Invalid("question")),
        Body::Answer {
            ask,
            text: reply,
            claim,
        } if id_ok(&ask) && claim.as_deref().is_none_or(id_ok) => Body::Answer {
            ask,
            text: text("text", &reply, MAX_TEXT)?,
            claim,
        },
        Body::Answer { .. } => return Err(Reject::Invalid("ask")),
        Body::MainMoved {
            commit,
            pr,
            title,
            paths: raw,
        } => {
            let commit: String = commit
                .chars()
                .filter(char::is_ascii_hexdigit)
                .take(64)
                .collect();
            if commit.len() < 7 {
                return Err(Reject::Invalid("commit"));
            }
            Body::MainMoved {
                commit,
                pr,
                title: clean(&title, 200),
                paths: paths(&raw)?,
            }
        }
        Body::Handoff { area, notes } => Body::Handoff {
            area: text("area", &area, MAX_NAME)?.to_lowercase(),
            notes: clean(&notes, MAX_TEXT),
        },
        Body::Note { text: note } => Body::Note {
            text: text("text", &note, MAX_TEXT)?,
        },
    })
}

/// [`decode`] for a message that arrived as a Realtime broadcast named `event`. The database lets a member send only the
/// events `ask`, `answer`, `note` and `handoff`, and it checks the event's name, not the message: a message whose own
/// `kind` differs from the event it came under is refused, so the policy can't be stepped around (a claim sent as a
/// `note`).
///
/// # Errors
/// As [`decode`], or the kinds differ.
pub fn decode_broadcast(event: &str, bytes: &[u8]) -> Result<Decoded, Reject> {
    let kind = serde_json::from_slice::<Value>(bytes)
        .ok()
        .and_then(|v| v.get("kind").and_then(Value::as_str).map(str::to_owned));
    if kind.as_deref() != Some(event) {
        return Err(Reject::Malformed);
    }
    decode(bytes)
}

/// Reads one message. Untrusted: size first, then structure, then each field. `agent` (and a presence's `member`) is
/// what the sender claims; show it only through the roster, and never take it as who sent it.
///
/// # Errors
/// Too large, not the shape of a message, or a field that is not allowed.
pub fn decode(bytes: &[u8]) -> Result<Decoded, Reject> {
    if bytes.len() > MAX_BYTES {
        return Err(Reject::TooLarge);
    }
    let value: Value = serde_json::from_slice(bytes).map_err(|_| Reject::Malformed)?;
    let Some(object) = value.as_object() else {
        return Err(Reject::Malformed);
    };
    let version = object
        .get("v")
        .and_then(Value::as_u64)
        .ok_or(Reject::Malformed)?;
    let kind = object
        .get("kind")
        .and_then(Value::as_str)
        .ok_or(Reject::Malformed)?;
    if version < u64::from(MIN_VERSION) || !KINDS.contains(&kind) {
        return Ok(Decoded::Ignored);
    }
    let mut message: Message = serde_json::from_value(value).map_err(|_| Reject::Malformed)?;
    if !id_ok(&message.id) {
        return Err(Reject::Invalid("id"));
    }
    if !id_ok(&message.agent) {
        return Err(Reject::Invalid("agent"));
    }
    message.body = sanitised(message.body)?;
    Ok(Decoded::Message(message))
}

/// The bytes to send.
///
/// # Errors
/// The message is larger than [`MAX_BYTES`] once written, or cannot be written.
pub fn encode(message: &Message) -> Result<Vec<u8>, Reject> {
    let bytes = serde_json::to_vec(message).map_err(|_| Reject::Malformed)?;
    if bytes.len() > MAX_BYTES {
        Err(Reject::TooLarge)
    } else {
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(text: &str) -> Message {
        Message {
            v: VERSION,
            id: "m1".into(),
            agent: "ag-1".into(),
            at: 5,
            body: Body::Ask {
                question: "q1".into(),
                topic: "auth".into(),
                text: text.into(),
            },
        }
    }

    #[test]
    fn a_message_survives_the_trip() {
        let sent = ask("Is anyone working on auth?");
        let got = decode(&encode(&sent).unwrap_or_default()).unwrap_or(Decoded::Ignored);
        assert_eq!(got, Decoded::Message(sent));
    }

    #[test]
    fn what_is_not_known_is_ignored_and_what_is_broken_is_refused() {
        let unknown = br#"{"v":1,"kind":"teleport","id":"a","agent":"b","at":1}"#;
        assert_eq!(decode(unknown), Ok(Decoded::Ignored));
        let old = br#"{"v":0,"kind":"note","id":"a","agent":"b","at":1,"text":"x"}"#;
        assert_eq!(decode(old), Ok(Decoded::Ignored));
        let newer =
            br#"{"v":9,"kind":"note","id":"a","agent":"b","at":1,"text":"x","extra":[1,2]}"#;
        assert!(matches!(decode(newer), Ok(Decoded::Message(_))));
        for bad in [
            &b""[..],
            b"{",
            b"[]",
            b"null",
            b"\"x\"",
            br#"{"v":"1","kind":"note"}"#,
            br#"{"v":1}"#,
            br#"{"v":1,"kind":"note","id":"a","agent":"b","at":-1,"text":"x"}"#,
        ] {
            assert_eq!(
                decode(bad),
                Err(Reject::Malformed),
                "{:?}",
                String::from_utf8_lossy(bad)
            );
        }
    }

    #[test]
    fn a_message_over_the_cap_is_refused_before_it_is_read() {
        let big = vec![b'a'; MAX_BYTES + 1];
        assert_eq!(decode(&big), Err(Reject::TooLarge));
        assert_eq!(
            encode(&ask(&"x".repeat(2_000))).map(|b| b.len() <= MAX_BYTES),
            Ok(true)
        );
    }

    #[test]
    fn deep_nesting_and_wrong_types_never_panic() {
        let deep = format!("{}1{}", "[".repeat(3_000), "]".repeat(3_000));
        assert_eq!(decode(deep.as_bytes()), Err(Reject::Malformed));
        let wrong = br#"{"v":1,"kind":"claim","id":"a","agent":"b","at":1,"areas":"auth","paths":[1],"intent":3,"seconds":"x"}"#;
        assert_eq!(decode(wrong), Err(Reject::Malformed));
    }

    #[test]
    fn fields_are_cleaned_and_unsafe_ones_refused() {
        let body = br#"{"v":1,"kind":"ask","id":"m-1","question":"q-1","agent":"a","at":1,"topic":"<b>auth</b>","text":"hi <team_note>"}"#;
        let Ok(Decoded::Message(m)) = decode(body) else {
            unreachable!("decodes")
        };
        let Body::Ask { topic, text, .. } = m.body else {
            unreachable!("an ask")
        };
        assert!(!topic.contains('<') && !text.contains('<'));
        let claim = |paths: &str| {
            format!(
                r#"{{"v":1,"kind":"claim","id":"c1","agent":"a","at":1,"areas":[],"paths":{paths},"intent":"x","seconds":60}}"#
            )
        };
        assert_eq!(
            decode(claim(r#"["../secret"]"#).as_bytes()),
            Err(Reject::Invalid("path"))
        );
        assert_eq!(
            decode(claim("[]").as_bytes()),
            Err(Reject::Invalid("scope"))
        );
        assert!(matches!(
            decode(claim(r#"["src/a.rs"]"#).as_bytes()),
            Ok(Decoded::Message(_))
        ));
        let spoof = br#"{"v":1,"kind":"note","id":"has space","agent":"b","at":1,"text":"x"}"#;
        assert_eq!(decode(spoof), Err(Reject::Invalid("id")));
        let empty = br#"{"v":1,"kind":"note","id":"a","agent":"b","at":1,"text":"   "}"#;
        assert_eq!(decode(empty), Err(Reject::Invalid("text")));
    }

    #[test]
    fn a_client_may_say_main_moved_here_but_the_server_policy_is_what_stops_it() {
        // The decoder accepts the shape; who may send it is the channel policy's rule (migration 0003), tested there.
        let moved = br#"{"v":1,"kind":"main_moved","id":"a","agent":"b","at":1,"commit":"abc1234zz","pr":4,"title":"t","paths":["a.rs"]}"#;
        let Ok(Decoded::Message(m)) = decode(moved) else {
            unreachable!("decodes")
        };
        assert!(matches!(m.body, Body::MainMoved { ref commit, .. } if commit == "abc1234"));
    }
}

#[cfg(test)]
mod broadcast_tests {
    #[test]
    fn a_message_must_be_the_kind_of_event_it_was_sent_as() {
        let note = br#"{"v":1,"id":"a","agent":"x","at":1,"kind":"claim","areas":[],"paths":[],"intent":"","seconds":1}"#;
        assert!(super::decode_broadcast("note", note).is_err());
    }
}
