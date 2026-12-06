//! One start at a time for each thread's agent, so two askers get one process. A gate is kept only while someone
//! holds it or waits at it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::{Mutex as Gate, OwnedMutexGuard};

type Key = (String, String);

#[derive(Default)]
pub(super) struct Gates(Mutex<HashMap<Key, Arc<Gate<()>>>>);

/// Holding it keeps the others waiting; dropping it lets the next one in.
pub(super) struct Held<'a> {
    gates: &'a Gates,
    key: Key,
    guard: Option<OwnedMutexGuard<()>>,
}

impl Gates {
    pub async fn hold(&self, key: &Key) -> Held<'_> {
        let gate = self.map().entry(key.clone()).or_default().clone();
        // Made before the wait, so that a caller who gives up while waiting still tidies the map.
        let mut held = Held {
            gates: self,
            key: key.clone(),
            guard: None,
        };
        held.guard = Some(gate.lock_owned().await);
        held
    }

    fn map(&self) -> std::sync::MutexGuard<'_, HashMap<Key, Arc<Gate<()>>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.guard = None;
        let mut map = self.gates.map();
        // Only the map still points at it: nobody holds or waits.
        if map
            .get(&self.key)
            .is_some_and(|g| Arc::strong_count(g) == 1)
        {
            map.remove(&self.key);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time::timeout;

    use super::*;

    #[tokio::test]
    async fn one_holds_a_gate_at_a_time_and_unused_gates_are_dropped() {
        let gates = Gates::default();
        let one = ("thread".to_owned(), "agent".to_owned());
        let other = ("thread".to_owned(), "another".to_owned());
        let first = gates.hold(&one).await;
        let beside = gates.hold(&other).await;
        let wait = Duration::from_millis(20);
        assert!(timeout(wait, gates.hold(&one)).await.is_err());
        assert_eq!(gates.map().len(), 2, "giving up leaves the holder's gate");
        drop(first);
        assert!(timeout(wait, gates.hold(&one)).await.is_ok());
        drop(beside);
        assert!(gates.map().is_empty());
    }
}
