//! What this computer has for version control and code hosts, one row each: its version, who is signed in, how to get
//! it when it is missing, an Install button where the package manager has it (asked twice, with the command shown), and
//! a switch only where turning it off changes what Vivianne does.

use std::collections::{BTreeMap, BTreeSet};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::setting::{SettingGroup, SettingItem};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{Disableable as _, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Entity, SharedString, Window, div, px};
use vivianne_runtime::source_control::detect::{self, Found};
use vivianne_runtime::source_control::install::{self, Manager, Plan};

use super::{change, shown, state};
use crate::theme::{self, color};
use crate::widgets::{error_text, muted, strong};

#[derive(Default)]
struct Detected {
    found: Option<(Vec<Found>, Vec<Found>)>,
    open: BTreeSet<&'static str>,
    manager: Option<Manager>,
    /// The install whose command is shown, waiting for the second click.
    asking: Option<&'static str>,
    installing: Option<&'static str>,
    /// How each install ended.
    ended: BTreeMap<&'static str, Result<(), String>>,
}

fn look(cx: &mut Context<Detected>) {
    let me = cx.entity().downgrade();
    crate::backend::run(cx, async { futures::future::join(detect::all(), install::manager()).await }, move |(all, manager), cx| {
        let _ = me.update(cx, |seen: &mut Detected, cx| {
            seen.found = Some(all);
            seen.manager = manager;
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

fn run_install(seen: &Entity<Detected>, plan: Plan, cx: &mut App) {
    seen.update(cx, |s, cx| {
        s.asking = None;
        s.installing = Some(plan.name);
        s.ended.remove(plan.name);
        let me = cx.entity().downgrade();
        crate::backend::run(cx, install::install(plan), move |done, cx| {
            let _ = me.update(cx, |s: &mut Detected, cx| {
                s.installing = None;
                s.ended.insert(plan.name, done);
                // Looked at again either way: a failure may still have left the tool behind.
                look(cx);
                cx.notify();
            });
        });
        cx.notify();
    });
}

/// The Install button of a missing tool, and under its row the command waiting to be confirmed or how it ended.
fn installing(found: &Found, seen: &Entity<Detected>, cx: &App) -> (Option<AnyElement>, Vec<AnyElement>) {
    let name = found.probe.name;
    let now = seen.read(cx);
    let plan = now.manager.filter(|_| found.version.is_none()).and_then(|m| Plan::of(m, name));
    let mut under = Vec::new();
    match now.ended.get(name) {
        Some(Ok(())) => {
            let next = if name == "GitHub" { " Then sign in with `gh auth login` in a terminal, or add a token in Settings." } else { "" };
            under.push(muted(format!("Installed. Restart Vivianne to use it everywhere.{next}")).into_any_element());
        }
        Some(Err(why)) => under.push(error_text(why.clone()).into_any_element()),
        None => {}
    }
    let Some(plan) = plan else { return (None, under) };
    if now.installing == Some(name) {
        under.push(vivianne_ui_base::motion::busy("Installing\u{2026}").into_any_element());
        return (None, under);
    }
    if now.asking == Some(name) {
        let (yes, no) = (seen.clone(), seen.clone());
        under.push(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(div().text_size(theme::rem(theme::TEXT_SM)).font_family(theme::MONO).child(plan.command()))
                .child(muted(plan.terms()))
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(Button::new(SharedString::from(format!("sc-yes-{name}"))).primary().small().label("Run this command").on_click(move |_, _, cx| run_install(&yes, plan, cx)))
                        .child(Button::new(SharedString::from(format!("sc-no-{name}"))).ghost().small().label("Cancel").on_click(move |_, _, cx| {
                            no.update(cx, |s, cx| {
                                s.asking = None;
                                cx.notify();
                            });
                        })),
                )
                .into_any_element(),
        );
        return (None, under);
    }
    let me = seen.clone();
    let button = Button::new(SharedString::from(format!("sc-install-{name}")))
        .outline()
        .small()
        .icon(IconName::ArrowDown)
        .label("Install")
        .disabled(now.installing.is_some())
        .on_click(move |_, _, cx| {
            me.update(cx, |s, cx| {
                s.asking = Some(name);
                cx.notify();
            });
        })
        .into_any_element();
    (Some(button), under)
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

fn card(name: &str, version: Option<&str>, said: String, control: Option<AnyElement>, more: Vec<AnyElement>) -> gpui_kit::Div {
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
    let (button, mut more) = installing(found, seen, cx);
    let control = div().flex().items_center().gap(px(8.0)).children(button).children(switch).child(expand).into_any_element();
    more.extend(open.then(|| {
        let about = if name == "GitHub" {
            format!("{} Off: Pull requests, Issues, Actions and Releases here ask GitHub nothing and no review starts. Commands your agents run are not affected.", found.probe.hint)
        } else {
            found.probe.hint.to_owned()
        };
        muted(about).into_any_element()
    }));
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
        column.child(card("Bitbucket", None, "Not supported yet.".to_owned(), None, Vec::new()))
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
