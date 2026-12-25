//! What can be done to a memory, as data. A device does a deed to its own copy and sends it on, and the account does
//! the same one, so both run exactly this.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::desk::{self, Heard};
use crate::facts::{Brought, Kept, Known, Memory, ids};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Deed {
    Remember {
        args: Value,
        #[serde(default)]
        heard: Heard,
    },
    Recall {
        args: Value,
    },
    Answer {
        args: Value,
        #[serde(default)]
        heard: Heard,
    },
    Forget {
        args: Value,
    },
    /// What goes beside a request.
    Beside {
        request: String,
        #[serde(default)]
        history: String,
        thread: Option<String>,
        #[serde(default)]
        begins: bool,
    },
    /// A finished turn.
    Note {
        thread: Option<String>,
        #[serde(default)]
        asked: String,
        #[serde(default)]
        result: String,
    },
    /// Facts a model drew from what the person said in `lines`.
    Learn {
        facts: Value,
        #[serde(default)]
        lines: Vec<String>,
    },
    /// Who and what a device's facts are about, all in one deed. Gives back who each is here.
    Meet {
        known: Vec<Known>,
    },
    /// A fact a device already holds. Says what became of it: only a `saved`, `known` or `held` one is safe here.
    Keep {
        fact: Box<Brought>,
    },
    /// Forgets the notes that hold these words.
    Scrub {
        words: String,
    },
    /// Forgets all that is known about one thing, by its id, with the notes that hold `note`.
    Leave {
        id: String,
        note: String,
    },
    /// Forgets by the words of a fact, for one whose id differs between devices.
    Unsay {
        text: String,
    },
}

impl Deed {
    /// Whether it takes something away, so that no reply may still tell it.
    #[must_use]
    pub fn forgets(&self) -> bool {
        matches!(
            self,
            Self::Forget { .. } | Self::Unsay { .. } | Self::Scrub { .. } | Self::Leave { .. }
        )
    }

    /// Whether it only looks.
    #[must_use]
    pub fn looks(&self) -> bool {
        matches!(self, Self::Recall { .. } | Self::Beside { .. })
    }

    /// Does it, as number `at` of the list `list`.
    ///
    /// # Errors
    /// The memory could not be read or written.
    pub fn work(&self, m: &Memory, list: &str, at: usize) -> rusqlite::Result<Value> {
        ids::naming(&format!("{list}/{at}"), || self.act(m))
    }

    fn act(&self, m: &Memory) -> rusqlite::Result<Value> {
        let told = |reply: desk::Reply| json!(reply);
        Ok(match self {
            Self::Remember { args, heard } => told(desk::remember(m, args, heard)?),
            Self::Recall { args } => told(desk::recall(m, args)?),
            Self::Answer { args, heard } => told(desk::answer(m, args, heard)?),
            Self::Forget { args } => told(desk::forget(m, args)?),
            Self::Beside {
                request,
                history,
                thread,
                begins,
            } => json!(desk::beside(
                m,
                request,
                history,
                thread.as_deref(),
                *begins
            )?),
            Self::Note {
                thread,
                asked,
                result,
            } => json!({ "kept": desk::note(m, thread.as_deref(), asked, result)? }),
            Self::Learn { facts, lines } => json!({ "kept": desk::learn(m, facts, lines)? }),
            Self::Meet { known } => json!({ "ids": m.meet(known)? }),
            Self::Keep { fact } => match m.bring(fact)? {
                Kept::Saved { .. } => json!({ "kept": "saved" }),
                Kept::Known(_) => json!({ "kept": "known" }),
                Kept::Held { .. } => json!({ "kept": "held" }),
                Kept::Refused(why) => json!({ "kept": "refused", "why": why }),
            },
            Self::Scrub { words } => json!({ "forgotten": m.forget_notes(words)? }),
            Self::Leave { id, note } => json!({ "forgotten": m.leave(id, note)? }),
            Self::Unsay { text } => json!({ "forgotten": m.unsay(text)? }),
        })
    }
}
