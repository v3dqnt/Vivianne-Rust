//! A job from a phone that has had no yes on this computer yet. It is held, and starts once the yes is given here;
//! meanwhile the computer goes on with other work.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;
use tokio::sync::Mutex;
use tokio::sync::mpsc::unbounded_channel;
use vivianne_hub_client::Transport;
use vivianne_projects::jobs::NewJob;
use vivianne_projects::jobs::{Device, Finish, Order, Status};

use super::{Bench, Task, Word, now_ms};
use crate::work::secrets::check;
use crate::work::state::State;
use crate::work::telling::Said;

/// How long what a phone sent waits for the yes before it lapses.
const LAPSES: u64 = 24 * 60 * 60 * 1000;
const LOOK: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 3 });
const SIGNED_IN_EVERY: Duration = Duration::from_secs(30);

pub(super) fn wants(order: &Order) -> String {
    order.title.clone().unwrap_or_else(|| order.text.clone())
}

pub(super) fn refusal(computer: &str) -> String {
    format!("Allow this phone on {computer}: Settings, Phone & devices")
}

impl<T: Transport + Clone + 'static> Bench<T> {
    /// Whether the job is the person's, from a phone that has had no yes here: it is noted as asking.
    pub fn waits(&self, new: &NewJob, devices: &[Device]) -> bool {
        let Ok((order, from)) = check(devices, &self.worker, new) else {
            return false;
        };
        let mut state = State::load();
        if state.admit(from, self.cloud, &wants(&order)) {
            return false;
        }
        state.save().is_ok()
    }

    /// Holds the job until its phone is allowed, then does it, when `turn` is free. It is checked again then: the
    /// phone is still signed in, the order is its own, and it is not old.
    pub async fn park(self: Arc<Self>, new: NewJob, devices: Vec<Device>, turn: Arc<Mutex<()>>) {
        let Ok((order, from)) = check(&devices, &self.worker, &new) else {
            return;
        };
        let (id, phone) = (order.id.clone(), from.clone());
        let (word, mut words) = unbounded_channel();
        let kept = Task(tokio::spawn(self.clone().keep(id.clone(), word)));
        let (said, to_say) = unbounded_channel();
        let mut sender = Task(tokio::spawn(self.clone().send(id.clone(), to_say)));
        let body = json!({ "text": format!("{}.", refusal(&self.name)) });
        let _ = said.send(Said {
            mark: "note:allow".to_owned(),
            kind: "note",
            body,
        });
        drop(said);
        let mut looked = Instant::now();
        let ended = loop {
            tokio::select! {
                said = words.recv() => match said {
                    Some(Word::Stop) => break Err((Status::Cancelled, String::new())),
                    Some(Word::Lost) | None => return,
                    Some(Word::Answer(..)) => {}
                },
                () = tokio::time::sleep(LOOK) => {}
            }
            let mut state = State::load();
            let allowed = state.admit(&phone, false, &wants(&order));
            if allowed || looked.elapsed() >= SIGNED_IN_EVERY {
                looked = Instant::now();
                // A service that is away is asked again; nothing starts without its word.
                let Ok(now) = self.client.devices().await else {
                    continue;
                };
                if !now.iter().any(|d| d.id == phone.id && d.key == phone.key) {
                    state.drop_phone(&phone.id);
                    let _ = state.save();
                    let why = "That phone was removed from your account.".to_owned();
                    break Err((Status::Failed, why));
                }
                if allowed && order.at.saturating_add(LAPSES) >= now_ms() {
                    break Ok(now);
                }
            }
            if order.at.saturating_add(LAPSES) < now_ms() {
                let why = format!(
                    "{} within a day, so it was not started.",
                    refusal(&self.name)
                );
                break Err((Status::Failed, why));
            }
        };
        let _ = tokio::time::timeout(LOOK * 5, &mut sender.0).await;
        match ended {
            Ok(devices) => {
                // Held as before while another job runs.
                let _turn = turn.lock().await;
                drop(kept);
                self.work(&new, &devices).await;
            }
            Err((status, error)) => {
                let end = Finish {
                    lease: self.lease.clone(),
                    status,
                    error,
                    parts: 0,
                };
                let _ = self.insist(|| self.client.job_finish(&id, &end)).await;
            }
        }
    }
}
