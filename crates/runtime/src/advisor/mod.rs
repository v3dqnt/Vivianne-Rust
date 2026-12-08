//! The advisor (docs/plans/advisor.md): a second model from a fixed list that sees what the agent sees, is consulted
//! through `consult_advisor`, and reviews a plan before the person gets it through `present_plan`. It has no tools
//! and nothing it writes runs (R4.3); it is a quality step, never a permission check.

pub mod reply;
pub mod rounds;
mod tools;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use vivianne_core::{Message, Role};

pub use reply::{Call, Verdict};
pub use rounds::Step;
pub use tools::{ConsultAdvisor, PresentPlan};

/// How long one consult may take in all, a second try included, before the advisor counts as unavailable.
pub const ROUND_DEADLINE: Duration = Duration::from_mins(2);

/// How many consults in a row may fail before the advisor is not asked again in this conversation. Each failure can
/// cost a whole deadline, so a model that is down must not be waited for again and again.
pub const MAX_DOWN: usize = 2;

/// Counts consults that failed one after another.
#[derive(Debug, Default)]
pub struct Breaker(AtomicUsize);

impl Breaker {
    /// Whether it has failed enough times in a row that it is not asked again.
    #[must_use]
    pub fn open(&self) -> bool {
        self.0.load(Ordering::Relaxed) >= MAX_DOWN
    }

    pub fn failed(&self) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }

    pub fn worked(&self) {
        self.0.store(0, Ordering::Relaxed);
    }
}

/// What the agent is told when the breaker is open.
pub const GIVEN_UP: &str =
    "it did not answer twice in a row, so it is not asked again in this conversation";

/// Longest of each part the agent hands over, so an oversized call cannot make the advisor's prompt unbounded.
const MAX_QUESTION: usize = 1_000;
const MAX_FACTS: usize = 20;
const MAX_FACT: usize = 600;
const MAX_DRAFT: usize = 20_000;

/// What the agent's last request held: the same system text and messages the main model was sent.
#[derive(Debug, Clone, Default)]
pub struct Sight {
    pub system: Option<String>,
    pub messages: Vec<Message>,
}

/// Something that answers a prompt. The seam: a provider call in the app, a scripted answer in tests.
#[async_trait]
pub trait Counsel: Send + Sync {
    /// The advisor's whole reply text, or why there is none.
    async fn answer(
        &self,
        system: Option<String>,
        messages: Vec<Message>,
    ) -> Result<String, String>;
}

/// Wraps a model as a `Counsel`: the one way a caller outside this crate turns a `Target` into something the
/// advisor, or a council seat, can consult (`crate::agent::ProviderCounsel` itself is private to this crate).
#[must_use]
pub fn of_target(target: crate::Target) -> Arc<dyn Counsel> {
    Arc::new(crate::agent::ProviderCounsel(target))
}

/// What the advisor made of one consultation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// A verdict, and what the loop does about it.
    Heard(Step),
    /// No usable reply: down, no key, too slow, or malformed twice.
    Unavailable(String),
}

fn clip(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// The advisor's own turn, put after the shared prefix.
#[must_use]
pub fn instruction(question: &str, facts: &[String], draft: Option<&str>) -> String {
    let mut out = String::from(
        "You are now the advisor, not the agent. You have no tools and nothing you write is run. Judge the question below against everything above, and against the facts the agent gathered.\n\nReply with one JSON object and nothing else:\n{\"verdict\": \"approve\" | \"revise\" | \"need_facts\", \"points\": [up to 8 short statements, each tied to a fact or a risk], \"needs\": [only for need_facts: the specific things to find out]}\n\n",
    );
    out.push_str("Question: ");
    out.push_str(&clip(question, MAX_QUESTION));
    out.push('\n');
    if !facts.is_empty() {
        out.push_str("\nFacts the agent gathered:\n");
        for fact in facts.iter().take(MAX_FACTS) {
            out.push_str("- ");
            out.push_str(&clip(fact, MAX_FACT));
            out.push('\n');
        }
    }
    if let Some(draft) = draft.filter(|d| !d.trim().is_empty()) {
        out.push_str("\nDraft to judge:\n");
        out.push_str(&clip(draft, MAX_DRAFT));
        out.push('\n');
    }
    out
}

/// Asks the advisor once, and once more if its reply does not fit the shape. The same prefix goes both times.
pub async fn consult(
    counsel: &dyn Counsel,
    sight: &Sight,
    question: &str,
    facts: &[String],
    draft: Option<&str>,
) -> Result<Verdict, String> {
    let mut messages = sight.messages.clone();
    messages.push(Message::new(
        Role::User,
        instruction(question, facts, draft),
    ));
    let mut last = String::new();
    let deadline = tokio::time::Instant::now() + ROUND_DEADLINE;
    for attempt in 0..2 {
        let asked = tokio::time::timeout_at(
            deadline,
            counsel.answer(sight.system.clone(), messages.clone()),
        )
        .await
        .map_err(|_| "the advisor did not answer in time".to_owned())??;
        match reply::parse(&asked) {
            Ok(verdict) => return Ok(verdict),
            Err(why) => {
                last = why;
                if attempt == 0 {
                    messages.push(Message::new(Role::Assistant, asked));
                    messages.push(Message::new(
                        Role::User,
                        format!("That reply was not usable: {last}. Reply again with only the JSON object."),
                    ));
                }
            }
        }
    }
    Err(format!("the advisor's reply was malformed twice ({last})"))
}

/// What both tools share: the advisor, what the agent last sent, and the rounds of the question in hand.
pub struct Advisory {
    counsel: Arc<dyn Counsel>,
    sight: Mutex<Sight>,
    earlier: Mutex<Vec<Vec<String>>>,
    breaker: Breaker,
}

impl std::fmt::Debug for Advisory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Advisory")
    }
}

impl Advisory {
    #[must_use]
    pub fn new(counsel: Arc<dyn Counsel>) -> Arc<Self> {
        Arc::new(Self {
            counsel,
            sight: Mutex::new(Sight::default()),
            earlier: Mutex::new(Vec::new()),
            breaker: Breaker::default(),
        })
    }

    /// Called by the loop before each model call, with exactly what that call sends.
    pub fn see(&self, system: Option<String>, messages: &[Message]) {
        *self.sight.lock().unwrap_or_else(PoisonError::into_inner) = Sight {
            system,
            messages: messages.to_vec(),
        };
    }

    /// One round: consult, then let `rounds` say what follows.
    pub async fn round(&self, question: &str, facts: &[String], draft: Option<&str>) -> Outcome {
        let sight = self
            .sight
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if self.breaker.open() {
            return Outcome::Unavailable(GIVEN_UP.to_owned());
        }
        match consult(self.counsel.as_ref(), &sight, question, facts, draft).await {
            Err(why) => {
                self.breaker.failed();
                self.earlier
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clear();
                Outcome::Unavailable(why)
            }
            Ok(verdict) => {
                self.breaker.worked();
                let mut earlier = self.earlier.lock().unwrap_or_else(PoisonError::into_inner);
                let step = rounds::next(&earlier, verdict);
                match &step {
                    Step::Ask(needs) => earlier.push(needs.clone()),
                    Step::Done(_) | Step::GiveUp(_) => earlier.clear(),
                }
                Outcome::Heard(step)
            }
        }
    }
}

#[cfg(test)]
mod tests;
