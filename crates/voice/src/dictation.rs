//! Dictation: words appear in the composer while the person speaks. It uses a realtime *transcription* session: audio
//! goes in, transcripts come out, nothing answers back. Wire shapes are from OpenAI's Realtime reference
//! (`docs/plans/voice.md` says which were read verbatim and which were built from its schema).

use serde_json::{Value, json};

/// The transcription model used unless settings name another.
pub const DEFAULT_MODEL: &str = "gpt-4o-transcribe";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("not JSON")]
    NotJson,
    #[error("no event type")]
    NoType,
}

/// What the service said, reduced to what dictation needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    /// More words of an utterance still being transcribed.
    Delta {
        item: String,
        text: String,
    },
    /// The final words of an utterance.
    Done {
        item: String,
        text: String,
    },
    /// Audio was taken into an utterance (its words are on the way).
    Committed {
        item: String,
    },
    Failed {
        code: String,
        message: String,
    },
    /// Anything else (acknowledgements, speech edges): nothing to do.
    Other,
}

#[must_use]
pub fn session_update(model: &str, language: Option<&str>) -> Value {
    let mut transcription = json!({ "model": model });
    if let Some(language) = language {
        transcription["language"] = json!(language);
    }
    json!({
        "type": "session.update",
        "session": {
            "type": "transcription",
            "audio": { "input": {
                "format": { "type": "audio/pcm", "rate": 24000 },
                "transcription": transcription,
                "turn_detection": { "type": "server_vad" }
            } }
        }
    })
}

#[must_use]
pub fn append_audio(base64: &str) -> Value {
    json!({ "type": "input_audio_buffer.append", "audio": base64 })
}

#[must_use]
pub fn commit() -> Value {
    json!({ "type": "input_audio_buffer.commit" })
}

pub fn parse(json: &str) -> Result<Heard, ParseError> {
    let event: Value = serde_json::from_str(json).map_err(|_| ParseError::NotJson)?;
    let kind = event
        .get("type")
        .and_then(Value::as_str)
        .ok_or(ParseError::NoType)?;
    let text = |field: &str| {
        event
            .get(field)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    Ok(match kind {
        "conversation.item.input_audio_transcription.delta" => Heard::Delta {
            item: text("item_id"),
            text: text("delta"),
        },
        "conversation.item.input_audio_transcription.completed" => Heard::Done {
            item: text("item_id"),
            text: text("transcript"),
        },
        "input_audio_buffer.committed" => Heard::Committed {
            item: text("item_id"),
        },
        "error" => {
            let error = event.get("error").unwrap_or(&Value::Null);
            let field = |name: &str| {
                error
                    .get(name)
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned()
            };
            Heard::Failed {
                code: field("code"),
                message: field("message"),
            }
        }
        _ => Heard::Other,
    })
}

#[derive(Debug)]
struct Item {
    id: String,
    text: String,
    done: bool,
}

/// The words so far, and whether the service is done with what was said.
#[derive(Debug, Default)]
pub struct Dictation {
    items: Vec<Item>,
    finishing: bool,
    commit_answered: bool,
    error: Option<String>,
}

impl Dictation {
    #[must_use]
    pub fn new() -> Dictation {
        Dictation::default()
    }

    fn item(&mut self, id: &str) -> &mut Item {
        if let Some(at) = self.items.iter().position(|i| i.id == id) {
            return &mut self.items[at];
        }
        self.items.push(Item {
            id: id.to_owned(),
            text: String::new(),
            done: false,
        });
        let last = self.items.len() - 1;
        &mut self.items[last]
    }

    pub fn hear(&mut self, heard: Heard) {
        match heard {
            Heard::Delta { item, text } => self.item(&item).text.push_str(&text),
            Heard::Done { item, text } => {
                let item = self.item(&item);
                item.text = text;
                item.done = true;
            }
            Heard::Committed { item } => {
                self.item(&item);
                self.commit_answered = true;
            }
            Heard::Failed { code, message } => {
                if code.contains("commit_empty") {
                    self.commit_answered = true;
                } else {
                    self.error = Some(message);
                }
            }
            Heard::Other => {}
        }
    }

    /// Everything said so far, in order, as one line of text.
    #[must_use]
    pub fn text(&self) -> String {
        let parts: Vec<&str> = self
            .items
            .iter()
            .map(|i| i.text.trim())
            .filter(|t| !t.is_empty())
            .collect();
        parts.join(" ")
    }

    /// The person stopped: the event that takes in whatever audio is still waiting.
    pub fn finish(&mut self) -> Value {
        self.finishing = true;
        commit()
    }

    /// Stopped and nothing more is coming: the draft is final.
    #[must_use]
    pub fn settled(&self) -> bool {
        self.error.is_some()
            || (self.finishing && self.commit_answered && self.items.iter().all(|i| i.done))
    }

    /// Why dictation stopped early, if it did.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delta(item: &str, text: &str) -> Heard {
        Heard::Delta {
            item: item.into(),
            text: text.into(),
        }
    }

    fn done(item: &str, text: &str) -> Heard {
        Heard::Done {
            item: item.into(),
            text: text.into(),
        }
    }

    #[test]
    fn the_session_asks_for_transcription_only_at_24khz() {
        assert_eq!(
            session_update("gpt-4o-transcribe", Some("en")),
            json!({
                "type": "session.update",
                "session": {
                    "type": "transcription",
                    "audio": { "input": {
                        "format": { "type": "audio/pcm", "rate": 24000 },
                        "transcription": { "model": "gpt-4o-transcribe", "language": "en" },
                        "turn_detection": { "type": "server_vad" }
                    } }
                }
            })
        );
        let any = session_update("m", None);
        assert!(
            any["session"]["audio"]["input"]["transcription"]
                .get("language")
                .is_none()
        );
    }

    #[test]
    fn audio_goes_up_in_append_events_and_a_commit_ends_the_buffer() {
        assert_eq!(
            append_audio("AAAA"),
            json!({"type": "input_audio_buffer.append", "audio": "AAAA"})
        );
        assert_eq!(commit(), json!({"type": "input_audio_buffer.commit"}));
    }

    #[test]
    fn what_the_service_says_is_read_into_what_dictation_needs() {
        let said = |v: Value| parse(&v.to_string()).expect("parses");
        assert_eq!(
            said(
                json!({"type": "conversation.item.input_audio_transcription.delta", "item_id": "i1", "content_index": 0, "delta": "Hel"})
            ),
            delta("i1", "Hel")
        );
        assert_eq!(
            said(
                json!({"type": "conversation.item.input_audio_transcription.completed", "item_id": "i1", "content_index": 0, "transcript": "Hello"})
            ),
            done("i1", "Hello")
        );
        assert_eq!(
            said(json!({"type": "input_audio_buffer.committed", "item_id": "i2"})),
            Heard::Committed { item: "i2".into() }
        );
        assert_eq!(
            said(
                json!({"type": "error", "error": {"type": "invalid_request_error", "code": "invalid_api_key", "message": "bad key"}})
            ),
            Heard::Failed {
                code: "invalid_api_key".into(),
                message: "bad key".into()
            }
        );
        assert_eq!(
            said(json!({"type": "session.updated", "session": {}})),
            Heard::Other
        );
        assert_eq!(parse("not json"), Err(ParseError::NotJson));
        assert_eq!(parse("{}"), Err(ParseError::NoType));
    }

    #[test]
    fn words_grow_as_deltas_arrive_and_the_final_text_replaces_them() {
        let mut d = Dictation::new();
        d.hear(delta("i1", "Hel"));
        d.hear(delta("i1", "lo"));
        assert_eq!(d.text(), "Hello");
        d.hear(done("i1", "Hello there"));
        assert_eq!(d.text(), "Hello there");
    }

    #[test]
    fn utterances_join_in_the_order_they_began_with_one_space() {
        let mut d = Dictation::new();
        d.hear(delta("i1", "first"));
        d.hear(delta("i2", " second"));
        d.hear(done("i1", "first one."));
        d.hear(done("i2", "second one."));
        assert_eq!(d.text(), "first one. second one.");
    }

    #[test]
    fn stopping_waits_for_words_still_on_the_way() {
        let mut d = Dictation::new();
        d.hear(delta("i1", "almost"));
        assert_eq!(d.finish(), commit());
        assert!(!d.settled());
        d.hear(Heard::Committed { item: "i2".into() });
        d.hear(done("i1", "almost done"));
        assert!(!d.settled(), "the committed audio's words have not come");
        d.hear(done("i2", "the end"));
        assert!(d.settled());
        assert_eq!(d.text(), "almost done the end");
    }

    #[test]
    fn nothing_left_to_commit_is_not_a_failure() {
        let mut d = Dictation::new();
        d.hear(done("i1", "all said"));
        d.finish();
        d.hear(Heard::Failed {
            code: "input_audio_buffer_commit_empty".into(),
            message: "empty".into(),
        });
        assert!(d.settled());
        assert_eq!(d.error(), None);
        assert_eq!(d.text(), "all said");
    }

    #[test]
    fn a_real_failure_stops_dictation_and_says_why() {
        let mut d = Dictation::new();
        d.hear(delta("i1", "hi"));
        d.hear(Heard::Failed {
            code: "invalid_api_key".into(),
            message: "bad key".into(),
        });
        assert!(d.settled());
        assert_eq!(d.error(), Some("bad key"));
        assert_eq!(d.text(), "hi");
    }
}
