//! One run opened: its jobs, and the open job's steps and log.

use super::*;

impl Actions {
    pub(super) fn detail(&self, d: &RunDetail, cx: &mut Context<Self>) -> AnyElement {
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
                    .text_size(vivianne_ui_base::theme::rem(theme::TEXT_SM))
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
                                    .text_size(vivianne_ui_base::theme::rem(theme::TEXT_SM))
                                    .child(s(st, "name").to_owned()),
                            )
                            .child(
                                div()
                                    .text_size(vivianne_ui_base::theme::rem(theme::TEXT_XS))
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
                        .text_size(vivianne_ui_base::theme::rem(theme::TEXT_SM))
                        .children(cut.then(|| {
                            div()
                                .id(("job-log-cut", usize::try_from(id).unwrap_or(0)))
                                .pb(px(6.0))
                                .text_size(vivianne_ui_base::theme::rem(theme::TEXT_XS))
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
                    .text_size(vivianne_ui_base::theme::rem(theme::TEXT_XS))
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
