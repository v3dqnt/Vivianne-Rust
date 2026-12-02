//! The issues tab: the list, a new one, and the picked one with its comments.

use gpui_kit::component::Icon;

use super::*;
use crate::page;

/// Issues asked for in one page (pull requests among them, which are then left out).
const PER_PAGE: usize = 50;

struct IssueDetail {
    number: i64,
    issue: Load<Value>,
    comments: Load<Vec<Value>>,
}

pub struct Issues {
    root: String,
    /// `owner/name`, once git has said.
    repository: Option<String>,
    /// Why git could not say, shown by the header.
    repository_error: Option<String>,
    closed: bool,
    list: Load<Vec<Value>>,
    /// The page came back full, so GitHub has more than is listed.
    capped: bool,
    picked: Option<IssueDetail>,
    act: Act,
    pub(super) linear: super::linear::Pane,
    title: Entity<InputState>,
    comment: Entity<TextareaState>,
}

impl EventEmitter<HubEvent> for Issues {}

impl Issues {
    pub fn new(root: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("New issue title"));
        let comment = textarea(2, "Leave a comment", window, cx);
        let mut this = Self {
            root,
            repository: None,
            repository_error: None,
            closed: false,
            list: Load::Loading,
            capped: false,
            picked: None,
            act: Act::default(),
            linear: super::linear::Pane::default(),
            title,
            comment,
        };
        this.reload(cx);
        this.find_linear(cx);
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

    fn show_state(&mut self, closed: bool, cx: &mut Context<Self>) {
        self.closed = closed;
        self.picked = None;
        self.list = Load::Loading;
        self.reload(cx);
        cx.notify();
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let (state, want) = (if self.closed { "closed" } else { "open" }, self.closed);
        let root = self.root.clone();
        ui::call(
            cx,
            &root,
            format!("/repos/{{repo}}/issues?state={state}&per_page={PER_PAGE}&sort=updated"),
            "GET",
            None,
            move |this, answer, cx| {
                if this.closed == want {
                    this.capped = answer
                        .as_ref()
                        .is_ok_and(|v| ui::hit_cap(list(v).len(), PER_PAGE));
                    // GitHub lists pull requests among the issues.
                    this.list = Load::from(answer.map(|v| {
                        list(&v)
                            .iter()
                            .filter(|i| i.get("pull_request").is_none())
                            .cloned()
                            .collect()
                    }));
                    cx.notify();
                }
            },
        );
    }

    fn open(&mut self, number: i64, cx: &mut Context<Self>) {
        self.picked = Some(IssueDetail {
            number,
            issue: Load::Loading,
            comments: Load::Loading,
        });
        self.act = Act::default();
        let root = self.root.clone();
        ui::call(
            cx,
            &root,
            format!("/repos/{{repo}}/issues/{number}"),
            "GET",
            None,
            move |this, answer, cx| {
                if let Some(d) = this.picked.as_mut().filter(|d| d.number == number) {
                    d.issue = Load::from(answer);
                    cx.notify();
                }
            },
        );
        ui::call(
            cx,
            &root,
            format!("/repos/{{repo}}/issues/{number}/comments?per_page=100"),
            "GET",
            None,
            move |this, answer, cx| {
                if let Some(d) = this.picked.as_mut().filter(|d| d.number == number) {
                    d.comments = Load::from(answer.map(|v| list(&v).to_vec()));
                    cx.notify();
                }
            },
        );
        cx.notify();
    }

    fn change(
        &mut self,
        label: &'static str,
        path: String,
        method: &'static str,
        body: Value,
        open_new: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.act.click(label, false) {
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
                // A new issue is opened; otherwise the one already open is read again.
                let made = answer
                    .as_ref()
                    .ok()
                    .map(|v| n(v, "number"))
                    .filter(|_| open_new);
                if answer.is_ok() {
                    this.reload(cx);
                    if let Some(number) = made.or_else(|| this.picked.as_ref().map(|d| d.number)) {
                        this.open(number, cx);
                    }
                    cx.emit(HubEvent::Changed);
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    fn detail(&self, d: &IssueDetail, cx: &mut Context<Self>) -> AnyElement {
        if let Some(e) = d.issue.error() {
            return problem(e).into_any_element();
        }
        let Some(i) = d.issue.data() else {
            return loading();
        };
        let number = d.number;
        let now = time::now();
        let open = s(i, "state") == "open";
        let path = format!("/repos/{{repo}}/issues/{number}");
        let action = if open {
            self.act.button(
                "issue-close",
                "Close",
                true,
                cx.listener(move |this, _e, _w, cx| {
                    this.change(
                        "Close",
                        path.clone(),
                        "PATCH",
                        json!({ "state": "closed" }),
                        false,
                        cx,
                    )
                }),
            )
        } else {
            self.act.button(
                "issue-reopen",
                "Reopen",
                false,
                cx.listener(move |this, _e, _w, cx| {
                    this.change(
                        "Reopen",
                        path.clone(),
                        "PATCH",
                        json!({ "state": "open" }),
                        false,
                        cx,
                    )
                }),
            )
        };
        let comments: Vec<AnyElement> = d.comments.data().map_or_else(Vec::new, |c| {
            c.iter()
                .map(|c| {
                    page::comment(
                        format!("issue-comment-{}", n(c, "id")),
                        at(c, &["user", "login"]),
                        &time::ago(s(c, "created_at"), now),
                        s(c, "body"),
                    )
                    .into_any_element()
                })
                .collect()
        });
        let (said, icon, hue) = if open {
            ("Open", "icons/circle-dot.svg", theme::palette().success)
        } else {
            ("Closed", "icons/circle-check.svg", ui::MERGED)
        };
        let mut facts = vec![
            page::state(said, icon, hue).into_any_element(),
            div()
                .child(format!(
                    "{} opened this {}",
                    at(i, &["user", "login"]),
                    time::ago(s(i, "created_at"), now)
                ))
                .into_any_element(),
        ];
        facts.extend(
            list(i.get("labels").unwrap_or(&Value::Null))
                .iter()
                .map(|l| page::label(s(l, "name"), s(l, "color")).into_any_element()),
        );
        let reply = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(bordered(Textarea::new(&self.comment).appearance(false)))
            .child(div().flex().justify_end().child(self.act.button(
                "issue-comment",
                "Comment",
                false,
                cx.listener(move |this, _e, window, cx| {
                    let text = this.comment.read(cx).value().trim().to_owned();
                    if text.is_empty() {
                        return;
                    }
                    this.comment.update(cx, |c, cx| c.set_value("", window, cx));
                    this.change(
                        "Comment",
                        format!("/repos/{{repo}}/issues/{number}/comments"),
                        "POST",
                        json!({ "body": text }),
                        false,
                        cx,
                    );
                }),
            )));
        page::column()
            .child(page::title(
                s(i, "title"),
                number,
                facts,
                vec![action],
                s(i, "html_url"),
            ))
            .child(page::comment(
                format!("issue-{number}-body"),
                at(i, &["user", "login"]),
                &time::ago(s(i, "created_at"), now),
                s(i, "body"),
            ))
            .children(comments)
            .child(reply)
            .into_any_element()
    }
}

impl Render for Issues {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.linear.connected {
            return self.github_view(cx);
        }
        let choice = self.source_choice(cx);
        let view = if self.linear.shown { self.linear_view(cx) } else { self.github_view(cx) };
        div().flex_1().size_full().min_h_0().flex().flex_col().child(choice).child(view)
    }
}

impl Issues {
    fn github_view(&mut self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let now = time::now();
        let view = cx.entity();
        let head = page::list_head(
            "Issues",
            self.repository.as_deref(),
            self.repository_error.as_deref(),
            self.closed,
            move |closed, _, cx| view.update(cx, |this, cx| this.show_state(closed, cx)),
            cx.listener(|this, _, _, cx| this.show_state(this.closed, cx)),
        );
        let create = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(14.0))
            .py(px(8.0))
            .child(div().flex_1().child(Input::new(&self.title).small()))
            .child(self.act.button(
                "issue-create",
                "Create",
                false,
                cx.listener(|this, _e, window, cx| {
                    let title = this.title.read(cx).value().trim().to_owned();
                    if title.is_empty() {
                        return;
                    }
                    this.title.update(cx, |t, cx| t.set_value("", window, cx));
                    this.change(
                        "Create",
                        "/repos/{repo}/issues".to_owned(),
                        "POST",
                        json!({ "title": title }),
                        true,
                        cx,
                    );
                }),
            ));
        let active = self.picked.as_ref().map(|d| d.number);
        let rows: Vec<AnyElement> = self.list.data().map_or_else(Vec::new, |issues| {
            issues
                .iter()
                .map(|i| {
                    let number = n(i, "number");
                    let comments = n(i, "comments");
                    let labels = list(i.get("labels").unwrap_or(&Value::Null));
                    let (icon, hue) = if s(i, "state") == "open" {
                        ("icons/circle-dot.svg", theme::palette().success)
                    } else {
                        ("icons/circle-check.svg", ui::MERGED)
                    };
                    list_row(
                        ("issue-row", usize::try_from(number).unwrap_or(0)),
                        active == Some(number),
                        Icon::empty()
                            .path(icon)
                            .size(px(15.0))
                            .text_color(color(hue))
                            .into_any_element(),
                        s(i, "title").to_owned(),
                        format!(
                            "#{number} · {} · {comments} comment{} · {}",
                            at(i, &["user", "login"]),
                            if comments == 1 { "" } else { "s" },
                            time::ago(s(i, "updated_at"), now)
                        ),
                        (!labels.is_empty()).then(|| {
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(4.0))
                                .children(
                                    labels
                                        .iter()
                                        .take(3)
                                        .map(|l| page::label(s(l, "name"), s(l, "color"))),
                                )
                                .into_any_element()
                        }),
                        cx.listener(move |this, _e, _w, cx| this.open(number, cx)),
                    )
                    .into_any_element()
                })
                .collect()
        });
        let empty = if self.list.data().is_some_and(Vec::is_empty) {
            format!("No {} issues.", if self.closed { "closed" } else { "open" })
        } else {
            "Pick an issue.".to_owned()
        };
        let listing = div()
            .flex()
            .flex_col()
            .child(head)
            .child(create)
            .children(self.list.error().map(problem))
            .children(matches!(self.list, Load::Loading).then(loading))
            .children(rows)
            .children(self.capped.then(|| {
                let shown = self.list.data().map_or(0, Vec::len);
                ui::faint(format!(
                    "Showing the first {shown}; see all on GitHub"
                ))
                .px(px(12.0))
                .py(px(8.0))
            }));
        let detail = self.picked.as_ref().map(|d| self.detail(d, cx));
        split(listing, detail, empty, "issues")
    }
}
