//! A way for the screens to run async work on the app's services and get the answer back on the UI thread. The
//! services themselves are `vivianne_host::services`.

use std::future::Future;

use gpui_kit::App;
pub use vivianne_host::services::{
    Services as Backend, get, init, start_dev_server, start_memory, sync_machines,
};

/// Closes the services when the app quits. GPUI waits for this a moment (a fraction of a second).
pub fn flush_on_quit(cx: &mut App) {
    cx.on_app_quit(|_cx| async {
        if let Some(done) = spawn(vivianne_host::services::shutdown()) {
            let _ = done.await;
        }
    })
    .detach();
}

/// Runs `work` on the async runtime and calls `done` with its answer on the UI thread. Nothing happens
/// if the services never opened.
pub fn run<T: Send + 'static>(
    cx: &mut App,
    work: impl Future<Output = T> + Send + 'static,
    done: impl FnOnce(T, &mut App) + 'static,
) {
    let Some(backend) = get() else { return };
    let (tx, rx) = futures::channel::oneshot::channel();
    backend.handle().spawn(async move {
        let _ = tx.send(work.await);
    });
    cx.spawn(async move |cx| {
        if let Ok(answer) = rx.await {
            cx.update(|cx| done(answer, cx));
        }
    })
    .detach();
}

/// Starts `work` on the async runtime and gives back where its answer will arrive, for code that waits for it
/// inside its own async task. `None` if the services never opened.
pub fn spawn<T: Send + 'static>(
    work: impl Future<Output = T> + Send + 'static,
) -> Option<futures::channel::oneshot::Receiver<T>> {
    let backend = get()?;
    let (tx, rx) = futures::channel::oneshot::channel();
    backend.handle().spawn(async move {
        let _ = tx.send(work.await);
    });
    Some(rx)
}

/// Notes how a coding agent's sign-in ended: which agent and the outcome, nothing else.
pub fn note_sign_in(agent: &str, result: &Result<vivianne_providers::acp::AuthState, String>) {
    use vivianne_providers::acp::AuthState;
    let outcome = match result {
        Ok(AuthState::SignedIn) => "signed_in",
        Ok(AuthState::NeedsSignIn(_)) => "needs_sign_in",
        Ok(AuthState::Failed(_)) | Err(_) => "failed",
    };
    vivianne_telemetry::track(
        "agent.sign_in",
        serde_json::json!({ "agent": agent, "outcome": outcome }),
    );
}
