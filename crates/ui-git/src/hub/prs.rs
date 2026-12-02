//! The pull requests tab: the list, and the picked one with its checks, reviews, files and conversation.

use gpui_kit::component::Icon;
use gpui_kit::component::diff::DiffState;

use super::pr_detail::{state_of, whole_patch};
use super::*;
use crate::diff_view::diff_view;
use crate::page;

/// Pull requests asked for in one page.
const PER_PAGE: usize = 50;

/// The parts of an open pull request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tab {
    Conversation,
    Files,
    Checks,
    /// A second model's review of it.
    Review,
}

pub(super) struct PrDetail {
    pub(super) number: i64,
    pub(super) tab: Tab,
    pub(super) pr: Load<Value>,
    pub(super) files: Load<Vec<Value>>,
    pub(super) checks: Load<Vec<Value>>,
    pub(super) reviews: Load<Vec<Value>>,
}

/// What to do about a pull request somebody asked to be shown, given the list as it is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Next {
    /// It is in the list: pick it.
    Open,
    /// It is not in this tab's list: look in the other tab.
    Flip,
    /// It is in neither list.
    Missing,
    /// The list has not come.
    Wait,
    /// The list could not be read, which the page already says.
    Drop,
}

/// `flipped` is whether the other tab has been looked in already.
fn next(list: &Load<Vec<Value>>, number: i64, flipped: bool) -> Next {
    match list {
        Load::Loading => Next::Wait,
        Load::Failed(_) => Next::Drop,
        Load::Done(prs) if prs.iter().any(|p| n(p, "number") == number) => Next::Open,
        Load::Done(_) if flipped => Next::Missing,
        Load::Done(_) => Next::Flip,
    }
}

pub struct Prs {
    root: String,
    /// `owner/name`, once git has said.
    repository: Option<String>,
    /// Why git could not say, shown by the header.
    repository_error: Option<String>,
    closed: bool,
    list: Load<Vec<Value>>,
    picked: Option<PrDetail>,
    /// A pull request asked for before the list had it: its number, and whether the other tab was looked in.
    wish: Option<(i64, bool)>,
    /// A pull request that was asked for and is in neither tab, said in words.
    missing: Option<i64>,
    pub(super) act: Act,
    /// The Review tab of the pull request shown.
    pub(super) review: super::review::Pane,
    /// A merge being looked at, and what the last one said (with its pull request).
    pub(super) merging: Option<super::merge::Panel>,
    pub(super) merged_said: Option<(i64, String)>,
    pub(super) comment: Entity<TextareaState>,
    /// The files opened, by name, each with its diff when it has one.
    pub(super) diffs: HashMap<String, Option<Entity<DiffState>>>,
}

impl EventEmitter<HubEvent> for Prs {}

impl Prs {
    pub fn new(root: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let comment = textarea(2, "Leave a comment", window, cx);
        let mut this = Self {
            root,
            repository: None,
            repository_error: None,
            closed: false,
            list: Load::Loading,
            picked: None,
            wish: None,
            missing: None,
            act: Act::default(),
            review: super::review::Pane::default(),
            merging: None,
            merged_said: None,
            comment,
            diffs: HashMap::new(),
        };
        this.reload(cx);
        let dir = this.root.clone();
        let view = cx.entity().downgrade();
        crate::backend::run(
            cx,
            async move { vivianne_tools::git::github::repo(&dir).await },
            move |found, cx| {
                view.update(cx, |this, cx| {
                    (this.repository, this.repository_error) = match found {
                        Ok(name) => (Some(name), None),
                        Err(why) => (None, Some(why)),
                    };
                    cx.notify();
                })
                .ok();
            },
        );
        this
    }

    /// Shows this pull request: at once when the list has it, in the other tab when that has it, and when the list
    /// has not come yet, as soon as it does. When neither tab has it, the list says so.
    pub fn select(&mut self, number: u64, cx: &mut Context<Self>) {
        self.wish = i64::try_from(number).ok().map(|n| (n, false));
        self.missing = None;
        self.settle(cx);
    }

    /// Acts on a wish as far as the list allows.
    fn settle(&mut self, cx: &mut Context<Self>) {
        let Some((number, flipped)) = self.wish else {
            return;
        };
        match next(&self.list, number, flipped) {
            Next::Wait => {}
            Next::Drop => self.wish = None,
            Next::Open => {
                self.wish = None;
                self.open(number, cx);
            }
            Next::Flip => {
                self.wish = Some((number, true));
                self.show_state(!self.closed, cx);
            }
            Next::Missing => {
                self.wish = None;
                self.missing = Some(number);
                cx.notify();
            }
        }
    }

    fn show_state(&mut self, closed: bool, cx: &mut Context<Self>) {
        self.closed = closed;
        self.picked = None;
        self.list = Load::Loading;
        self.reload(cx);
        cx.notify();
    }

    pub(super) fn show_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        if let Some(picked) = self.picked.as_mut() {
            picked.tab = tab;
            if tab == Tab::Review {
                self.load_review(cx);
            }
            cx.notify();
        }
    }

    /// Reads pull request `number` and the list again, after something changed it.
    pub(super) fn refresh_picked(&mut self, number: i64, cx: &mut Context<Self>) {
        self.open(number, cx);
        self.reload(cx);
    }

    pub(super) fn picked_number(&self) -> Option<i64> {
        self.picked.as_ref().map(|d| d.number)
    }

    pub(super) fn repository_name(&self) -> Option<&str> {
        self.repository.as_deref()
    }

    pub(super) fn root_folder(&self) -> &str {
        &self.root
    }

    /// Opens a file's diff, or closes it.
    pub(super) fn toggle_diff(&mut self, name: &str, patch: Option<&str>, cx: &mut Context<Self>) {
        if self.diffs.remove(name).is_none() {
            let diff = patch.and_then(|patch| diff_view(&whole_patch(name, patch), cx));
            self.diffs.insert(name.to_owned(), diff);
        }
        cx.notify();
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let state = if self.closed { "closed" } else { "open" };
        let want = self.closed;
        ui::call(
            cx,
            &self.root.clone(),
            format!("/repos/{{repo}}/pulls?state={state}&per_page={PER_PAGE}&sort=updated&direction=desc"),
            "GET",
            None,
            move |this, answer, cx| {
                if this.closed == want {
                    this.list = Load::from(answer.map(|v| list(&v).to_vec()));
                    this.settle(cx);
                    cx.notify();
                }
            },
        );
    }

    fn open(&mut self, number: i64, cx: &mut Context<Self>) {
        // Reading it again after a change keeps the part being looked at.
        let tab = self
            .picked
            .as_ref()
            .filter(|d| d.number == number)
            .map_or(Tab::Conversation, |d| d.tab);
        self.picked = Some(PrDetail {
            number,
            tab,
            pr: Load::Loading,
            files: Load::Loading,
            checks: Load::Loading,
            reviews: Load::Loading,
        });
        self.diffs.clear();
        self.act = Act::default();
        if tab == Tab::Review {
            self.load_review(cx);
        }
        let root = self.root.clone();
        ui::call(
            cx,
            &root,
            format!("/repos/{{repo}}/pulls/{number}"),
            "GET",
            None,
            move |this, answer, cx| {
                let Some(d) = this.picked.as_mut().filter(|d| d.number == number) else {
                    return;
                };
                let sha = answer
                    .as_ref()
                    .ok()
                    .map(|p| at(p, &["head", "sha"]).to_owned());
                d.pr = Load::from(answer);
                cx.notify();
                if let Some(sha) = sha {
                    let root = this.root.clone();
                    ui::call(
                        cx,
                        &root,
                        format!("/repos/{{repo}}/commits/{sha}/check-runs?per_page=100"),
                        "GET",
                        None,
                        move |this, answer, cx| {
                            if let Some(d) = this.picked.as_mut().filter(|d| d.number == number) {
                                d.checks = Load::from(answer.map(|v| {
                                    list(v.get("check_runs").unwrap_or(&Value::Null)).to_vec()
                                }));
                                cx.notify();
                            }
                        },
                    );
                }
            },
        );
        ui::call(
            cx,
            &root,
            format!("/repos/{{repo}}/pulls/{number}/files?per_page=100"),
            "GET",
            None,
            move |this, answer, cx| {
                if let Some(d) = this.picked.as_mut().filter(|d| d.number == number) {
                    d.files = Load::from(answer.map(|v| list(&v).to_vec()));
                    cx.notify();
                }
            },
        );
        ui::call(
            cx,
            &root,
            format!("/repos/{{repo}}/pulls/{number}/reviews?per_page=50"),
            "GET",
            None,
            move |this, answer, cx| {
                if let Some(d) = this.picked.as_mut().filter(|d| d.number == number) {
                    d.reviews = Load::from(answer.map(|v| list(&v).to_vec()));
                    cx.notify();
                }
            },
        );
        cx.notify();
    }

    /// A change to the picked pull request: sent to GitHub, then everything read again.
    pub(super) fn change(
        &mut self,
        label: &'static str,
        confirm: bool,
        path: String,
        method: &'static str,
        body: Value,
        cx: &mut Context<Self>,
    ) {
        let Some(number) = self.picked.as_ref().map(|d| d.number) else {
            return;
        };
        if !self.act.click(label, confirm) {
            cx.notify();
            return;
        }
        let root = self.root.clone();
        ui::call(
            cx,
            &root,
            path,
            method,
            Some(body),
            move |this, answer, cx| {
                this.act.done(&answer);
                if answer.is_ok() {
                    this.open(number, cx);
                    this.reload(cx);
                    cx.emit(HubEvent::Changed);
                }
                cx.notify();
            },
        );
        cx.notify();
    }
}

impl Render for Prs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.fill_merge(window, cx);
        let now = time::now();
        let view = cx.entity();
        let head = page::list_head(
            "Reviews",
            self.repository.as_deref(),
            self.repository_error.as_deref(),
            self.closed,
            move |closed, _, cx| view.update(cx, |this, cx| this.show_state(closed, cx)),
            cx.listener(|this, _, _, cx| this.show_state(this.closed, cx)),
        );
        let active = self.picked.as_ref().map(|d| d.number);
        let rows: Vec<AnyElement> = self.list.data().map_or_else(Vec::new, |prs| {
            prs.iter()
                .map(|p| {
                    let number = n(p, "number");
                    let (_, icon, hue) = state_of(p);
                    list_row(
                        ("pr-row", usize::try_from(number).unwrap_or(0)),
                        active == Some(number),
                        Icon::empty()
                            .path(icon)
                            .size(px(15.0))
                            .text_color(color(hue))
                            .into_any_element(),
                        s(p, "title").to_owned(),
                        format!(
                            "#{number} · {} · {}",
                            at(p, &["user", "login"]),
                            time::ago(s(p, "updated_at"), now)
                        ),
                        Some(
                            ui::mono(at(p, &["head", "ref"]).to_owned())
                                .text_size(px(11.0))
                                .text_color(color(theme::palette().ink_subtle))
                                .truncate()
                                .into_any_element(),
                        ),
                        cx.listener(move |this, _e, _w, cx| this.open(number, cx)),
                    )
                    .into_any_element()
                })
                .collect()
        });
        let empty = if self.list.data().is_some_and(Vec::is_empty) {
            format!(
                "No {} pull requests.",
                if self.closed { "closed" } else { "open" }
            )
        } else {
            "Pick a pull request.".to_owned()
        };
        let listing = div()
            .flex()
            .flex_col()
            .child(head)
            .children(self.list.error().map(problem))
            .children(matches!(self.list, Load::Loading).then(loading))
            .children(self.missing.map(|number| {
                muted(format!("Pull request #{number} is not in this list."))
                    .px(px(12.0))
                    .py(px(6.0))
            }))
            .children(rows)
            .children(
                self.list
                    .data()
                    .and_then(|list| ui::cap_note(list.len(), PER_PAGE)),
            );
        let detail = self.picked.as_ref().map(|d| self.detail(d, cx));
        split(listing, detail, empty, "prs")
    }
}

#[cfg(test)]
mod tests {
    use super::{Load, Next, next};
    use serde_json::json;

    #[test]
    fn a_wanted_pull_request_is_picked_looked_for_in_the_other_tab_or_said_missing() {
        let list = Load::Done(vec![json!({ "number": 7 }), json!({ "number": 9 })]);
        assert_eq!(next(&list, 9, false), Next::Open);
        assert_eq!(next(&list, 9, true), Next::Open);
        assert_eq!(next(&list, 3, false), Next::Flip);
        assert_eq!(next(&list, 3, true), Next::Missing);
        assert_eq!(next(&Load::Done(Vec::new()), 3, false), Next::Flip);
        assert_eq!(next(&Load::Loading, 3, false), Next::Wait);
        assert_eq!(next(&Load::Failed("no".to_owned()), 3, true), Next::Drop);
    }
}
