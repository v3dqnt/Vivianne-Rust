//! Questions asked before something that cannot be taken back.

use gpui_kit::{Context, PromptLevel, Window};
use vivianne_tools::confinement::SandboxMode;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancel_is_the_first_choice_and_yes_is_where_the_answer_looks() {
        let buttons = choices("Delete it");
        assert_eq!(buttons[0], "Cancel");
        assert_eq!(buttons[YES], "Delete it");
    }
}

/// Full access is the one choice that takes limits away, so it is confirmed.
#[must_use]
pub fn needs_risk_ok(from: SandboxMode, to: SandboxMode) -> bool {
    to == SandboxMode::DangerFullAccess && from != to
}

/// The buttons of a question about something that cannot be undone: Cancel first, so it is the default and Enter or
/// Escape never does the harm.
fn choices(yes: &str) -> [&str; 2] {
    ["Cancel", yes]
}

/// The index of `yes` in [`choices`].
const YES: usize = 1;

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
        &choices(yes),
        cx,
    );
    cx.spawn(async move |this, cx| {
        if answer.await == Ok(YES) {
            this.update(cx, then).ok();
        }
    })
    .detach();
}
