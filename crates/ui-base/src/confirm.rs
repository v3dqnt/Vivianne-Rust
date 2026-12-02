//! Questions asked before something that cannot be taken back.

use gpui_kit::{Context, PromptLevel, Window};
use vivianne_tools::confinement::SandboxMode;

/// Full access is the one choice that takes limits away, so it is confirmed.
#[must_use]
pub fn needs_risk_ok(from: SandboxMode, to: SandboxMode) -> bool {
    to == SandboxMode::DangerFullAccess && from != to
}

/// Asks, and runs `then` only if the person picks `yes`.
pub fn confirm<T: 'static>(
    window: &mut Window,
    cx: &mut Context<T>,
    title: &str,
    detail: &str,
    yes: &str,
    then: impl FnOnce(&mut T, &mut Context<T>) + 'static,
) {
    let answer = window.prompt(
        PromptLevel::Warning,
        title,
        Some(detail),
        &[yes, "Cancel"],
        cx,
    );
    cx.spawn(async move |this, cx| {
        if answer.await == Ok(0) {
            this.update(cx, then).ok();
        }
    })
    .detach();
}
