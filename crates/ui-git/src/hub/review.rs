//! The Review tab of a pull request: choose the reviewing model, run it in the thread that opened the pull request (or
//! have it run by itself when an agent opens one), read what it found, and send the chosen findings to the author.
//! The work is in `vivianne_runtime::review`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::{Disableable as _, IconName, Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Anchor, AnyElement, Context, FontWeight, Task, div, px};
use vivianne_runtime::review::{self, Outcome, PullRef, Request, Review, Settings, author, findings, store};
use vivianne_ui_base::error::error_text;
use vivianne_ui_base::focus::Reachable as _;
use vivianne_ui_base::requests::{self, Ask};

use super::prs::Prs;
use super::loading;
use crate::theme::{self, color};

/// How often a review under way is looked at.
const LOOK: Duration = Duration::from_secs(2);
/// The saved threads searched for the one that opened a pull request, newest first.
const SEARCHED: usize = 60;

/// A saved conversation, as the picker shows it.
#[derive(Debug, Clone)]
pub(super) struct Thread {
    id: String,
    title: String,
}

/// What a model is, in the picker.
#[derive(Debug, Clone)]
pub(super) struct Model {
    provider: String,
    id: String,
}

/// What was read for the tab, off the UI thread.
struct Read {
    settings: Settings,
    threads: Vec<Thread>,
    thread: Option<String>,
    author: Option<String>,
    result: Option<Review>,
}

/// The tab's state for the pull request shown.
#[derive(Default)]
pub(super) struct Pane {
    number: i64,
    ready: bool,
    settings: Settings,
    models: Vec<Model>,
    threads: Vec<Thread>,
    thread: Option<String>,
    /// The model of the thread that opened it.
    author: Option<String>,
    result: Option<Review>,
    chosen: BTreeSet<usize>,
    running: bool,
    said: Option<String>,
    problem: Option<String>,
    watch: Option<Task<()>>,
}

fn read(root: &str, pull: &PullRef) -> Read {
    let summaries = vivianne_runtime::store::list(root);
    let threads: Vec<Thread> = summaries.iter().take(SEARCHED).map(|s| Thread { id: s.id.clone(), title: s.title.clone() }).collect();
    // A saved link first; else the saved thread whose own call opened it. A mention is not evidence.
    let thread = store::link(pull).or_else(|| {
        let found = threads.iter().find(|t| vivianne_runtime::store::load(&t.id).is_some_and(|saved| author::opened(&saved.history, pull)))?;
        let _ = store::set_link(pull, &found.id);
        Some(found.id.clone())
    });
    Read {
        settings: store::settings(Path::new(root)),
        author: thread.as_deref().and_then(vivianne_runtime::store::load).map(|saved| saved.model),
        threads,
        thread,
        result: store::review(pull),
    }
}

/// One line saying where the review stands against the pull request's newest commit.
fn standing(result: &Review, head: &str) -> String {
    let mut said = format!("Reviewed by {}", result.reviewer.model);
    if !head.is_empty() && !result.head.is_empty() && result.head != head {
        said.push_str(" for an older commit");
    }
    if !result.left_out.is_empty() {
        said.push_str(&format!(". Partial: {} changed file(s) were not shown to it", result.left_out.len()));
    }
    said.push('.');
    said
}

impl Prs {
    fn pull_ref(&self, number: i64) -> Option<PullRef> {
        Some(PullRef { repo: self.repository_name()?.to_owned(), number: u64::try_from(number).ok()? })
    }

    /// Reads what the tab shows for the open pull request, once per pull request.
    pub(super) fn load_review(&mut self, cx: &mut Context<Self>) {
        let Some(number) = self.picked_number() else { return };
        if self.review.number == number && self.review.ready {
            return;
        }
        self.review = Pane { number, ..Pane::default() };
        self.reread(cx);
        let view = cx.entity().downgrade();
        crate::backend::run(cx, vivianne_ai::host::discover_models(false), move |found, cx| {
            view.update(cx, |this, cx| {
                // A reviewer has to read the surrounding code, so a model known not to call tools is not offered.
                this.review.models = found
                    .into_iter()
                    .filter(|m| m.supports_tools != Some(false) && !m.is_image_model && !m.is_audio_model)
                    .map(|m| Model { provider: m.provider, id: m.id })
                    .collect();
                cx.notify();
            })
            .ok();
        });
    }

    fn reread(&mut self, cx: &mut Context<Self>) {
        let number = self.review.number;
        let Some(pull) = self.pull_ref(number) else { return };
        let root = self.root_folder().to_owned();
        let view = cx.entity().downgrade();
        let asked = pull.clone();
        crate::backend::run(
            cx,
            async move { tokio::task::spawn_blocking(move || read(&root, &asked)).await.ok() },
            move |found, cx| {
                view.update(cx, |this, cx| {
                    let Some(found) = found.filter(|_| this.review.number == number) else { return };
                    if this.review.result != found.result {
                        this.review.chosen.clear();
                    }
                    let pane = &mut this.review;
                    pane.ready = true;
                    pane.settings = found.settings;
                    pane.threads = found.threads;
                    pane.thread = found.thread;
                    pane.author = found.author;
                    pane.result = found.result;
                    pane.running = review::running(&pull);
                    if pane.running {
                        this.watch_review(cx);
                    }
                    cx.notify();
                })
                .ok();
            },
        );
    }

    fn watch_review(&mut self, cx: &mut Context<Self>) {
        let Some(pull) = self.pull_ref(self.review.number) else { return };
        self.review.watch = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK).await;
                if review::running(&pull) {
                    continue;
                }
                let _ = this.update(cx, |this, cx| {
                    this.review.running = false;
                    this.reread(cx);
                });
                return;
            }
        }));
    }

    fn keep(&mut self, settings: Settings, cx: &mut Context<Self>) {
        match store::set_settings(Path::new(self.root_folder()), &settings) {
            Ok(()) => self.review.settings = settings,
            Err(why) => self.review.problem = Some(why),
        }
        cx.notify();
    }

    fn choose_thread(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(pull) = self.pull_ref(self.review.number) else { return };
        match store::set_link(&pull, &id) {
            Ok(()) => {
                self.review.thread = Some(id);
                self.reread(cx);
            }
            Err(why) => self.review.problem = Some(why),
        }
        cx.notify();
    }

    fn run_review(&mut self, cx: &mut Context<Self>) {
        let (Some(pull), Some(thread)) = (self.pull_ref(self.review.number), self.review.thread.clone()) else { return };
        let request = Request { folder: PathBuf::from(self.root_folder()), thread, pull, author: None };
        self.review.running = true;
        self.review.problem = None;
        self.review.said = None;
        let view = cx.entity().downgrade();
        crate::backend::run(cx, review::start(request), move |started, cx| {
            view.update(cx, |this, cx| {
                match started {
                    Ok(()) => this.watch_review(cx),
                    Err(why) => {
                        this.review.running = false;
                        this.review.problem = Some(why);
                    }
                }
                cx.notify();
            })
            .ok();
        });
        cx.notify();
    }

    fn send_findings(&mut self, cx: &mut Context<Self>) {
        let (Some(result), Some(thread)) = (&self.review.result, self.review.thread.clone()) else { return };
        let Outcome::Findings(all) = &result.outcome else { return };
        let chosen: Vec<_> = all.iter().enumerate().filter(|(at, _)| self.review.chosen.contains(at)).map(|(_, f)| f.clone()).collect();
        if chosen.is_empty() {
            return;
        }
        let number = u64::try_from(self.review.number).unwrap_or(0);
        let text = findings::to_author(number, &result.reviewer.model, &chosen);
        self.review.said = Some(format!("Sent {} to the author's thread.", vivianne_ui_base::text::plural(u64::try_from(chosen.len()).unwrap_or(0), "finding", "findings")));
        self.review.chosen.clear();
        requests::ask(Ask::Deliver { thread, text });
        cx.notify();
    }

    fn setup(&self, cx: &mut Context<Self>) -> AnyElement {
        let pane = &self.review;
        let me = cx.entity().downgrade();
        let models = pane.models.clone();
        let current = pane.settings.reviewer.clone();
        let label = current.as_ref().map_or_else(|| "Choose a reviewer model".to_owned(), |r| format!("{} ({})", r.model, r.provider));
        let picker = Button::new("review-model")
            .outline()
            .small()
            .label(label)
            .dropdown_caret(true)
            .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                models.iter().fold(menu.scrollable(true), |menu, model| {
                    let (me, model) = (me.clone(), model.clone());
                    let checked = current.as_ref().is_some_and(|r| r.provider == model.provider && r.model == model.id);
                    menu.item(PopupMenuItem::new(format!("{} ({})", model.id, model.provider)).checked(checked).on_click(move |_, _, cx| {
                        let model = model.clone();
                        let _ = me.update(cx, |this, cx| {
                            let mut settings = this.review.settings.clone();
                            settings.reviewer = Some(store::Reviewer { provider: model.provider, model: model.id });
                            this.keep(settings, cx);
                        });
                    }))
                })
            });
        let when = |id: &'static str, said: &'static str, automatic: bool, cx: &mut Context<Self>| {
            Button::new(id)
                .ghost()
                .small()
                .label(said)
                .selected(pane.settings.automatic == automatic)
                .font_weight(if pane.settings.automatic == automatic { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .on_click(cx.listener(move |this, _, _, cx| {
                    let mut settings = this.review.settings.clone();
                    settings.automatic = automatic;
                    this.keep(settings, cx);
                }))
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(picker)
            .child(when("review-by-hand", "Review with the button", false, cx))
            .child(when("review-auto", "Also when an agent opens a pull request", true, cx))
            .into_any_element()
    }

    fn author_line(&self, cx: &mut Context<Self>) -> AnyElement {
        let pane = &self.review;
        let me = cx.entity().downgrade();
        let threads = pane.threads.clone();
        let current = pane.thread.clone();
        let title = current.as_ref().and_then(|id| threads.iter().find(|t| &t.id == id)).map(|t| t.title.clone());
        let label = match (&title, &current) {
            (Some(title), _) => title.clone(),
            (None, Some(_)) => "A saved thread".to_owned(),
            (None, None) => "Choose the thread".to_owned(),
        };
        let picker = Button::new("review-thread")
            .ghost()
            .small()
            .label(vivianne_runtime::session_stats::preview(&label, 48))
            .dropdown_caret(true)
            .tooltip("The thread that opened this pull request")
            .dropdown_menu_with_anchor(Anchor::TopLeft, move |menu, _, _| {
                threads.iter().fold(menu.scrollable(true), |menu, thread| {
                    let (me, id) = (me.clone(), thread.id.clone());
                    let checked = current.as_deref() == Some(thread.id.as_str());
                    menu.item(PopupMenuItem::new(vivianne_runtime::session_stats::preview(&thread.title, 60)).checked(checked).on_click(move |_, _, cx| {
                        let id = id.clone();
                        let _ = me.update(cx, |this, cx| this.choose_thread(id, cx));
                    }))
                })
            });
        let said = match (&pane.thread, &pane.author) {
            (Some(_), Some(model)) => format!("opened with {model}"),
            (Some(_), None) => "that thread is no longer saved".to_owned(),
            (None, _) => "No thread of this project is known to have opened it.".to_owned(),
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child("Author thread")
            .child(picker)
            .child(div().text_color(color(theme::palette().ink_muted)).child(said))
            .into_any_element()
    }

    fn found(&self, head: &str, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = theme::palette();
        let pane = &self.review;
        let Some(result) = &pane.result else {
            return vec![div().text_color(color(p.ink_muted)).child("Not reviewed yet.").into_any_element()];
        };
        let all = match &result.outcome {
            Outcome::Failed(why) => return vec![error_text(why.clone()).into_any_element()],
            Outcome::Findings(all) => all,
        };
        let mut shown = vec![div().text_color(color(p.ink_muted)).child(standing(result, head)).into_any_element()];
        if all.is_empty() {
            shown.push(div().child("No defects found.").into_any_element());
            return shown;
        }
        for (at, finding) in all.iter().enumerate() {
            let chosen = pane.chosen.contains(&at);
            shown.push(
                div()
                    .id(("finding", at))
                    .flex()
                    .items_start()
                    .gap(px(10.0))
                    .p(px(10.0))
                    .rounded(px(theme::RADIUS_CONTROL))
                    .bg(color(if chosen { p.surface_2 } else { p.surface_1 }))
                    .cursor_pointer()
                    .hover(|style| style.bg(color(theme::palette().surface_2)))
                    .active(theme::pressed)
                    .reachable_list()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.review.chosen.remove(&at) {
                            this.review.chosen.insert(at);
                        }
                        cx.notify();
                    }))
                    .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).child(if chosen { "[x]" } else { "[ ]" }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!("{}  {}", finding.severity.label(), finding.location)))
                            .child(super::markdown(format!("finding-{at}"), &finding.text)),
                    )
                    .into_any_element(),
            );
        }
        let count = pane.chosen.len();
        shown.push(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    Button::new("review-send")
                        .primary()
                        .small()
                        .label(format!("Send {count} to the author"))
                        .disabled(count == 0 || pane.thread.is_none())
                        .on_click(cx.listener(|this, _, _, cx| this.send_findings(cx))),
                )
                .child(Button::new("review-all").ghost().small().label("Select all").on_click(cx.listener(move |this, _, _, cx| {
                    let every = match this.review.result.as_ref().map(|r| &r.outcome) {
                        Some(Outcome::Findings(all)) => (0..all.len()).collect(),
                        _ => BTreeSet::new(),
                    };
                    this.review.chosen = every;
                    cx.notify();
                })))
                .into_any_element(),
        );
        shown
    }

    pub(super) fn review_tab(&self, number: i64, head: &str, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = theme::palette();
        if self.review.number != number || !self.review.ready {
            return vec![loading()];
        }
        let pane = &self.review;
        let ready = pane.settings.reviewer.is_some() && pane.thread.is_some() && !pane.running;
        let pull = self.pull_ref(number);
        let run = if pane.running {
            Button::new("review-stop").outline().small().icon(IconName::Close).label("Stop the review").on_click(cx.listener(move |_, _, _, _| {
                if let Some(pull) = &pull {
                    review::stop(pull);
                }
            }))
        } else {
            let again = pane.result.is_some();
            Button::new("review-run")
                .primary()
                .small()
                .label(if again { "Review again" } else { "Review" })
                .disabled(!ready)
                .on_click(cx.listener(|this, _, _, cx| this.run_review(cx)))
        };
        let mut shown = vec![self.setup(cx), self.author_line(cx), div().flex().child(run).into_any_element()];
        if pane.running {
            shown.push(vivianne_ui_base::motion::busy("Reviewing…").into_any_element());
        }
        if let Some(why) = &pane.problem {
            shown.push(error_text(why.clone()).into_any_element());
        }
        if let Some(said) = &pane.said {
            shown.push(div().text_color(color(p.ink_muted)).child(said.clone()).into_any_element());
        }
        shown.extend(self.found(head, cx));
        shown
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vivianne_runtime::review::Reviewer;

    #[test]
    fn an_old_or_partial_review_says_so() {
        let mut result = Review {
            head: "a".into(),
            reviewer: Reviewer { provider: "p".into(), model: "m".into() },
            thread: "t".into(),
            at: 0,
            left_out: Vec::new(),
            outcome: Outcome::Findings(Vec::new()),
        };
        assert_eq!(standing(&result, "a"), "Reviewed by m.");
        result.left_out.push("Cargo.lock".into());
        let said = standing(&result, "b");
        assert!(said.contains("older commit") && said.contains("Partial"), "{said}");
    }
}
