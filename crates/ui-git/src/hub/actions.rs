//! The Actions tab: runs, their jobs and logs.

use super::logs::{LOG_LINES, load_repos, log_tail, parse_repo, save_repos};
use super::*;

/// Runs asked for in one page.
const RUNS_PER_PAGE: usize = 60;

struct RunDetail {
    id: i64,
    run: Load<Value>,
    jobs: Load<Vec<Value>>,
    /// The job whose steps and log are open.
    open_job: Option<i64>,
    logs: HashMap<i64, Load<String>>,
}

pub struct Actions {
    root: String,
    own: Option<String>,
    extra: Vec<String>,
    /// The repository shown; `None` is the project's own.
    target: Option<String>,
    workflow: Option<String>,
    runs: Load<Vec<Value>>,
    picked: Option<RunDetail>,
    act: Act,
    adding: Entity<InputState>,
    _adding: Subscription,
}

impl EventEmitter<HubEvent> for Actions {}

impl Actions {
    pub fn new(root: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let adding = cx.new(|cx| InputState::new(window, cx).placeholder("+ owner/repo"));
        let sub = cx.subscribe_in(
            &adding,
            window,
            |this, input, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. })
                    && let Some(repo) = parse_repo(&input.read(cx).value())
                {
                    if !this.extra.contains(&repo) {
                        this.extra.push(repo.clone());
                        save_repos(&this.root, &this.extra);
                    }
                    input.update(cx, |i, cx| i.set_value("", window, cx));
                    this.pick_repo(Some(repo), cx);
                }
            },
        );
        let mut this = Self {
            extra: load_repos(&root),
            root,
            own: None,
            target: None,
            workflow: None,
            runs: Load::Loading,
            picked: None,
            act: Act::default(),
            adding,
            _adding: sub,
        };
        this.reload(cx);
        let dir = this.root.clone();
        let view = cx.entity().downgrade();
        crate::backend::run(
            cx,
            async move { vivianne_tools::git::github::repo(&dir).await },
            move |repo, cx| {
                view.update(cx, |this, cx| {
                    this.own = repo.ok();
                    cx.notify();
                })
                .ok();
            },
        );
        // Runs that are still going are read again while the tab is open; the loop ends with the tab.
        cx.spawn(async move |this, cx| {
            let mut tick = 0_u32;
            loop {
                cx.background_executor().timer(Duration::from_secs(5)).await;
                if !vivianne_ui_base::perf::window_active() {
                    continue;
                }
                tick += 1;
                let gone = this
                    .update(cx, |this, cx| {
                        if let Some(d) = this
                            .picked
                            .as_ref()
                            .filter(|d| d.run.data().is_some_and(|r| s(r, "status") != "completed"))
                        {
                            let id = d.id;
                            this.open(id, false, cx);
                        }
                        if tick.is_multiple_of(2)
                            && this.runs.data().is_some_and(|runs| {
                                runs.iter().any(|r| s(r, "status") != "completed")
                            })
                        {
                            this.reload(cx);
                        }
                    })
                    .is_err();
                if gone {
                    return;
                }
            }
        })
        .detach();
        this
    }

    /// `{repo}` becomes the chosen repository when it is not the project's own.
    fn path(&self, path: &str) -> String {
        self.target
            .as_ref()
            .map_or_else(|| path.to_owned(), |t| path.replace("{repo}", t))
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let (root, path, target) = (
            self.root.clone(),
            self.path("/repos/{repo}/actions/runs?per_page={RUNS_PER_PAGE}"),
            self.target.clone(),
        );
        ui::call(cx, &root, path, "GET", None, move |this, answer, cx| {
            if this.target == target {
                this.runs = Load::from(
                    answer.map(|v| list(v.get("workflow_runs").unwrap_or(&Value::Null)).to_vec()),
                );
                cx.notify();
            }
        });
    }

    fn pick_repo(&mut self, target: Option<String>, cx: &mut Context<Self>) {
        self.target = target;
        self.workflow = None;
        self.picked = None;
        self.runs = Load::Loading;
        self.reload(cx);
        cx.notify();
    }

    /// Reads a run and its jobs; `reset` starts the detail over (a newly picked run).
    fn open(&mut self, id: i64, reset: bool, cx: &mut Context<Self>) {
        if reset || self.picked.as_ref().is_none_or(|d| d.id != id) {
            self.picked = Some(RunDetail {
                id,
                run: Load::Loading,
                jobs: Load::Loading,
                open_job: None,
                logs: HashMap::new(),
            });
            self.act = Act::default();
        }
        let root = self.root.clone();
        let (run_path, jobs_path) = (
            self.path(&format!("/repos/{{repo}}/actions/runs/{id}")),
            self.path(&format!(
                "/repos/{{repo}}/actions/runs/{id}/jobs?per_page=100"
            )),
        );
        ui::call(cx, &root, run_path, "GET", None, move |this, answer, cx| {
            if let Some(d) = this.picked.as_mut().filter(|d| d.id == id) {
                d.run = Load::from(answer);
                cx.notify();
            }
        });
        ui::call(
            cx,
            &root,
            jobs_path,
            "GET",
            None,
            move |this, answer, cx| {
                let Some(d) = this.picked.as_mut().filter(|d| d.id == id) else {
                    return;
                };
                d.jobs = Load::from(
                    answer.map(|v| list(v.get("jobs").unwrap_or(&Value::Null)).to_vec()),
                );
                // A failed job is open from the start: where it failed is what is wanted.
                if d.open_job.is_none()
                    && let Some(job) = d
                        .jobs
                        .data()
                        .and_then(|jobs| jobs.iter().find(|j| s(j, "conclusion") == "failure"))
                        .map(|j| n(j, "id"))
                {
                    this.open_job(job, cx);
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    fn open_job(&mut self, job: i64, cx: &mut Context<Self>) {
        let Some(d) = self.picked.as_mut() else {
            return;
        };
        let run = d.id;
        d.open_job = if d.open_job == Some(job) {
            None
        } else {
            Some(job)
        };
        let completed = d
            .jobs
            .data()
            .and_then(|jobs| jobs.iter().find(|j| n(j, "id") == job))
            .is_some_and(|j| s(j, "status") == "completed");
        if d.open_job == Some(job) && completed && !d.logs.contains_key(&job) {
            d.logs.insert(job, Load::Loading);
            let (root, path) = (
                self.root.clone(),
                self.path(&format!("/repos/{{repo}}/actions/jobs/{job}/logs")),
            );
            let view = cx.entity().downgrade();
            crate::backend::run(
                cx,
                ui::github(root, path, "GET", None, true),
                move |answer, cx| {
                    view.update(cx, |this, cx| {
                        if let Some(d) = this.picked.as_mut().filter(|d| d.id == run) {
                            d.logs.insert(
                                job,
                                Load::from(answer.map(|v| v.as_str().unwrap_or("").to_owned())),
                            );
                            cx.notify();
                        }
                    })
                    .ok();
                },
            );
        }
        cx.notify();
    }

    fn change(&mut self, label: &'static str, path: String, cx: &mut Context<Self>) {
        let Some(id) = self.picked.as_ref().map(|d| d.id) else {
            return;
        };
        if !self.act.click(label, false) {
            return;
        }
        let (root, path) = (self.root.clone(), self.path(&path));
        ui::call(cx, &root, path, "POST", None, move |this, answer, cx| {
            this.act.done(&answer);
            if answer.is_ok() {
                this.open(id, false, cx);
                this.reload(cx);
                cx.emit(HubEvent::Changed);
            }
            cx.notify();
        });
        cx.notify();
    }

    fn detail(&self, d: &RunDetail, cx: &mut Context<Self>) -> AnyElement {
        if let Some(e) = d.run.error() {
            return problem(e).into_any_element();
        }
        let Some(r) = d.run.data() else {
            return loading();
        };
        let id = d.id;
        let now = time::now();
        let live = s(r, "status") != "completed";
        let title = if s(r, "display_title").is_empty() {
            s(r, "name")
        } else {
            s(r, "display_title")
        };
        let sub = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .flex_wrap()
            .child(status_mark(s(r, "status"), s(r, "conclusion")))
            .child(format!(
                "{} #{} · {} on",
                s(r, "name"),
                n(r, "run_number"),
                s(r, "event")
            ))
            .child(ui::mono(s(r, "head_branch").to_owned()))
            .child(format!(
                "· {} · {} · {}",
                s(r, "head_sha").chars().take(7).collect::<String>(),
                time::ago(s(r, "created_at"), now),
                time::duration(
                    r.get("run_started_at").and_then(Value::as_str),
                    if live {
                        None
                    } else {
                        r.get("updated_at").and_then(Value::as_str)
                    },
                    now
                )
            ));
        let mut actions = Vec::new();
        if live {
            let path = format!("/repos/{{repo}}/actions/runs/{id}/cancel");
            actions.push(self.act.button(
                "run-cancel",
                "Cancel",
                true,
                cx.listener(move |this, _e, _w, cx| this.change("Cancel", path.clone(), cx)),
            ));
        } else {
            if s(r, "conclusion") == "failure" {
                let path = format!("/repos/{{repo}}/actions/runs/{id}/rerun-failed-jobs");
                actions.push(self.act.button(
                    "run-rerun-failed",
                    "Re-run failed jobs",
                    false,
                    cx.listener(move |this, _e, _w, cx| {
                        this.change("Re-run failed jobs", path.clone(), cx)
                    }),
                ));
            }
            let path = format!("/repos/{{repo}}/actions/runs/{id}/rerun");
            actions.push(self.act.button(
                "run-rerun",
                "Re-run all",
                false,
                cx.listener(move |this, _e, _w, cx| this.change("Re-run all", path.clone(), cx)),
            ));
        }
        let jobs: Vec<AnyElement> = match &d.jobs {
            Load::Done(jobs) => jobs.iter().map(|j| Self::job(d, j, now, cx)).collect(),
            Load::Failed(e) => vec![problem(e).into_any_element()],
            Load::Loading => vec![loading()],
        };
        div()
            .flex()
            .flex_col()
            .child(detail_head(
                title.to_owned(),
                sub,
                actions,
                Some(s(r, "html_url").to_owned()),
            ))
            .child(
                div()
                    .px(px(16.0))
                    .py(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .children(jobs),
            )
            .into_any_element()
    }

    fn job(d: &RunDetail, job: &Value, now: i64, cx: &mut Context<Self>) -> AnyElement {
        let id = n(job, "id");
        let open = d.open_job == Some(id);
        let head = div()
            .id(("job", usize::try_from(id).unwrap_or(0)))
            .h(px(32.0))
            .px(px(12.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .cursor_pointer()
            .hover(|style| style.bg(color(theme::palette().surface_2)))
            .active(crate::theme::pressed)
            .on_click(cx.listener(move |this, _e, _w, cx| this.open_job(id, cx)))
            .child(status_mark(s(job, "status"), s(job, "conclusion")))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(s(job, "name").to_owned()),
            )
            .child(muted(time::duration(
                job.get("started_at").and_then(Value::as_str),
                job.get("completed_at").and_then(Value::as_str),
                now,
            )));
        let body = open.then(|| {
            let steps = div().px(px(12.0)).py(px(4.0)).flex().flex_col().children(
                list(job.get("steps").unwrap_or(&Value::Null))
                    .iter()
                    .map(|st| {
                        div()
                            .h(px(20.0))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(status_mark(s(st, "status"), s(st, "conclusion")))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(theme::TEXT_SM))
                                    .child(s(st, "name").to_owned()),
                            )
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(color(theme::palette().ink_subtle))
                                    .child(time::duration(
                                        st.get("started_at").and_then(Value::as_str),
                                        st.get("completed_at").and_then(Value::as_str),
                                        now,
                                    )),
                            )
                    }),
            );
            let log = (s(job, "status") == "completed").then(|| match d.logs.get(&id) {
                Some(Load::Done(text)) => {
                    // From the end: where it failed is usually the last screen.
                    let (tail, total) = log_tail(text);
                    let cut = total > LOG_LINES;
                    let page_url = s(job, "html_url").to_owned();
                    div()
                        .id(("job-log", usize::try_from(id).unwrap_or(0)))
                        .max_h(px(420.0))
                        .overflow_y_scroll()
                        .border_t_1()
                        .border_color(color(theme::palette().hairline))
                        .px(px(12.0))
                        .py(px(8.0))
                        .font_family(theme::MONO)
                        .text_size(px(theme::TEXT_SM))
                        .children(cut.then(|| {
                            div()
                                .id(("job-log-cut", usize::try_from(id).unwrap_or(0)))
                                .pb(px(6.0))
                                .text_size(px(theme::TEXT_XS))
                                .text_color(color(theme::palette().accent_text))
                                .cursor_pointer()
                                .on_click(move |_e, _w, cx| cx.open_url(&page_url))
                                .child(format!(
                                    "Last {LOG_LINES} of {total} lines. The whole log is on GitHub."
                                ))
                        }))
                        .child(if tail.is_empty() {
                            "No log.".to_owned()
                        } else {
                            tail
                        })
                        .into_any_element()
                }
                Some(Load::Failed(e)) => div()
                    .px(px(12.0))
                    .pb(px(8.0))
                    .text_size(px(theme::TEXT_XS))
                    .text_color(color(theme::palette().danger))
                    .child(e.clone())
                    .into_any_element(),
                _ => div()
                    .px(px(12.0))
                    .pb(px(8.0))
                    .child(muted("Loading the log…"))
                    .into_any_element(),
            });
            div()
                .border_t_1()
                .border_color(color(theme::palette().hairline))
                .bg(color(theme::palette().recess))
                .child(steps)
                .children(log)
        });
        div()
            .rounded(px(theme::RADIUS_SURFACE))
            .border_1()
            .border_color(color(theme::palette().hairline_strong))
            .overflow_hidden()
            .child(head)
            .children(body)
            .into_any_element()
    }
}

impl Render for Actions {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = time::now();
        let runs = self.runs.data().cloned().unwrap_or_default();
        let mut names: Vec<String> = Vec::new();
        for r in &runs {
            if !names.iter().any(|n| n == s(r, "name")) {
                names.push(s(r, "name").to_owned());
            }
        }
        let repos = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.0))
            .px(px(12.0))
            .pt(px(8.0))
            .child(pill(
                "repo-own",
                self.own
                    .clone()
                    .unwrap_or_else(|| "This repository".to_owned()),
                self.target.is_none(),
                cx.listener(|this, _e, _w, cx| this.pick_repo(None, cx)),
            ))
            .children(self.extra.iter().enumerate().map(|(i, repo)| {
                let (pick, drop) = (repo.clone(), repo.clone());
                div()
                    .flex()
                    .items_center()
                    .child(pill(
                        ("repo", i),
                        repo.clone(),
                        self.target.as_ref() == Some(repo),
                        cx.listener(move |this, _e, _w, cx| this.pick_repo(Some(pick.clone()), cx)),
                    ))
                    .child(
                        div()
                            .id(("repo-drop", i))
                            .w(px(16.0))
                            .text_size(px(theme::TEXT_SM))
                            .text_color(color(theme::palette().ink_subtle))
                            .cursor_pointer()
                            .hover(|style| style.text_color(color(theme::palette().ink)))
                            .on_click(cx.listener(move |this, _e, _w, cx| {
                                this.extra.retain(|r| *r != drop);
                                save_repos(&this.root, &this.extra);
                                if this.target.as_ref() == Some(&drop) {
                                    this.pick_repo(None, cx);
                                }
                                cx.notify();
                            }))
                            .child("×"),
                    )
            }))
            .child(div().w(px(120.0)).child(Input::new(&self.adding).small()));
        let workflows = div()
            .flex()
            .flex_wrap()
            .gap(px(4.0))
            .px(px(12.0))
            .py(px(8.0))
            .border_b_1()
            .border_color(color(theme::palette().hairline))
            .child(pill(
                "wf-all",
                "All workflows",
                self.workflow.is_none(),
                cx.listener(|this, _e, _w, cx| {
                    this.workflow = None;
                    cx.notify();
                }),
            ))
            .children(names.iter().enumerate().map(|(i, name)| {
                let pick = name.clone();
                pill(
                    ("wf", i),
                    name.clone(),
                    self.workflow.as_ref() == Some(name),
                    cx.listener(move |this, _e, _w, cx| {
                        this.workflow = Some(pick.clone());
                        cx.notify();
                    }),
                )
            }));
        let active = self.picked.as_ref().map(|d| d.id);
        let shown: Vec<AnyElement> = runs
            .iter()
            .filter(|r| self.workflow.as_deref().is_none_or(|w| s(r, "name") == w))
            .map(|r| {
                let id = n(r, "id");
                let title = if s(r, "display_title").is_empty() {
                    s(r, "name")
                } else {
                    s(r, "display_title")
                };
                list_row(
                    ("run", usize::try_from(id).unwrap_or(0)),
                    active == Some(id),
                    status_mark(s(r, "status"), s(r, "conclusion")),
                    title.to_owned(),
                    format!(
                        "{} #{} · {} · {} · {}",
                        s(r, "name"),
                        n(r, "run_number"),
                        s(r, "head_branch"),
                        s(r, "event"),
                        time::ago(s(r, "created_at"), now)
                    ),
                    None,
                    cx.listener(move |this, _e, _w, cx| this.open(id, true, cx)),
                )
                .into_any_element()
            })
            .collect();
        let empty = if shown.is_empty() && self.runs.data().is_some() {
            "No workflow runs here yet."
        } else {
            "Pick a run to see its jobs and logs."
        };
        let listing = div()
            .flex()
            .flex_col()
            .child(repos)
            .child(workflows)
            .children(self.runs.error().map(problem))
            .children(matches!(self.runs, Load::Loading).then(loading))
            .children(shown)
            .children(
                self.runs
                    .data()
                    .and_then(|runs| ui::cap_note(runs.len(), RUNS_PER_PAGE)),
            );
        let detail = self.picked.as_ref().map(|d| self.detail(d, cx));
        split(listing, detail, empty, "actions")
    }
}
