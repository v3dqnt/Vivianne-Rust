//! The file access mode new conversations start in (`sandbox` in `settings.json`). Open conversations keep theirs;
//! the composer changes one at a time.

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::setting::{SettingGroup, SettingItem};
use gpui_kit::prelude::*;
use gpui_kit::{App, Entity, PromptLevel, SharedString, Window, div, px};
use vivianne_tools::confinement::{self, SandboxMode};

use crate::settings::widgets::muted;

pub fn group() -> SettingGroup {
    SettingGroup::new()
        .title("File access")
        .description("What commands and edits may write in new conversations. A project's own setting, or VIV_SANDBOX, wins over this one.")
        .item(SettingItem::render(|_options, window, cx| {
            // Read once while the page is open, then kept with what is picked.
            let current = window.use_keyed_state("sandbox-default", cx, |_, _| {
                let stored = vivianne_ai::host::settings_blocking();
                confinement::mode_from_setting(stored["sandbox"].as_str()).0
            });
            let chosen = *current.read(cx);
            let overridden = std::env::var_os("VIV_SANDBOX").is_some();
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(div().flex().gap(px(6.0)).children(SandboxMode::ALL.into_iter().map(|mode| {
                    let current = current.clone();
                    let button = Button::new(SharedString::from(mode.as_str()))
                        .small()
                        .label(confinement::label(mode))
                        .on_click(move |_, window, cx| pick(current.clone(), mode, window, cx));
                    if mode == chosen { button.primary() } else { button.ghost() }
                })))
                .child(muted(confinement::hint(chosen)))
                .when(overridden, |column| {
                    column.child(muted("VIV_SANDBOX is set, so it is what new conversations get."))
                })
        }))
}

fn pick(current: Entity<SandboxMode>, mode: SandboxMode, window: &mut Window, cx: &mut App) {
    let from = *current.read(cx);
    if !crate::chat::needs_risk_ok(from, mode) {
        save(current, mode, cx);
        return;
    }
    let answer = window.prompt(
        PromptLevel::Warning,
        "Make Full access the default?",
        Some("New conversations could then write anywhere you can, outside the project too. Only use it when you trust the tasks to come."),
        &["Enable Full access", "Cancel"],
        cx,
    );
    cx.spawn(async move |cx| {
        if answer.await == Ok(0) {
            cx.update(|cx| save(current, mode, cx));
        }
    })
    .detach();
}

fn save(current: Entity<SandboxMode>, mode: SandboxMode, cx: &mut App) {
    crate::backend::run(
        cx,
        async move {
            vivianne_ai::host::update_settings(move |s| s["sandbox"] = mode.as_str().into()).await
        },
        move |result, cx| match result {
            Ok(()) => {
                current.update(cx, |shown, _| *shown = mode);
                cx.refresh_windows();
            }
            Err(why) => eprintln!("vivianne: could not save the file access setting: {why}"),
        },
    );
}
