//! A second opinion on a call that would run unasked: a System One model says whether it could destroy something or
//! reach other people. It can only add a question for the person, never take one away, and with no model set up (or
//! an unsure one) nothing changes. Secrets are taken out before the model sees the call.

use std::sync::Arc;

use futures::future::BoxFuture;
use vivianne_core::ToolCall;

/// Answers whether the described call is hazardous.
type Ask = dyn Fn(String) -> BoxFuture<'static, bool> + Send + Sync;

#[derive(Clone)]
pub(super) struct Judge(pub(super) Arc<Ask>);

impl std::fmt::Debug for Judge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Judge")
    }
}

/// How much of a call the model is shown, in characters.
const SHOWN: usize = 2_000;

const QUESTION: &str = "Could running this destroy or overwrite data, expose secrets, spend money, change access or \
                        security settings, or send or publish something to other people?";

pub(super) fn system_one() -> Judge {
    Judge(Arc::new(|text| {
        Box::pin(async move {
            crate::watch::judge::yes_no(QUESTION, &text, false)
                .await
                .yes
        })
    }))
}

/// What to judge about `call`: the tools that reach furthest. `None` for the rest.
fn subject(call: &ToolCall) -> Option<String> {
    let far = matches!(call.name.as_str(), "shell" | "terminal_send" | "run_code")
        || (call.name.starts_with("mcp__") && !vivianne_core::is_look_only(&call.name));
    far.then(|| {
        let text = crate::threads::export::redact(&format!("{} {}", call.name, call.args));
        text.chars().take(SHOWN).collect()
    })
}

pub(super) async fn flags(judge: &Judge, call: &ToolCall) -> bool {
    match subject(call) {
        Some(text) => (judge.0)(text).await,
        None => false,
    }
}
