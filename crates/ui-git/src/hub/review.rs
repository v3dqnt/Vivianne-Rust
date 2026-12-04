//! A second model's review on a pull request's page: a button when reviews are run by hand, what the reviewer found,
//! and sending the chosen findings back. The model, the trigger and the thread are chosen in Settings > Source
//! control; the work is in `vivianne_runtime::review`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Disableable as _, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, FontWeight, Task, div, px};
use vivianne_runtime::review::{self, Outcome, PullRef, Request, Review, findings, store};
use vivianne_ui_base::error::error_text;
use vivianne_ui_base::focus::Reachable as _;
use vivianne_ui_base::requests::{self, Ask};

use super::prs::Prs;
use crate::theme::{self, color};

/// How often a review under way is looked at.
const LOOK: Duration = Duration::from_secs(2);
/// What was read for the page, off the UI thread.
struct Read {
    settings: store::Settings,
    result: Option<Review>,
    guides: bool,
}

/// The review part of the pull request shown.
#[derive(Default)]
pub(super) struct Pane {
    pub(super) number: i64,
    ready: bool,
    settings: store::Settings,
    result: Option<Review>,
    chosen: BTreeSet<usize>,
    running: bool,
    said: Option<String>,
    problem: Option<String>,
    watch: Option<Task<()>>,
    /// Review guides are on for the project.
    pub(super) guides: bool,
    pub(super) explaining: bool,
    pub(super) guide: Option<Result<String, String>>,
}

fn read(root: &str, pull: &PullRef) -> Read {
    let guides = vivianne_runtime::source_control::settings::effective(Path::new(root)).review_guides;
    Read { settings: store::settings(Path::new(root)), result: store::review(pull), guides }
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
    pub(super) fn pull_ref(&self, number: i64) -> Option<PullRef> {
        Some(PullRef { repo: self.repository_name()?.to_owned(), number: u64::try_from(number).ok()? })
    }

    /// Reads what the page shows about reviewing the open pull request.
    pub(super) fn load_review(&mut self, cx: &mut Context<Self>) {
        let Some(number) = self.picked_number() else { return };
        self.review.number = number;
        self.reread(cx);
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
                    pane.guides = found.guides;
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

    fn run_review(&mut self, cx: &mut Context<Self>) {
        let Some(pull) = self.pull_ref(self.review.number) else { return };
        let request = Request { folder: PathBuf::from(self.root_folder()), pull, opened_in: None, author: None };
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
        let Some(result) = &self.review.result else { return };
        // The findings go back to the thread the review ran in.
        let thread = result.thread.clone();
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

    fn found(&self, head: &str, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = theme::palette();
        let pane = &self.review;
        let Some(result) = &pane.result else {
            return Vec::new();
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
                        .label(format!("Send {count} to the thread"))
                        .disabled(count == 0)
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

    /// The review part of pull request `number`: nothing until it is read; with automatic reviews, only what a
    /// review is doing or found.
    pub(super) fn review_block(&self, number: i64, head: &str, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = theme::palette();
        let muted = |said: &str| div().text_size(theme::rem(theme::TEXT_SM)).text_color(color(p.ink_muted)).child(said.to_owned()).into_any_element();
        let pane = &self.review;
        if pane.number != number || !pane.ready {
            return Vec::new();
        }
        let mut shown = Vec::new();
        if pane.running {
            let pull = self.pull_ref(number);
            shown.push(vivianne_ui_base::motion::busy("Reviewing\u{2026}").into_any_element());
            shown.push(
                div()
                    .flex()
                    .child(Button::new("review-stop").outline().xsmall().icon(IconName::Close).label("Stop the review").on_click(cx.listener(move |_, _, _, _| {
                        if let Some(pull) = &pull {
                            review::stop(pull);
                        }
                    })))
                    .into_any_element(),
            );
        } else if !pane.settings.automatic {
            let chosen = pane.settings.reviewer.is_some();
            shown.push(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        Button::new("review-run")
                            .outline()
                            .small()
                            .icon(IconName::Eye)
                            .label(if pane.result.is_some() { "Review again with LLM" } else { "Review with LLM" })
                            .disabled(!chosen)
                            .on_click(cx.listener(|this, _, _, cx| this.run_review(cx))),
                    )
                    .when(!chosen, |row| row.child(muted("Choose a reviewer model in Settings > Source control.")))
                    .into_any_element(),
            );
        }
        if let Some(why) = &pane.problem {
            shown.push(error_text(why.clone()).into_any_element());
        }
        if let Some(said) = &pane.said {
            shown.push(muted(said));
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
