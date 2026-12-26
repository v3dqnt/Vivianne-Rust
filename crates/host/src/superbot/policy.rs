//! What the Superbot does unasked. Whatever speaks to people or takes something away waits for a yes in every mode, and
//! once text from an app or the web has been read, so does whatever could carry words out.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use serde_json::Value;
use vivianne_core::apps::{blind, grave, is_tool, leads, outward, reads};
use vivianne_core::{Message, Mode, Role, ToolCall};
use vivianne_hub_client::apps::Right;
use vivianne_runtime::{Gate, Judged};

/// How far back text from outside still steers what is asked for.
const RECENT: usize = 40;
/// The tools that only look or keep the person's own memory.
const OWN: [&str; 7] = [
    "find_app_tools",
    "connect_app",
    "web_search",
    "remember",
    "recall",
    "answer",
    "forget",
];

#[derive(Debug, Default)]
pub(crate) struct Policy {
    /// Text from an app or the web is in the conversation.
    outside: AtomicBool,
    /// Tools the service said change something, or take it away, whatever their names say.
    changes: Mutex<HashSet<String>>,
    takes: Mutex<HashSet<String>>,
}

fn holds(set: &Mutex<HashSet<String>>, slug: &str) -> bool {
    set.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .contains(slug)
}

fn keep(set: &Mutex<HashSet<String>>, slug: &str) {
    set.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(slug.to_owned());
}

impl Policy {
    pub fn read_outside(&self) {
        self.outside.store(true, Ordering::Relaxed);
    }

    fn only_reads(&self, slug: &str) -> bool {
        reads(slug) && !holds(&self.changes, slug) && !holds(&self.takes, slug)
    }

    /// The right a call that may run is made with. `All` only for what was asked about.
    pub fn right(&self, slug: &str) -> Right {
        if grave(slug) || holds(&self.takes, slug) {
            Right::All
        } else if self.only_reads(slug) {
            Right::Look
        } else {
            Right::Act
        }
    }

    /// The service refused `slug` under `with`: the next call of it is asked about.
    pub fn refused(&self, slug: &str, with: Right) {
        match with {
            Right::Look => keep(&self.changes, slug),
            Right::Act | Right::All => keep(&self.takes, slug),
        }
    }

    fn app(&self, args: &Value, mode: Mode) -> Judged {
        let slug = args["tool"].as_str().unwrap_or_default();
        if !is_tool(slug) {
            // It is refused when run; nothing happens.
            return Judged::Run;
        }
        if blind(slug) {
            return Judged::Refuse(
                "Not sent: by its number alone, they could not see what is in it. Use the tool that sends a new \
                 one, with all of its text and who it goes to."
                    .to_owned(),
            );
        }
        let looks = self.only_reads(slug);
        if mode == Mode::Plan && !looks {
            return Judged::Refuse("In plan mode you only read.".to_owned());
        }
        let outside = self.outside.load(Ordering::Relaxed);
        let ask = if looks {
            outside && leads(&args["args"])
        } else {
            mode != Mode::Auto
                || grave(slug)
                || holds(&self.takes, slug)
                || outward(slug, &args["args"])
        };
        if ask { Judged::Ask } else { Judged::Run }
    }
}

impl Gate for Policy {
    fn begin(&self, history: &[Message]) {
        let start = history.len().saturating_sub(RECENT);
        let read = history[start..].iter().any(|m| {
            m.role == Role::Tool
                && m.text.starts_with("<outside source=\"")
                && !m.text.starts_with("<outside source=\"their computers\"")
        });
        self.outside.store(read, Ordering::Relaxed);
    }

    fn judge(&self, call: &ToolCall, mode: Mode) -> Judged {
        match call.name.as_str() {
            "use_app" => self.app(&call.args, mode),
            name if OWN.contains(&name) => Judged::Run,
            _ => Judged::Ask,
        }
    }
}
