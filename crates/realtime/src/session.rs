//! One channel's life as a state machine: open, join, heartbeat, refresh the token before it runs out, reconnect with
//! backoff. No sockets and no clock reads (R1.5): the driver feeds it what happened and does what it says.

use serde_json::Value;

use crate::phoenix::{self, Frame};

/// Supabase wants a heartbeat at least every 25 seconds.
pub const HEARTBEAT_MS: u64 = 20_000;
/// A new token is asked for this long before the old one ends.
pub const REFRESH_BEFORE_MS: u64 = 60_000;
/// Waits before a reconnect: the client library's 1, 2, 5, 10 seconds, then longer so a refusal is not hammered.
const BACKOFF_MS: [u64; 6] = [1_000, 2_000, 5_000, 10_000, 30_000, 60_000];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Down,
    Connecting,
    Joined,
    Retrying { in_ms: u64, why: String },
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Opened,
    Closed,
    Text(String),
    Tick,
    Token { jwt: String, expires_at: u64 },
    TokenFailed,
    Track(Value),
    Broadcast { event: String, payload: Value },
    Stop,
}

/// What a person's agent hears from the channel.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Broadcast { event: String, payload: Value },
    PresenceState(Value),
    PresenceDiff { joins: Value, leaves: Value },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Output {
    Send(String),
    Deliver(Event),
    /// Fetch a fresh token and answer with [`Input::Token`] or [`Input::TokenFailed`].
    NeedToken,
    /// Open the socket after this long.
    Connect {
        after_ms: u64,
    },
    /// Close the socket now.
    Close,
    Status(Status),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Down,
    Waiting,
    Joining,
    Joined,
}

#[derive(Debug)]
pub struct Session {
    topic: String,
    key: String,
    phase: Phase,
    counter: u64,
    join_ref: String,
    token: Option<(String, u64)>,
    attempts: usize,
    beat: Option<(String, u64)>,
    last_beat: u64,
    refreshing: bool,
    tracked: Option<Value>,
    now: u64,
}

impl Session {
    #[must_use]
    pub fn new(channel: &str, presence_key: &str) -> Self {
        Self {
            topic: phoenix::topic_of(channel),
            key: presence_key.to_owned(),
            phase: Phase::Down,
            counter: 0,
            join_ref: String::new(),
            token: None,
            attempts: 0,
            beat: None,
            last_beat: 0,
            refreshing: false,
            tracked: None,
            now: 0,
        }
    }

    #[must_use]
    pub fn joined(&self) -> bool {
        self.phase == Phase::Joined
    }

    /// The first output: open the socket.
    #[must_use]
    pub fn start(&mut self, now: u64) -> Vec<Output> {
        self.now = now;
        self.phase = Phase::Waiting;
        vec![
            Output::Status(Status::Connecting),
            Output::Connect { after_ms: 0 },
        ]
    }

    fn next_ref(&mut self) -> String {
        self.counter += 1;
        self.counter.to_string()
    }

    fn retry(&mut self, why: &str) -> Vec<Output> {
        self.phase = Phase::Waiting;
        self.beat = None;
        self.refreshing = false;
        let in_ms = BACKOFF_MS[self.attempts.min(BACKOFF_MS.len() - 1)];
        self.attempts += 1;
        vec![
            Output::Close,
            Output::Status(Status::Retrying {
                in_ms,
                why: why.chars().take(200).collect(),
            }),
            Output::Connect { after_ms: in_ms },
        ]
    }

    fn token_fresh(&self) -> bool {
        self.token
            .as_ref()
            .is_some_and(|(_, ends)| *ends > self.now + REFRESH_BEFORE_MS / 2)
    }

    fn send_join(&mut self) -> Vec<Output> {
        let Some((jwt, _)) = self.token.clone() else {
            return vec![Output::NeedToken];
        };
        self.phase = Phase::Joining;
        self.join_ref = self.next_ref();
        vec![Output::Send(
            phoenix::join(&self.topic, &self.join_ref, &jwt, &self.key).to_text(),
        )]
    }

    /// Feeds one thing that happened, at `now` (milliseconds). Returns what to do about it.
    pub fn step(&mut self, now: u64, input: Input) -> Vec<Output> {
        self.now = now;
        match input {
            Input::Opened => {
                self.last_beat = now;
                if self.token_fresh() {
                    self.send_join()
                } else {
                    vec![Output::NeedToken]
                }
            }
            Input::Closed => {
                if self.phase == Phase::Down {
                    Vec::new()
                } else {
                    self.retry("the connection closed")
                }
            }
            Input::Text(text) => self.read(&text),
            Input::Tick => self.tick(),
            Input::Token { jwt, expires_at } => {
                self.token = Some((jwt.clone(), expires_at));
                self.refreshing = false;
                match self.phase {
                    Phase::Waiting if self.join_ref.is_empty() || self.beat.is_none() => {
                        self.send_join()
                    }
                    Phase::Joined => {
                        let reference = self.next_ref();
                        vec![Output::Send(
                            phoenix::access_token(&self.topic, &self.join_ref, &reference, &jwt)
                                .to_text(),
                        )]
                    }
                    _ => Vec::new(),
                }
            }
            Input::TokenFailed => {
                self.refreshing = false;
                if self.phase == Phase::Joined {
                    Vec::new()
                } else {
                    self.retry("no sign-in token")
                }
            }
            Input::Track(payload) => {
                self.tracked = Some(payload.clone());
                if self.phase == Phase::Joined {
                    let reference = self.next_ref();
                    vec![Output::Send(
                        phoenix::track(&self.topic, &self.join_ref, &reference, &payload).to_text(),
                    )]
                } else {
                    Vec::new()
                }
            }
            Input::Broadcast { event, payload } => {
                if self.phase != Phase::Joined {
                    return Vec::new();
                }
                let reference = self.next_ref();
                vec![Output::Send(
                    phoenix::broadcast(&self.topic, &self.join_ref, &reference, &event, &payload)
                        .to_text(),
                )]
            }
            Input::Stop => {
                let mut out = Vec::new();
                if self.phase == Phase::Joined {
                    let reference = self.next_ref();
                    out.push(Output::Send(
                        phoenix::leave(&self.topic, &self.join_ref, &reference).to_text(),
                    ));
                }
                self.phase = Phase::Down;
                out.extend([Output::Close, Output::Status(Status::Stopped)]);
                out
            }
        }
    }

    fn tick(&mut self) -> Vec<Output> {
        if !matches!(self.phase, Phase::Joined | Phase::Joining) {
            return Vec::new();
        }
        let mut out = Vec::new();
        if let Some((_, sent)) = &self.beat {
            if self.now.saturating_sub(*sent) >= HEARTBEAT_MS {
                return self.retry("the server stopped answering");
            }
        } else if self.now.saturating_sub(self.last_beat) >= HEARTBEAT_MS {
            let reference = self.next_ref();
            self.beat = Some((reference.clone(), self.now));
            self.last_beat = self.now;
            out.push(Output::Send(phoenix::heartbeat(&reference).to_text()));
        }
        let ending = self
            .token
            .as_ref()
            .is_none_or(|(_, ends)| *ends <= self.now + REFRESH_BEFORE_MS);
        if self.phase == Phase::Joined && ending && !self.refreshing {
            self.refreshing = true;
            out.push(Output::NeedToken);
        }
        out
    }

    fn read(&mut self, text: &str) -> Vec<Output> {
        // What cannot be read is not a reason to hang up; the server may speak more than this build knows (R5.3).
        let Ok(frame) = phoenix::parse(text) else {
            return Vec::new();
        };
        if frame.topic == "phoenix" {
            if self
                .beat
                .as_ref()
                .is_some_and(|(r, _)| Some(r) == frame.reference.as_ref())
            {
                self.beat = None;
            }
            return Vec::new();
        }
        if frame.topic != self.topic {
            return Vec::new();
        }
        self.on_channel(&frame)
    }

    fn on_channel(&mut self, frame: &Frame) -> Vec<Output> {
        match frame.event.as_str() {
            "phx_reply"
                if frame.reference.as_deref() == Some(self.join_ref.as_str())
                    && self.phase == Phase::Joining =>
            {
                match frame.reply() {
                    Some(Ok(())) => {
                        self.phase = Phase::Joined;
                        self.attempts = 0;
                        let mut out = vec![Output::Status(Status::Joined)];
                        if let Some(payload) = self.tracked.clone() {
                            let reference = self.next_ref();
                            out.push(Output::Send(
                                phoenix::track(&self.topic, &self.join_ref, &reference, &payload)
                                    .to_text(),
                            ));
                        }
                        out
                    }
                    Some(Err(why)) => self.retry(&why),
                    None => Vec::new(),
                }
            }
            "phx_error" | "phx_close" => self.retry("the channel closed"),
            "broadcast" => {
                let event = frame
                    .payload
                    .get("event")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let payload = frame.payload.get("payload").cloned().unwrap_or(Value::Null);
                if event.is_empty() {
                    Vec::new()
                } else {
                    vec![Output::Deliver(Event::Broadcast {
                        event: event.to_owned(),
                        payload,
                    })]
                }
            }
            "presence_state" => vec![Output::Deliver(Event::PresenceState(frame.payload.clone()))],
            "presence_diff" => vec![Output::Deliver(Event::PresenceDiff {
                joins: frame.payload.get("joins").cloned().unwrap_or(Value::Null),
                leaves: frame.payload.get("leaves").cloned().unwrap_or(Value::Null),
            })],
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TOPIC: &str = "realtime:project:p1";

    fn text(out: &[Output]) -> Vec<Frame> {
        out.iter()
            .filter_map(|o| {
                if let Output::Send(t) = o {
                    phoenix::parse(t).ok()
                } else {
                    None
                }
            })
            .collect()
    }

    fn reply(join_ref: &str, status: &str, reason: &str) -> Input {
        Input::Text(json!([join_ref, join_ref, TOPIC, "phx_reply", {"status": status, "response": {"reason": reason}}]).to_string())
    }

    /// A session that has opened, got a token and joined, at time 0.
    fn joined() -> Session {
        let mut s = Session::new("project:p1", "agent-1");
        let _ = s.start(0);
        assert_eq!(s.step(0, Input::Opened), vec![Output::NeedToken]);
        let sent = s.step(
            0,
            Input::Token {
                jwt: "t1".into(),
                expires_at: 600_000,
            },
        );
        assert_eq!(text(&sent)[0].event, "phx_join");
        s.step(1, reply("1", "ok", ""));
        assert!(s.joined());
        s
    }

    #[test]
    fn it_opens_asks_for_a_token_joins_and_is_joined() {
        let mut s = Session::new("project:p1", "agent-1");
        assert_eq!(
            s.start(0),
            vec![
                Output::Status(Status::Connecting),
                Output::Connect { after_ms: 0 }
            ]
        );
        assert_eq!(s.step(0, Input::Opened), vec![Output::NeedToken]);
        let frames = text(&s.step(
            0,
            Input::Token {
                jwt: "t1".into(),
                expires_at: 600_000,
            },
        ));
        assert_eq!(
            (
                frames[0].topic.as_str(),
                frames[0].payload["access_token"].as_str()
            ),
            (TOPIC, Some("t1"))
        );
        assert!(!s.joined());
        assert_eq!(
            s.step(5, reply("1", "ok", "")),
            vec![Output::Status(Status::Joined)]
        );
        assert!(s.joined());
    }

    #[test]
    fn a_refused_join_waits_longer_each_time_and_a_success_starts_over() {
        let mut s = Session::new("project:p1", "k");
        let _ = s.start(0);
        s.step(0, Input::Opened);
        let mut waits = Vec::new();
        for n in 0..7 {
            s.step(
                0,
                Input::Token {
                    jwt: "t".into(),
                    expires_at: 600_000,
                },
            );
            let out = s.step(
                0,
                reply(&(n + 1).to_string(), "error", "too_many_joins: slow down"),
            );
            let Some(Output::Connect { after_ms }) = out.last() else {
                unreachable!("a reconnect")
            };
            waits.push(*after_ms);
            s.step(0, Input::Opened);
        }
        assert_eq!(waits, [1_000, 2_000, 5_000, 10_000, 30_000, 60_000, 60_000]);
    }

    #[test]
    fn a_heartbeat_goes_out_every_twenty_seconds_and_a_silent_server_means_reconnect() {
        let mut s = joined();
        assert!(s.step(19_999, Input::Tick).is_empty());
        let out = s.step(20_000, Input::Tick);
        let beat = &text(&out)[0];
        assert_eq!(
            (beat.topic.as_str(), beat.event.as_str()),
            ("phoenix", "heartbeat")
        );
        let answer =
            json!([null, beat.reference, "phoenix", "phx_reply", {"status": "ok"}]).to_string();
        s.step(20_100, Input::Text(answer));
        assert!(!text(&s.step(40_000, Input::Tick)).is_empty());
        // The next one is never answered.
        let out = s.step(60_000, Input::Tick);
        assert!(matches!(
            out.as_slice(),
            [
                Output::Close,
                Output::Status(Status::Retrying { .. }),
                Output::Connect { .. }
            ]
        ));
    }

    #[test]
    fn the_token_is_refreshed_before_it_ends_and_sent_on_the_open_channel() {
        let mut s = joined();
        // The token ends at 600 s; a minute before, it is asked for, once.
        assert!(!s.step(539_000, Input::Tick).contains(&Output::NeedToken));
        assert!(s.step(540_000, Input::Tick).contains(&Output::NeedToken));
        assert!(!s.step(541_000, Input::Tick).contains(&Output::NeedToken));
        let sent = text(&s.step(
            541_500,
            Input::Token {
                jwt: "t2".into(),
                expires_at: 1_200_000,
            },
        ));
        assert_eq!(
            (
                sent[0].event.as_str(),
                sent[0].payload["access_token"].as_str()
            ),
            ("access_token", Some("t2"))
        );
        // A failure to get one is tried again on the next tick, and does not drop the channel.
        let mut s = joined();
        s.step(540_000, Input::Tick);
        assert!(s.step(541_000, Input::TokenFailed).is_empty());
        assert!(s.joined());
    }

    #[test]
    fn the_channel_closing_or_erroring_reconnects_and_tracking_is_sent_again() {
        let mut s = joined();
        s.step(2, Input::Track(json!({"agent": "agent-1"})));
        let out = s.step(
            3,
            Input::Text(json!(["1", null, TOPIC, "phx_close", {}]).to_string()),
        );
        assert!(matches!(
            out.last(),
            Some(Output::Connect { after_ms: 1_000 })
        ));
        assert!(!s.joined());
        // The token from before is still good, so the join goes out at once.
        let sent = text(&s.step(1_003, Input::Opened));
        let new_ref = sent[0].join_ref.clone().unwrap_or_default();
        assert_ne!(new_ref, "1");
        let out = s.step(1_010, reply(&new_ref, "ok", ""));
        assert_eq!(text(&out)[0].event, "presence");
        assert!(matches!(out[0], Output::Status(Status::Joined)));
    }

    #[test]
    fn what_comes_in_is_delivered_and_what_is_unknown_or_broken_is_ignored() {
        let mut s = joined();
        let b = json!(["1", null, TOPIC, "broadcast", {"type": "broadcast", "event": "ask", "payload": {"x": 1}}]).to_string();
        assert_eq!(
            s.step(5, Input::Text(b)),
            vec![Output::Deliver(Event::Broadcast {
                event: "ask".into(),
                payload: json!({"x": 1})
            })]
        );
        let d = json!(["1", null, TOPIC, "presence_diff", {"joins": {"a": {}}, "leaves": {}}])
            .to_string();
        assert!(matches!(
            s.step(6, Input::Text(d)).as_slice(),
            [Output::Deliver(Event::PresenceDiff { .. })]
        ));
        for noise in [
            "",
            "{",
            "[]",
            r#"["1",null,"realtime:other","broadcast",{}]"#,
            r#"["1",null,"realtime:project:p1","brand_new_event",{}]"#,
            r#"["1",null,"realtime:project:p1","broadcast",{"payload":1}]"#,
        ] {
            assert!(s.step(7, Input::Text(noise.into())).is_empty(), "{noise}");
        }
        assert!(s.joined());
    }

    #[test]
    fn sending_before_joining_does_nothing_and_stopping_leaves() {
        let mut s = Session::new("project:p1", "k");
        let _ = s.start(0);
        assert!(
            s.step(
                1,
                Input::Broadcast {
                    event: "note".into(),
                    payload: json!({})
                }
            )
            .is_empty()
        );
        let mut s = joined();
        let sent = text(&s.step(
            9,
            Input::Broadcast {
                event: "note".into(),
                payload: json!({"text": "hi"}),
            },
        ));
        assert_eq!(sent[0].payload["event"], "note");
        let out = s.step(10, Input::Stop);
        assert_eq!(text(&out)[0].event, "phx_leave");
        assert_eq!(out.last(), Some(&Output::Status(Status::Stopped)));
        assert!(s.step(11, Input::Closed).is_empty());
    }
}
