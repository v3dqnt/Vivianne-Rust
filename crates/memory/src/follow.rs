//! Memory's vectors belong to the engine that made them, so a changed engine means indexing again.

use tokio::sync::broadcast::error::RecvError;
use vivianne_ai::events::Events;
use vivianne_ai::host::REEMBED_EVENT;

/// Calls `redo` each time the embedding engine is said to have changed (a local model installed or removed, another
/// cloud engine saved). Needs a running tokio runtime.
pub fn follow_reembed(app: &Events, redo: impl Fn() + Send + 'static) {
    let mut events = app.subscribe();
    tokio::spawn(async move {
        loop {
            match events.recv().await {
                Ok((name, _)) if name == REEMBED_EVENT => redo(),
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => break,
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_changed_engine_is_followed_by_indexing_again() {
        let app = Events::new();
        let (seen, mut asked) = tokio::sync::mpsc::unbounded_channel();
        follow_reembed(&app, move || {
            let _ = seen.send(());
        });
        let _ = app.emit("something-else", ());
        vivianne_ai::host::reembed_everywhere(&app);
        let got = tokio::time::timeout(std::time::Duration::from_secs(5), asked.recv()).await;
        assert!(got.is_ok_and(|v| v.is_some()));
        assert!(
            asked.try_recv().is_err(),
            "only the engine's own event counts"
        );
    }
}
