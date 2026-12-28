//! Supabase Realtime speaks Phoenix channels, version 2: every frame is a JSON array
//! `[join_ref, ref, topic, event, payload]`. This is the encoder and the decoder, nothing more. The decoder reads bytes
//! from the network, so it is tested with hostile input (R3.2).

use serde_json::{Value, json};

/// The most one frame may weigh. Supabase allows more; a project's channel never needs it.
pub const MAX_FRAME: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub join_ref: Option<String>,
    pub reference: Option<String>,
    pub topic: String,
    pub event: String,
    pub payload: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bad {
    TooLarge,
    NotAFrame,
}

/// Reads one text frame.
///
/// # Errors
/// Too large, or not a five-element array of the right kinds.
pub fn parse(text: &str) -> Result<Frame, Bad> {
    if text.len() > MAX_FRAME {
        return Err(Bad::TooLarge);
    }
    let Ok(Value::Array(parts)) = serde_json::from_str::<Value>(text) else {
        return Err(Bad::NotAFrame);
    };
    let [join_ref, reference, topic, event, payload] =
        <[Value; 5]>::try_from(parts).map_err(|_| Bad::NotAFrame)?;
    let optional = |v: &Value| match v {
        Value::Null => Ok(None),
        Value::String(s) if s.len() <= 64 => Ok(Some(s.clone())),
        _ => Err(Bad::NotAFrame),
    };
    let word = |v: &Value| match v {
        Value::String(s) if s.len() <= 512 => Ok(s.clone()),
        _ => Err(Bad::NotAFrame),
    };
    Ok(Frame {
        join_ref: optional(&join_ref)?,
        reference: optional(&reference)?,
        topic: word(&topic)?,
        event: word(&event)?,
        payload,
    })
}

impl Frame {
    #[must_use]
    pub fn to_text(&self) -> String {
        json!([
            self.join_ref,
            self.reference,
            self.topic,
            self.event,
            self.payload
        ])
        .to_string()
    }

    /// For a `phx_reply`: whether it says `ok`, and the reason when it does not.
    #[must_use]
    pub fn reply(&self) -> Option<Result<(), String>> {
        if self.event != "phx_reply" {
            return None;
        }
        let status = self
            .payload
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("");
        if status == "ok" {
            return Some(Ok(()));
        }
        let reason = self
            .payload
            .pointer("/response/reason")
            .and_then(Value::as_str)
            .unwrap_or("the server refused");
        Some(Err(reason.chars().take(200).collect()))
    }
}

/// The wire topic of a channel: `realtime:` and its name.
#[must_use]
pub fn topic_of(channel: &str) -> String {
    format!("realtime:{channel}")
}

fn frame(join_ref: &str, reference: &str, topic: &str, event: &str, payload: Value) -> Frame {
    Frame {
        join_ref: Some(join_ref.to_owned()),
        reference: Some(reference.to_owned()),
        topic: topic.to_owned(),
        event: event.to_owned(),
        payload,
    }
}

/// Joins a private channel, with presence on when there is a key to be present as.
#[must_use]
pub fn join(topic: &str, join_ref: &str, token: &str, presence_key: &str) -> Frame {
    let config = json!({
        "broadcast": { "ack": false, "self": false },
        "presence": { "enabled": !presence_key.is_empty(), "key": presence_key },
        "postgres_changes": [],
        "private": true,
    });
    frame(
        join_ref,
        join_ref,
        topic,
        "phx_join",
        json!({ "config": config, "access_token": token }),
    )
}

#[must_use]
pub fn heartbeat(reference: &str) -> Frame {
    Frame {
        join_ref: None,
        reference: Some(reference.to_owned()),
        topic: "phoenix".to_owned(),
        event: "heartbeat".to_owned(),
        payload: json!({}),
    }
}

/// A new token for a channel already joined. The server answers nothing when it works and closes the channel when not.
#[must_use]
pub fn access_token(topic: &str, join_ref: &str, reference: &str, token: &str) -> Frame {
    frame(
        join_ref,
        reference,
        topic,
        "access_token",
        json!({ "access_token": token }),
    )
}

#[must_use]
pub fn broadcast(
    topic: &str,
    join_ref: &str,
    reference: &str,
    event: &str,
    payload: &Value,
) -> Frame {
    frame(
        join_ref,
        reference,
        topic,
        "broadcast",
        json!({ "type": "broadcast", "event": event, "payload": payload }),
    )
}

/// Says what this agent is doing, to everyone on the channel.
#[must_use]
pub fn track(topic: &str, join_ref: &str, reference: &str, payload: &Value) -> Frame {
    frame(
        join_ref,
        reference,
        topic,
        "presence",
        json!({ "type": "presence", "event": "track", "payload": payload }),
    )
}

#[must_use]
pub fn leave(topic: &str, join_ref: &str, reference: &str) -> Frame {
    frame(join_ref, reference, topic, "phx_leave", json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_join_with_no_key_asks_for_no_presence() {
        let quiet = join("realtime:person:u", "1", "tok", "").to_text();
        assert!(quiet.contains(r#""enabled":false"#) && quiet.contains(r#""private":true"#));
    }

    #[test]
    fn frames_round_trip_and_match_the_documented_shapes() {
        let beat = heartbeat("26");
        assert_eq!(beat.to_text(), r#"[null,"26","phoenix","heartbeat",{}]"#);
        assert_eq!(parse(&beat.to_text()), Ok(beat));
        let refresh = access_token("realtime:project:p1", "10", "1", "tok");
        assert_eq!(
            refresh.to_text(),
            r#"["10","1","realtime:project:p1","access_token",{"access_token":"tok"}]"#
        );
        let joined = join("realtime:project:p1", "1", "tok", "agent-1");
        assert_eq!(
            joined.payload.pointer("/config/private"),
            Some(&Value::Bool(true))
        );
        assert_eq!(
            joined
                .payload
                .pointer("/config/presence/key")
                .and_then(Value::as_str),
            Some("agent-1")
        );
        assert_eq!(parse(&joined.to_text()), Ok(joined));
    }

    #[test]
    fn a_reply_says_ok_or_why_not() {
        let ok = parse(r#"["1","1","realtime:p","phx_reply",{"status":"ok","response":{}}]"#);
        assert_eq!(ok.map(|f| f.reply()), Ok(Some(Ok(()))));
        let no = parse(
            r#"["1","1","realtime:p","phx_reply",{"status":"error","response":{"reason":"TooManyChannels: x"}}]"#,
        );
        assert_eq!(
            no.map(|f| f.reply()),
            Ok(Some(Err("TooManyChannels: x".to_owned())))
        );
        assert_eq!(heartbeat("1").reply(), None);
    }

    #[test]
    fn hostile_frames_are_refused_not_trusted() {
        assert_eq!(parse(&"a".repeat(MAX_FRAME + 1)), Err(Bad::TooLarge));
        for bad in [
            "",
            "{",
            "{}",
            "[]",
            "[1,2,3,4,5]",
            r#"[null,null,"t","e"]"#,
            r#"[null,null,"t","e",1,2]"#,
            r#"[null,null,5,"e",{}]"#,
            r#"[{},null,"t","e",{}]"#,
            "null",
        ] {
            assert_eq!(parse(bad), Err(Bad::NotAFrame), "{bad}");
        }
        let long = format!(r#"[null,"{}","t","e",{{}}]"#, "9".repeat(65));
        assert_eq!(parse(&long), Err(Bad::NotAFrame));
        let deep = format!("{}1{}", "[".repeat(10_000), "]".repeat(10_000));
        assert_eq!(parse(&deep), Err(Bad::NotAFrame));
    }
}
