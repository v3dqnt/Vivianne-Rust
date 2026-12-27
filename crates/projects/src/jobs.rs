//! Jobs a person sends from their phone to a computer of theirs: what the service, the worker and the phone say to
//! each other. The design and who trusts whom: `docs/plans/phone-jobs.md`.

use serde::{Deserialize, Serialize};
use vivianne_core::Mode;

/// The most bytes in one part of a file, before base64.
pub const PART_BYTES: usize = 1024 * 1024;
/// Files each way per job, and the bytes they may have together.
pub const MOST_FILES: usize = 10;
pub const MOST_FILE_BYTES: u64 = 20 * 1024 * 1024;
/// The most bytes in an order, and in one event.
pub const MOST_ORDER: usize = 32 * 1024;
pub const MOST_EVENT: usize = 32 * 1024;
/// A worker not heard from for this long is away.
pub const AWAY_AFTER_MS: u64 = 45_000;
/// How long a claimed job is its worker's without another word from it.
pub const LEASE_MS: u64 = 60_000;

/// The optional parts of an order. A worker or service from before one ignores it, and would run the job in the wrong
/// folder, on the wrong model or in the wrong place, so each says which it knows and nobody sends it another.
pub const PROJECT: &str = "project";
pub const THINKING: &str = "thinking";
pub const SWITCH_MODEL: &str = "switch_model";
pub const TITLE: &str = "title";
pub const PLACE: &str = "place";
pub const MODE: &str = "mode";
pub const KIND: &str = "kind";
pub const FIND: &str = "find";
/// What a worker of this version knows, and what this service passes on rightly.
pub const WORKER_TAKES: [&str; 7] = [PROJECT, THINKING, SWITCH_MODEL, TITLE, MODE, KIND, FIND];
pub const SERVICE_TAKES: [&str; 8] = [
    PROJECT,
    THINKING,
    SWITCH_MODEL,
    TITLE,
    PLACE,
    MODE,
    KIND,
    FIND,
];
/// The levels an order may ask for, as `vivianne_core::Thinking` names them.
pub const LEVELS: [&str; 4] = ["off", "low", "medium", "high"];
/// The most projects a computer lists.
pub const MOST_PROJECTS: usize = 100;

/// Where the person said it must be done. Left out: their computer when it is on, else the cloud.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Pc,
    Cloud,
}

/// What sort of work it is. An order that does not say is `Code`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// In a project or in a folder of its own, shown with the computer's other work.
    Code,
    /// Anything else the Superbot hands over: in a folder of its own, shown in its section, in no project.
    Superbot,
}

/// A project of a computer's: an id that stays and says nothing, and its name. Never its path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    pub id: String,
    pub name: String,
}

/// One model, as the phone's picker lists it. A coding agent's own models are its `children`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Model>,
    /// The [`LEVELS`] it can be asked to think at. Empty: it has no such choice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub thinking: Vec<String>,
    /// Its own modes, where they are not its seat's: each coding agent keeps different ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modes: Option<Vec<String>>,
}

/// One entry of the picker's rail: a provider with a key, or the coding agents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    pub id: String,
    pub name: String,
    /// `api` or `agent`.
    pub kind: String,
    pub models: Vec<Model>,
    /// The modes its models can be held to, as [`Order::mode`] names them. An empty list: none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modes: Option<Vec<String>>,
}

/// Whether these seats have this model.
#[must_use]
pub fn offers(seats: &[Seat], seat: &str, model: &str) -> bool {
    seats
        .iter()
        .any(|s| s.id == seat && s.models.iter().any(|m| m.id == model))
}

/// Whether the model can be held to `mode` where these seats are.
#[must_use]
pub fn keeps(seats: &[Seat], seat: &str, model: &str, mode: Mode) -> bool {
    let name = match mode {
        Mode::Ask => "ask",
        Mode::Auto => "auto",
        Mode::Plan => "plan",
    };
    seats
        .iter()
        .filter(|s| s.id == seat)
        .flat_map(|s| s.models.iter().map(move |m| (s, m)))
        .filter(|(_, m)| m.id == model)
        .filter_map(|(s, m)| m.modes.as_ref().or(s.modes.as_ref()))
        .any(|modes| modes.iter().any(|x| x == name))
}

/// What the person asked for. It travels as text, signed as that exact text by the device they wrote it on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    pub id: String,
    /// The conversation it belongs to.
    pub chat: String,
    pub text: String,
    pub seat: String,
    pub model: String,
    /// One of a coding agent's own models.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub: Option<String>,
    /// The conversation on the person's computer that this goes on with. Without one the job has a folder of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<String>,
    /// The one computer that may do it: where that conversation lives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worker: Option<String>,
    /// The job before it in the same conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// What was said before, for a worker that does not have the conversation.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub earlier: String,
    #[serde(default)]
    pub files: Vec<OrderFile>,
    /// When it was written, in milliseconds.
    pub at: u64,
    /// The [`Folder`] of `worker` it is done in, as a conversation of that project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// One of [`LEVELS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<String>,
    /// What to call the work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    /// The person chose `seat` and `model` for `thread`: it moves to them. Without this it keeps its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub switch_model: bool,
    /// How much it may do unasked. It only narrows: `auto` is the closed list a delegated job runs, `ask` also asks
    /// before edits, `plan` only looks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<Kind>,
    /// The computer is to find the project and the conversation this belongs to. When it is not sure it starts nothing
    /// and says what it might be.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub find: bool,
}

impl Order {
    /// The first thing it asks for that a worker knowing only `takes` would get wrong. A title it may miss.
    #[must_use]
    pub fn beyond(&self, takes: &[String]) -> Option<&'static str> {
        [
            (self.project.is_some(), PROJECT),
            (self.thinking.is_some(), THINKING),
            (self.switch_model, SWITCH_MODEL),
            (self.mode.is_some(), MODE),
            (self.kind.is_some(), KIND),
            (self.find, FIND),
        ]
        .into_iter()
        .find(|(asked, name)| *asked && !takes.iter().any(|t| t == name))
        .map(|(_, name)| name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderFile {
    pub name: String,
    pub size: u64,
    /// SHA-256 of the whole file, in hex.
    pub sha256: String,
}

/// How many parts a file of `size` bytes takes. An empty file still takes one.
#[must_use]
pub fn parts_of(size: u64) -> u64 {
    size.div_ceil(PART_BYTES as u64).max(1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Uploading,
    Queued,
    Running,
    Done,
    Failed,
    Cancelled,
}

impl Status {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Uploading => "uploading",
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        [
            Self::Uploading,
            Self::Queued,
            Self::Running,
            Self::Done,
            Self::Failed,
            Self::Cancelled,
        ]
        .into_iter()
        .find(|s| s.as_str() == text)
    }

    #[must_use]
    pub fn is_over(self) -> bool {
        matches!(self, Self::Done | Self::Failed | Self::Cancelled)
    }
}

/// `POST /v1/jobs`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewJob {
    /// The exact text of an [`Order`].
    pub order: String,
    /// Whose word it is and the proof: see [`Signed`].
    pub mac: String,
}

/// A device that may give a person's computers work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    pub name: String,
    /// Its Ed25519 public key, in hex. The other half never leaves it.
    pub key: String,
    /// When it was added, in milliseconds.
    #[serde(default)]
    pub since: u64,
}

/// `<device>.<Ed25519 signature in hex>`, as a job and an answer carry it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signed<'a> {
    pub device: &'a str,
    pub signature: &'a str,
}

impl<'a> Signed<'a> {
    #[must_use]
    pub fn read(text: &'a str) -> Option<Self> {
        let (device, signature) = text.split_once('.')?;
        let plain = (1..=64).contains(&device.len())
            && device
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        (plain && signature.len() == 128 && signature.bytes().all(|b| b.is_ascii_hexdigit()))
            .then_some(Self { device, signature })
    }
}

/// A worker's one regular call, `POST /v1/workers/<id>/next`: it is here, it keeps the job it has, or it takes one.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Next {
    pub name: String,
    #[serde(default)]
    pub cloud: bool,
    /// Random, one per run of the worker. A job is held under it.
    pub lease: String,
    /// The job it has. Without one it is given the next it can do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub working: Option<String>,
    /// Only asked to say it is here: it takes nothing.
    #[serde(default)]
    pub only_here: bool,
    /// Sent when they changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seats: Option<Vec<Seat>>,
    /// A cloud worker's public key, in base64, that provider keys are sealed to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The number of the last event it has read of the job it works on.
    #[serde(default)]
    pub read: u64,
    /// [`WORKER_TAKES`], on every call, once a reply has shown the service reads it: an older one refuses the call.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supports: Vec<String>,
    /// Its projects, sent when they changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub projects: Option<Vec<Folder>>,
}

// Each is its own thing the service says.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NextReply {
    #[serde(default)]
    pub job: Option<NewJob>,
    /// Whether the job in `working` is still this worker's.
    #[serde(default)]
    pub held: bool,
    /// The person stopped it.
    #[serde(default)]
    pub cancel: bool,
    #[serde(default)]
    pub answers: Vec<Event>,
    /// The service does not have this worker's seats (new, or forgotten): send them.
    #[serde(default)]
    pub want_seats: bool,
    /// When the sealed keys waiting for it were put there; 0 for none.
    #[serde(default)]
    pub parcel_at: u64,
    /// The devices whose orders and answers count. Sent with a job and with answers.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<Device>,
    /// The service held the call until there was something to say, so it may be asked again at once.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waited: bool,
    /// [`SERVICE_TAKES`]. Empty from an older service.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    pub seq: u64,
    /// `text`, `step`, `ask`, `answer`, `file` or `note`.
    pub kind: String,
    pub body: serde_json::Value,
}

/// `POST /v1/jobs/<id>/events`. The same `mark` twice is one event, so a call can be tried again.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewEvent {
    pub lease: String,
    pub mark: String,
    pub kind: String,
    pub body: serde_json::Value,
}

/// The body of an `ask` event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ask {
    pub ask: String,
    pub title: String,
    /// The whole command, or whatever else the title is too short for.
    #[serde(default)]
    pub detail: String,
    /// What `always` would allow for the rest of the job; empty when it may not be offered.
    #[serde(default)]
    pub always: String,
}

impl Ask {
    /// What an answer's signature covers.
    #[must_use]
    pub fn shown(&self) -> String {
        format!("{}\n{}\n{}", self.title, self.detail, self.always)
    }
}

/// `POST /v1/jobs/<id>/answer`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    pub ask: String,
    /// `allow`, `always` (for this job) or `refuse`.
    pub say: String,
    pub mac: String,
}

/// `POST /v1/jobs/<id>/finish`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Finish {
    pub lease: String,
    pub status: Status,
    #[serde(default)]
    pub error: String,
    /// How many parts of finished files it sent. It is not done until they are all there.
    #[serde(default)]
    pub parts: u64,
}

/// `PUT /v1/jobs/<id>/parts/<in|out>/<file>/<part>`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Part {
    /// Base64.
    pub body: String,
    /// The worker's, for a finished file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease: Option<String>,
}

/// The text that is signed for an order, and for an answer. `shown` is what the person was shown, so a yes to one
/// question is no yes to another.
#[must_use]
pub fn order_words(order: &str) -> String {
    format!("viv-job\n{order}")
}

#[must_use]
pub fn answer_words(job: &str, ask: &str, say: &str, shown: &str) -> String {
    format!("viv-answer\n{job}\n{ask}\n{say}\n{shown}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_status_reads_back_and_an_empty_file_has_a_part() {
        for s in [
            "uploading",
            "queued",
            "running",
            "done",
            "failed",
            "cancelled",
        ] {
            assert_eq!(Status::parse(s).map(Status::as_str), Some(s));
        }
        assert_eq!(Status::parse("Done"), None);
        let part = PART_BYTES as u64;
        assert_eq!([0, 1, part, part + 1].map(parts_of), [1, 1, 1, 2]);
    }
}
