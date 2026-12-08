//! Holds each open question until somebody answers it. The `ask` tool puts a question here and waits; the surface
//! (through the agent loop) answers by id. A question whose waiter goes away, because the run was stopped, is dropped
//! with it, so nothing stays open for a turn that is gone.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::oneshot;

use crate::types::{Answer, Pending, Question};
use crate::validate::check_answer;

/// Most calls to `ask` in one turn, so the loop cannot become an interview.
pub const MAX_ASKS_PER_TURN: usize = 3;

/// Where an open question is announced.
pub type Sink = Arc<dyn Fn(Pending) + Send + Sync>;

/// Why a question could not be put to the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Nothing is attached that a person is looking at: an automation, or a run with no surface.
    NobodyThere,
    /// [`MAX_ASKS_PER_TURN`] questions were asked already this turn.
    TooMany,
    /// The question was withdrawn before it was answered.
    Withdrawn,
}

struct Waiting {
    questions: Vec<Question>,
    reply: oneshot::Sender<Answer>,
}

#[derive(Default)]
struct Inner {
    next: AtomicU64,
    asked: AtomicUsize,
    sink: Mutex<Option<Sink>>,
    waiting: Mutex<HashMap<String, Waiting>>,
}

/// The shared place questions wait. Cheap to clone; every clone is the same broker.
#[derive(Clone, Default)]
pub struct Broker {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for Broker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Broker")
            .field("open", &self.open().len())
            .finish()
    }
}

/// Takes the question back out when the wait ends any way at all.
struct Guard<'a> {
    broker: &'a Broker,
    id: &'a str,
}

impl Drop for Guard<'_> {
    fn drop(&mut self) {
        self.broker.lock_waiting().remove(self.id);
    }
}

impl Broker {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn lock_waiting(&self) -> std::sync::MutexGuard<'_, HashMap<String, Waiting>> {
        self.inner
            .waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Starts a turn: questions are announced to `sink` from now on, and the count of asks begins again. `None`
    /// means nobody is watching, and every question is refused.
    pub fn attach(&self, sink: Option<Sink>) {
        *self
            .inner
            .sink
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = sink;
        self.inner.asked.store(0, Ordering::Relaxed);
    }

    /// Puts `questions` (already checked) to the person and waits for the answer.
    pub async fn ask(&self, questions: Vec<Question>) -> Result<Answer, Refusal> {
        let sink = self
            .inner
            .sink
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .ok_or(Refusal::NobodyThere)?;
        if self.inner.asked.fetch_add(1, Ordering::Relaxed) >= MAX_ASKS_PER_TURN {
            return Err(Refusal::TooMany);
        }
        let id = format!(
            "ask-{}",
            self.inner.next.fetch_add(1, Ordering::Relaxed) + 1
        );
        let (reply, answered) = oneshot::channel();
        self.lock_waiting().insert(
            id.clone(),
            Waiting {
                questions: questions.clone(),
                reply,
            },
        );
        let _held = Guard {
            broker: self,
            id: &id,
        };
        sink(Pending {
            id: id.clone(),
            questions,
        });
        answered.await.map_err(|_| Refusal::Withdrawn)
    }

    /// The person's answer to question `id`. A wrong answer is refused and the question stays open, so the surface can
    /// try again; one for a question that is not open (answered, withdrawn, or from before a restart) is refused.
    pub fn answer(&self, id: &str, answer: Answer) -> Result<(), String> {
        let mut waiting = self.lock_waiting();
        let gone = || "that question is no longer open".to_owned();
        check_answer(&waiting.get(id).ok_or_else(gone)?.questions, &answer)?;
        let open = waiting.remove(id).ok_or_else(gone)?;
        open.reply.send(answer).map_err(|_| gone())
    }

    /// Withdraws question `id`: the waiting call ends with [`Refusal::Withdrawn`].
    pub fn withdraw(&self, id: &str) {
        self.lock_waiting().remove(id);
    }

    /// The questions open now, oldest first.
    #[must_use]
    pub fn open(&self) -> Vec<Pending> {
        let mut open: Vec<Pending> = self
            .lock_waiting()
            .iter()
            .map(|(id, w)| Pending {
                id: id.clone(),
                questions: w.questions.clone(),
            })
            .collect();
        open.sort_by_key(|p| p.id.trim_start_matches("ask-").parse::<u64>().unwrap_or(0));
        open
    }
}

#[cfg(test)]
#[path = "broker_tests.rs"]
mod tests;
