//! What the Superbot does unasked. Whatever speaks to people or takes something away waits for a yes in every mode, and
//! once text from an app or the web has been read, so does whatever could carry words out.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;
use vivianne_core::apps::{blind, grave, is_tool, leads, outward, reads};
use vivianne_core::{Message, Mode, Role, ToolCall};
use vivianne_hub_client::apps::Right;
use vivianne_runtime::{Gate, Judged, orchestration};

use super::hand::{self, Choices, Stash};

/// How far back text from outside still steers what is asked for.
const RECENT: usize = 40;
/// The mark around text that did not come from the person.
const MARK: &str = "<outside source=\"";
const COMPUTERS: &str = "<outside source=\"their computers\"";

/// The tools that only look or keep the person's own memory.
const OWN: [&str; 9] = [
    "find_app_tools",
    "connect_app",
    "web_search",
    "remember",
    "recall",
    "answer",
    "forget",
    "find_work",
    "work_status",
];

#[derive(Debug, Default)]
pub(crate) struct Policy {
    /// Text from an app or the web is in the conversation.
    outside: AtomicBool,
    /// Anything at all from elsewhere has ever been read here, which makes handing work over ask.
    tainted: AtomicBool,
    pub(super) stash: Arc<Stash>,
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
        self.tainted.store(true, Ordering::Relaxed);
    }

    /// Handing work over starts an agent on this computer. Coding work always asks; so does anything once text from
    /// elsewhere was read, so that a mail cannot start one.
    fn work(&self, args: &Value, mode: Mode) -> Judged {
        if mode == Mode::Plan {
            return Judged::Refuse("In plan mode you only read.".to_owned());
        }
        let Some(asker) = orchestration::caller().map(|c| c.thread) else {
            return Judged::Refuse("It is not known which conversation asks.".to_owned());
        };
        let hand = super::page::hand_of(&asker);
        match hand::resolve(args, &hand, &Choices::now(), &asker) {
            Err(why) => Judged::Refuse(why),
            Ok(plan) => {
                let asks = plan.work.code
                    || mode != Mode::Auto
                    // A coding agent's own settings may let it act without a word.
                    || plan.work.order.seat == vivianne_providers::acp::PROVIDER
                    || self.tainted.load(Ordering::Relaxed);
                let card = plan.card.clone();
                self.stash.keep(args, plan);
                if asks {
                    Judged::AskAbout(card)
                } else {
                    Judged::Run
                }
            }
        }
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
            // What a piece of work came back with may hold what it read on the web or in mail.
            (m.role == Role::User && m.text.starts_with(COMPUTERS))
                || (m.role == Role::Tool && m.text.contains(MARK) && !m.text.starts_with(COMPUTERS))
        });
        self.outside.store(read, Ordering::Relaxed);
        // All of it, not only the latest. A condensed part has lost its marks, so it counts as well.
        let tainted = history.iter().any(|m| {
            m.text.contains("<compacted_history>")
                || match m.role {
                    // find_work lists their own titles.
                    Role::Tool => m.text.replace(COMPUTERS, "").contains(MARK),
                    _ => m.text.contains(MARK),
                }
        });
        // A reply this computer's loop did not write (the phone adds bare words) may rest on what was read elsewhere.
        let foreign = history
            .iter()
            .any(|m| m.role == Role::Assistant && m.timing.is_none());
        self.tainted.store(tainted || foreign, Ordering::Relaxed);
    }

    fn judge(&self, call: &ToolCall, mode: Mode) -> Judged {
        match call.name.as_str() {
            "use_app" => self.app(&call.args, mode),
            hand::START => self.work(&call.args, mode),
            name if OWN.contains(&name) => Judged::Run,
            _ => Judged::Ask,
        }
    }
}
