//! What this computer has for version control and code hosts, one row each: its version, who is signed in, how to get
//! it when it is missing, and a switch only where turning it off changes what Vivianne does.

use std::collections::BTreeSet;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::setting::{SettingGroup, SettingItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, SharedString, Window, div, px};
use vivianne_runtime::source_control::detect::{self, Found};

use super::{change, shown, state};
use crate::theme::{self, color};
use crate::widgets::{muted, strong};

#[derive(Default)]
struct Detected {
    found: Option<(Vec<Found>, Vec<Found>)>,
    open: BTreeSet<&'static str>,
}

fn look(cx: &mut Context<Detected>) {
    let me = cx.entity().downgrade();
    crate::backend::run(cx, detect::all(), move |all, cx| {
        let _ = me.update(cx, |seen: &mut Detected, cx| {
            seen.found = Some(all);
            cx.notify();
        });
    });
}

fn detected(window: &mut Window, cx: &mut App) -> Entity<Detected> {
    window.use_keyed_state("sc-detected", cx, |_, cx| {
        look(cx);
        Detected::default()
    })
}

/// What one row says under its name.
fn standing(found: &Found, token: bool) -> String {
    let probe = found.probe;
    match (probe.name, &found.version) {
        ("GitHub", _) if found.account.is_some() => found.account.clone().unwrap_or_default(),
        ("GitHub", _) if token => "Uses the token saved in Settings.".to_owned(),
        ("GitHub", Some(_)) => "The GitHub CLI is not signed in.".to_owned(),
        ("GitHub", None) => "Not set up.".to_owned(),
        ("Jujutsu", _) => "Coming soon.".to_owned(),
        (_, Some(_)) if probe.used => "Available.".to_owned(),
        (_, Some(_)) => "Found on this computer. Vivianne does not work with it yet.".to_owned(),
        (_, None) => "Not found. Vivianne does not work with it yet.".to_owned(),
    }
}

fn card(name: &str, version: Option<&str>, said: String, control: Option<AnyElement>, more: Option<AnyElement>) -> gpui_kit::Div {
    let p = theme::palette();
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .p(px(12.0))
        .rounded(px(theme::RADIUS_SURFACE))
        .border_1()
        .border_color(color(p.hairline))
        .bg(color(p.surface_1))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().flex().flex_wrap().gap(px(8.0)).child(strong(name.to_owned())).children(version.map(|v| muted(v.to_owned()))))
                        .child(muted(said)),
                )
                .children(control),
        )
        .children(more)
}

fn tool(found: &Found, seen: &Entity<Detected>, window: &mut Window, cx: &mut App) -> AnyElement {
    let name = found.probe.name;
    let open = seen.read(cx).open.contains(name);
    let scope = state(window, cx);
    let switch = (name == "GitHub").then(|| {
        let on = shown(&scope, cx).github;
        Switch::new("sc-github")
            .label(if on { "On" } else { "Off" })
            .checked(on)
            .on_click(move |on, _, cx| {
                let on = *on;
                change(&scope, cx, |l| l.github = Some(on));
            })
            .into_any_element()
    });
    let me = seen.clone();
    let expand = Button::new(SharedString::from(format!("sc-more-{name}")))
        .ghost()
        .xsmall()
        .icon(if open { IconName::ChevronUp } else { IconName::ChevronDown })
        .tooltip(if open { "Less" } else { "How to set it up" })
        .on_click(move |_, _, cx| {
            me.update(cx, |seen, cx| {
                if !seen.open.remove(name) {
                    seen.open.insert(name);
                }
                cx.notify();
            });
        });
    let token = name == "GitHub" && vivianne_ai::host::stored_api_key("github").is_some();
    let control = div().flex().items_center().gap(px(8.0)).children(switch).child(expand).into_any_element();
    let more = open.then(|| {
        let about = if name == "GitHub" {
            format!("{} Off: Pull requests, Issues, Actions and Releases here ask GitHub nothing and no review starts. Commands your agents run are not affected.", found.probe.hint)
        } else {
            found.probe.hint.to_owned()
        };
        muted(about).into_any_element()
    });
    card(name, found.version.as_deref(), standing(found, token), Some(control), more).into_any_element()
}

fn list(hosts: bool, window: &mut Window, cx: &mut App) -> gpui_kit::Div {
    let seen = detected(window, cx);
    let column = div().w_full().flex().flex_col().gap(px(8.0));
    let Some(found) = seen.read(cx).found.as_ref().map(|(vcs, providers)| if hosts { providers.clone() } else { vcs.clone() }) else {
        return column.child(muted("Looking\u{2026}"));
    };
    let column = column.children(found.iter().map(|f| tool(f, &seen, window, cx)).collect::<Vec<_>>());
    if hosts {
        column.child(card("Bitbucket", None, "Not supported yet.".to_owned(), None, None))
    } else {
        let me = seen.clone();
        column.child(div().flex().child(Button::new("sc-again").ghost().small().label("Refresh").on_click(move |_, _, cx| {
            me.update(cx, |seen, cx| {
                seen.found = None;
                look(cx);
                cx.notify();
            });
        })))
    }
}

pub(super) fn version_control() -> SettingGroup {
    SettingGroup::new().title("Version control").item(SettingItem::render(|_, window, cx| list(false, window, cx)))
}

pub(super) fn providers() -> SettingGroup {
    SettingGroup::new().title("Source control providers").item(SettingItem::render(|_, window, cx| list(true, window, cx)))
}
