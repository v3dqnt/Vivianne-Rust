//! Source control: what this computer has, and how commits and pull requests are written, merged and reviewed, for all
//! projects or for one (`vivianne_runtime::source_control`).

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::setting::{SettingGroup, SettingItem, SettingPage};
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, AnyElement, App, Entity, FontWeight, SharedString, Window, div, px};
use vivianne_runtime::source_control::detect::{self, Found};
use vivianne_runtime::source_control::settings::{self, Effective, Layer, Pick, ReviewThread, Writing};
use vivianne_ui_base::diff_prefs;

use crate::widgets::{error_text, muted, strong};

/// What the page keeps while it is open.
#[derive(Default)]
struct State {
    /// The project whose settings are shown; `None` is all projects.
    project: Option<(String, String)>,
    problem: Option<String>,
}

#[derive(Default)]
struct Detected {
    found: Option<(Vec<Found>, Vec<Found>)>,
}

#[derive(Default)]
struct Models(Vec<Pick>);

fn state(window: &mut Window, cx: &mut App) -> Entity<State> {
    window.use_keyed_state("source-control", cx, |_, _| State::default())
}

fn change(state: &Entity<State>, cx: &mut App, change: impl FnOnce(&mut Layer)) {
    let key = state.read(cx).project.as_ref().map(|(key, _)| key.clone());
    let problem = settings::update(key.as_deref(), change).err();
    state.update(cx, |s, _| s.problem = problem);
    cx.refresh_windows();
}

fn shown(state: &Entity<State>, cx: &App) -> Effective {
    // No project has the empty key, so it reads what holds for all.
    let key = state.read(cx).project.as_ref().map_or("", |(key, _)| key.as_str()).to_owned();
    settings::load().effective(&key)
}

/// Choices side by side; the chosen one is bold as well as filled.
fn choices(id: &'static str, said: &[&'static str], chosen: usize, pick: impl Fn(usize, &mut App) + Clone + 'static) -> AnyElement {
    div()
        .flex()
        .gap(px(6.0))
        .children(said.iter().enumerate().map(|(at, label)| {
            let pick = pick.clone();
            let button = Button::new(SharedString::from(format!("{id}-{at}")))
                .small()
                .label(*label)
                .font_weight(if at == chosen { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .on_click(move |_, _, cx| pick(at, cx));
            if at == chosen { button.primary() } else { button.ghost() }
        }))
        .into_any_element()
}

fn row(title: &'static str, about: &'static str, control: AnyElement) -> AnyElement {
    div().flex().flex_col().gap(px(4.0)).child(strong(title)).child(muted(about)).child(control).into_any_element()
}

fn scope_group() -> SettingGroup {
    SettingGroup::new().title("Applies to").item(SettingItem::render(|_, window, cx| {
        let state = state(window, cx);
        let current = state.read(cx).project.clone();
        let label = current.as_ref().map_or_else(|| "All projects".to_owned(), |(_, name)| name.clone());
        let overrides = current.as_ref().is_some_and(|(key, _)| settings::load().projects.contains_key(key));
        let me = state.clone();
        let picker = Button::new("sc-scope").outline().small().label(label).dropdown_caret(true).dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
            let all = me.clone();
            let menu = menu.scrollable(true).item(PopupMenuItem::new("All projects").on_click(move |_, _, cx| {
                all.update(cx, |s, _| s.project = None);
                cx.refresh_windows();
            }));
            vivianne_runtime::projects::list().into_iter().fold(menu, |menu, project| {
                let me = me.clone();
                let Some(path) = project.path else { return menu };
                let name = project.name;
                menu.item(PopupMenuItem::new(name.clone()).on_click(move |_, _, cx| {
                    let picked = (settings::project_key(std::path::Path::new(&path)), name.clone());
                    me.update(cx, |s, _| s.project = Some(picked));
                    cx.refresh_windows();
                }))
            })
        });
        let reset = state.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(picker)
            .child(muted(match (&current, overrides) {
                (None, _) => "These hold for every project that does not set its own.",
                (Some(_), true) => "This project has settings of its own.",
                (Some(_), false) => "This project is the same as all projects until you change something here.",
            }))
            .when(overrides, |column| {
                column.child(Button::new("sc-reset").ghost().small().label("Make it the same as all projects").on_click(move |_, _, cx| change(&reset, cx, |layer| *layer = Layer::default())))
            })
            .when_some(state.read(cx).problem.clone(), |column, why| column.child(error_text(why)))
    }))
}

fn writing_group() -> SettingGroup {
    SettingGroup::new()
        .title("Commits and pull requests")
        .item(SettingItem::render(|_, window, cx| {
            let state = state(window, cx);
            let chosen = usize::from(shown(&state, cx).writing == Writing::Plain);
            row(
                "Commit and pull request writing",
                "Repository conventions: written to match the project's earlier commit subjects.",
                choices("sc-writing", &["Repository conventions", "Plain"], chosen, move |at, cx| {
                    change(&state, cx, |l| l.writing = Some(if at == 0 { Writing::Conventions } else { Writing::Plain }));
                }),
            )
        }))
        .item(SettingItem::render(|_, window, cx| {
            let state = state(window, cx);
            let chosen = usize::from(!shown(&state, cx).follow_templates);
            row(
                "Follow pull request templates",
                "Use the repository's pull request template when it has one.",
                choices("sc-templates", &["On", "Off"], chosen, move |at, cx| change(&state, cx, |l| l.follow_templates = Some(at == 0))),
            )
        }))
        .item(SettingItem::render(|_, window, cx| {
            let state = state(window, cx);
            let models = window.use_keyed_state("sc-models", cx, |_, cx| {
                let me = cx.entity().downgrade();
                crate::backend::run(cx, vivianne_ai::host::discover_models(false), move |found, cx| {
                    let _ = me.update(cx, |models: &mut Models, cx| {
                        models.0 = found.into_iter().filter(|m| !m.is_image_model && !m.is_audio_model).map(|m| Pick { provider: m.provider, model: m.id }).collect();
                        cx.notify();
                    });
                });
                Models::default()
            });
            let all = models.read(cx).0.clone();
            let current = shown(&state, cx).writer;
            let label = current.map_or_else(|| "The app's default model".to_owned(), |p| format!("{} ({})", p.model, p.provider));
            let picker = Button::new("sc-writer").outline().small().label(label).dropdown_caret(true).dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                let me = state.clone();
                let menu = menu.scrollable(true).item(PopupMenuItem::new("The app's default model").on_click(move |_, _, cx| change(&me, cx, |l| l.writer = Some(None))));
                all.iter().fold(menu, |menu, pick| {
                    let (me, pick) = (state.clone(), pick.clone());
                    menu.item(PopupMenuItem::new(format!("{} ({})", pick.model, pick.provider)).on_click(move |_, _, cx| {
                        let pick = pick.clone();
                        change(&me, cx, |l| l.writer = Some(Some(pick)));
                    }))
                })
            });
            row("Source control writer model", "The model that writes commit messages and pull request text.", picker.into_any_element())
        }))
        .item(SettingItem::render(|_, window, cx| {
            let state = state(window, cx);
            let chosen = usize::from(!shown(&state, cx).remove_agent_credits);
            row(
                "Remove agent credits when merging",
                "Takes recognised agent credit lines out of squash and auto-merge messages made here on GitHub, keeping human co-authors. Not for merge queues, stacked pull requests, existing commits, or merges made on github.com or by an agent's own command.",
                choices("sc-credits", &["On", "Off"], chosen, move |at, cx| change(&state, cx, |l| l.remove_agent_credits = Some(at == 0))),
            )
        }))
}

/// Every model that could do a job, looked up once while the page is open. A reviewer must be able to call tools to
/// read the surrounding code.
fn models(window: &mut Window, cx: &mut App) -> Vec<Pick> {
    let models = window.use_keyed_state("sc-models", cx, |_, cx| {
        let me = cx.entity().downgrade();
        crate::backend::run(cx, vivianne_ai::host::discover_models(false), move |found, cx| {
            let _ = me.update(cx, |models: &mut Models, cx| {
                models.0 = found
                    .into_iter()
                    .filter(|m| !m.is_image_model && !m.is_audio_model && m.supports_tools != Some(false))
                    .map(|m| Pick { provider: m.provider, model: m.id })
                    .collect();
                cx.notify();
            });
        });
        Models::default()
    });
    models.read(cx).0.clone()
}

fn review_group() -> SettingGroup {
    SettingGroup::new()
        .title("Pull request review")
        .description("A second model reviews a pull request. It reads the project and the change, and can change nothing.")
        .item(SettingItem::render(|_, window, cx| {
            let state = state(window, cx);
            let all = models(window, cx);
            let current = shown(&state, cx).reviewer;
            let label = current.as_ref().map_or_else(|| "Choose a model".to_owned(), |p| format!("{} ({})", p.model, p.provider));
            let picker = Button::new("sc-reviewer").outline().small().label(label).dropdown_caret(true).dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                all.iter().fold(menu.scrollable(true), |menu, pick| {
                    let (me, pick) = (state.clone(), pick.clone());
                    let checked = current.as_ref() == Some(&pick);
                    menu.item(PopupMenuItem::new(format!("{} ({})", pick.model, pick.provider)).checked(checked).on_click(move |_, _, cx| {
                        let pick = pick.clone();
                        change(&me, cx, |l| l.reviewer = Some(pick));
                    }))
                })
            });
            row("Reviewer model", "Must differ from the model that wrote the pull request.", picker.into_any_element())
        }))
        .item(SettingItem::render(|_, window, cx| {
            let state = state(window, cx);
            let chosen = usize::from(shown(&state, cx).automatic_review);
            row(
                "When it reviews",
                "By hand: a Review with LLM button on the pull request. Automatically: as soon as one of your agents opens a pull request, with no button.",
                choices("sc-trigger", &["By hand", "Automatically"], chosen, move |at, cx| change(&state, cx, |l| l.automatic_review = Some(at == 1))),
            )
        }))
        .item(SettingItem::render(|_, window, cx| {
            let state = state(window, cx);
            let chosen = usize::from(shown(&state, cx).review_thread == ReviewThread::New);
            row(
                "Review thread",
                "Where the review runs and its findings are sent.",
                choices("sc-thread", &["The thread that opened the pull request", "A new thread in the project"], chosen, move |at, cx| {
                    change(&state, cx, |l| l.review_thread = Some(if at == 0 { ReviewThread::Author } else { ReviewThread::New }));
                }),
            )
        }))
}

fn found(found: &Found) -> AnyElement {
    let probe = found.probe;
    let (state, detail) = match (&found.version, probe.used) {
        (Some(version), true) => ("Available", found.account.clone().unwrap_or_else(|| version.clone())),
        (Some(version), false) => ("Found, not used by Vivianne yet", version.clone()),
        (None, _) => ("Not found", probe.hint.to_owned()),
    };
    div()
        .flex()
        .flex_col()
        .child(strong(format!("{}  ·  {state}", probe.name)))
        .child(muted(detail))
        .into_any_element()
}

fn detected_group(title: &'static str, hosts: bool) -> SettingGroup {
    SettingGroup::new().title(title).item(SettingItem::render(move |_, window, cx| {
        let seen = window.use_keyed_state("sc-detected", cx, |_, cx| {
            let me = cx.entity().downgrade();
            crate::backend::run(cx, detect::all(), move |all, cx| {
                let _ = me.update(cx, |seen: &mut Detected, cx| {
                    seen.found = Some(all);
                    cx.notify();
                });
            });
            Detected::default()
        });
        match &seen.read(cx).found {
            None => div().child(muted("Looking…")),
            Some((vcs, providers)) => div().flex().flex_col().gap(px(10.0)).children(if hosts { providers } else { vcs }.iter().map(found)),
        }
    }))
}

fn change_diffs(change: impl FnOnce(&mut diff_prefs::DiffPrefs), cx: &mut App) {
    let mut prefs = diff_prefs::get();
    change(&mut prefs);
    diff_prefs::set(prefs);
    vivianne_ui_base::theme::apply(cx);
    cx.refresh_windows();
}

fn diff_row(title: &'static str, about: &'static str, id: &'static str, said: [&'static str; 2], second: fn(diff_prefs::DiffPrefs) -> bool, set: fn(&mut diff_prefs::DiffPrefs, bool)) -> SettingItem {
    SettingItem::render(move |_, _, _| {
        row(title, about, choices(id, &said, usize::from(second(diff_prefs::get())), move |at, cx| change_diffs(|p| set(p, at == 1), cx)))
    })
}

fn diff_group() -> SettingGroup {
    SettingGroup::new()
        .title("Diffs")
        .description("How every diff is shown. These are for this computer, not per project; an open diff takes them the next time it is opened.")
        .item(diff_row("Diff layout", "Show diffs stacked or side by side.", "diff-layout", ["Stacked", "Side by side"], |p| p.side_by_side, |p, v| p.side_by_side = v))
        .item(diff_row("Hide whitespace changes", "Edits that change only spacing are shown as unchanged lines.", "diff-space", ["Off", "On"], |p| p.hide_whitespace, |p, v| p.hide_whitespace = v))
        .item(diff_row("Default diff file state", "Start with files expanded or collapsed when a diff opens.", "diff-fold", ["Expanded", "Collapsed"], |p| p.folded, |p, v| p.folded = v))
        .item(diff_row(
            "Diff colors",
            "Colours for additions and deletions, change counts included. Blue and orange also replaces green and red elsewhere in the app.",
            "diff-colors",
            ["Red and green", "Blue and orange"],
            |p| p.colors == diff_prefs::Colors::BlueOrange,
            |p, v| p.colors = if v { diff_prefs::Colors::BlueOrange } else { diff_prefs::Colors::RedGreen },
        ))
}

pub fn page() -> SettingPage {
    SettingPage::new("Source control")
        .description("Version control, code hosts, and how commits and pull requests are made.")
        .group(scope_group())
        .group(writing_group())
        .group(review_group())
        .group(diff_group())
        .group(detected_group("Version control", false))
        .group(detected_group("Source control providers", true))
}
