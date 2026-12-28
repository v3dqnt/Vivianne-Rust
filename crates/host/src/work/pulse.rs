//! The calls a working computer makes beside the work: it says it is still at it, and sends what is said.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use vivianne_hub_client::{Error, Transport};
use vivianne_projects::jobs::{NewEvent, Next};

use super::job::{Bench, Word};
use super::offer;
use super::telling::Said;

/// How often a working computer says it is still at it. Answers and Stop come back the same way.
const SAY_EVERY: Duration = Duration::from_secs(3);
/// With no word through for this long, the service has given the job up.
pub(super) const LOST_AFTER: Duration = Duration::from_secs(55);
pub(super) const TRY_AGAIN: Duration = Duration::from_secs(2);

impl<T: Transport + Clone + 'static> Bench<T> {
    /// Keeps the job this worker's while it works, and brings what the person says.
    pub(super) async fn keep(self: Arc<Self>, job: String, to: UnboundedSender<Word>) {
        let (mut read, mut heard) = (0, Instant::now());
        loop {
            let next = Next {
                name: self.name.clone(),
                cloud: self.cloud,
                lease: self.lease.clone(),
                working: Some(job.clone()),
                read,
                // On every call: a call without it is taken for an older Vivianne's.
                supports: offer::supports(self.newer.load(Ordering::Relaxed)),
                ..Next::default()
            };
            match self.client.work_next(&self.worker, &next).await {
                Ok(reply) if reply.held => {
                    heard = Instant::now();
                    for event in reply.answers {
                        read = read.max(event.seq);
                        if let Ok(answer) = serde_json::from_value(event.body) {
                            let _ = to.send(Word::Answer(answer, reply.devices.clone()));
                        }
                    }
                    if reply.cancel {
                        let _ = to.send(Word::Stop);
                    }
                }
                // The service was put back to one that refuses what it does not know.
                Err(Error::Refused(_)) if self.newer.swap(false, Ordering::Relaxed) => continue,
                Err(_) if heard.elapsed() < LOST_AFTER => {}
                Ok(_) | Err(_) => {
                    let _ = to.send(Word::Lost);
                    return;
                }
            }
            tokio::select! {
                () = tokio::time::sleep(SAY_EVERY) => {}
                () = self.wake.busy.notified() => {}
            }
        }
    }

    /// Sends what is said, in order, until there is no more.
    pub(super) async fn send(self: Arc<Self>, job: String, mut said: UnboundedReceiver<Said>) {
        while let Some(said) = said.recv().await {
            let event = NewEvent {
                lease: self.lease.clone(),
                mark: said.mark,
                kind: said.kind.to_owned(),
                body: said.body,
            };
            // Refused (the job has said too much, or is not ours): the rest is still tried.
            let _ = self.insist(|| self.client.job_event(&job, &event)).await;
        }
    }
}
