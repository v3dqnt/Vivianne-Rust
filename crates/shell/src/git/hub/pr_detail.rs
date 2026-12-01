//! The picked pull request: its title and actions, then the conversation, the changed files with their diffs, or
//! the checks.

use gpui_kit::component::diff::{Diff, DiffFile, DiffState};
use gpui_kit::component::{Icon, IconName, Selectable as _};

use super::prs::{PrDetail, Prs, Tab};
use super::*;
use crate::git::page;

/// A diff taller than this scrolls inside its own card.
const DIFF_MAX: f32 = 440.0;
const DIFF_LINE: f32 = 20.0;

/// GitHub's patch for one file, with the headers a diff reader expects.
pub(super) fn whole_patch(name: &str, patch: &str) -> String {
    format!("diff --git a/{name} b/{name}\n--- a/{name}\n+++ b/{name}\n{patch}\n")
}

/// The diff of a file as GitHub gave it, or nothing when it cannot be read.
pub(super) fn diff_of(name: &str, patch: &str, cx: &mut Context<Prs>) -> Option<Entity<DiffState>> {
    let files = DiffFile::parse(&whole_patch(name, patch))
        .ok()
        .filter(|files| !files.is_empty())?;
    Some(cx.new(|cx| DiffState::new(files, cx)))
}

/// A pull request's state, as a word, a picture and a colour.
pub(super) fn state_of(pr: &Value) -> (&'static str, &'static str, u32) {
    let p = theme::palette();
    if !s(pr, "merged_at").is_empty() {
        ("Merged", "icons/git-merge.svg", ui::MERGED)
    } else if s(pr, "state") == "closed" {
        ("Closed", "icons/git-pull-request-closed.svg", p.danger)
    } else if pr.get("draft").and_then(Value::as_bool).unwrap_or(false) {
        ("Draft", "icons/git-pull-request-draft.svg", p.ink_subtle)
    } else {
        ("Open", "icons/git-pull-request.svg", p.success)
    }
}

fn counts(added: i64, removed: i64) -> Div {
    div()
        .flex()
        .flex_none()
        .gap(px(6.0))
        .font_family(theme::MONO)
        .text_size(px(theme::TEXT_XS))
        .child(
            div()
                .text_color(color(theme::palette().success))
                .child(format!("+{added}")),
        )
        .child(
            div()
                .text_color(color(theme::palette().danger))
                .child(format!("\u{2212}{removed}")),
        )
}

fn branch(name: &str) -> Div {
    ui::mono(name.to_owned())
        .px(px(6.0))
        .rounded(px(theme::RADIUS_TAB))
        .bg(color(theme::palette().surface_2))
        .text_color(color(theme::palette().ink))
}

impl Prs {
    pub(super) fn detail(&self, d: &PrDetail, cx: &mut Context<Self>) -> AnyElement {
        if let Some(e) = d.pr.error() {
            return problem(e).into_any_element();
        }
        let Some(p) = d.pr.data() else {
            return loading();
        };
        let number = d.number;
        let (said, icon, hue) = state_of(p);
        let commits = n(p, "commits");
        let facts = vec![
            page::state(said, icon, hue).into_any_element(),
            div()
                .child(format!(
                    "{} wants to merge {commits} commit{}",
                    at(p, &["user", "login"]),
                    if commits == 1 { "" } else { "s" }
                ))
                .into_any_element(),
            branch(at(p, &["head", "ref"])).into_any_element(),
            div().child("into").into_any_element(),
            branch(at(p, &["base", "ref"])).into_any_element(),
            counts(n(p, "additions"), n(p, "deletions")).into_any_element(),
        ];
        let body = match d.tab {
            Tab::Conversation => self.conversation(d, p, cx),
            Tab::Files => self.files(d, cx),
            Tab::Checks => Self::checks(d),
        };
        page::column()
            .child(page::title(
                s(p, "title"),
                number,
                facts,
                self.actions(d, p, cx),
                s(p, "html_url"),
            ))
            .child(Self::tabs(d, cx))
            .children(body)
            .into_any_element()
    }

    fn actions(&self, d: &PrDetail, p: &Value, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let number = d.number;
        let merged = !s(p, "merged_at").is_empty();
        let open = s(p, "state") == "open" && !merged;
        let head = at(p, &["head", "ref"]).to_owned();
        let pr = u64::try_from(number).unwrap_or(0);
        let mut actions = vec![
            Button::new("pr-checkout")
                .outline()
                .xsmall()
                .label("Check out")
                .on_click(cx.listener(move |_this, _e, _w, cx| {
                    cx.emit(HubEvent::Checkout {
                        branch: head.clone(),
                        pr,
                    });
                }))
                .into_any_element(),
        ];
        let put = format!("/repos/{{repo}}/pulls/{number}");
        if open {
            let path = format!("{put}/merge");
            actions.push(self.act.button(
                "pr-merge",
                "Squash and merge",
                false,
                cx.listener(move |this, _e, _w, cx| {
                    this.change(
                        "Squash and merge",
                        true,
                        path.clone(),
                        "PUT",
                        json!({ "merge_method": "squash" }),
                        cx,
                    );
                }),
            ));
            let path = put;
            actions.push(self.act.button(
                "pr-close",
                "Close",
                true,
                cx.listener(move |this, _e, _w, cx| {
                    this.change(
                        "Close",
                        false,
                        path.clone(),
                        "PATCH",
                        json!({ "state": "closed" }),
                        cx,
                    );
                }),
            ));
        } else if !merged {
            actions.push(self.act.button(
                "pr-reopen",
                "Reopen",
                false,
                cx.listener(move |this, _e, _w, cx| {
                    this.change(
                        "Reopen",
                        false,
                        put.clone(),
                        "PATCH",
                        json!({ "state": "open" }),
                        cx,
                    );
                }),
            ));
        }
        actions
    }

    fn tabs(d: &PrDetail, cx: &mut Context<Self>) -> Div {
        let counted = |said: &str, found: Option<usize>| match found {
            Some(count) => format!("{said}  {count}"),
            None => said.to_owned(),
        };
        let tabs = [
            ("pr-tab-talk", "Conversation".to_owned(), Tab::Conversation),
            (
                "pr-tab-files",
                counted("Files changed", d.files.data().map(Vec::len)),
                Tab::Files,
            ),
            (
                "pr-tab-checks",
                counted("Checks", d.checks.data().map(Vec::len)),
                Tab::Checks,
            ),
        ];
        div()
            .flex()
            .gap(px(2.0))
            .pb(px(8.0))
            .border_b_1()
            .border_color(color(theme::palette().hairline))
            .children(tabs.into_iter().map(|(id, said, tab)| {
                Button::new(id)
                    .ghost()
                    .small()
                    .label(said)
                    .selected(d.tab == tab)
                    .on_click(cx.listener(move |this, _, _, cx| this.show_tab(tab, cx)))
            }))
    }

    fn conversation(&self, d: &PrDetail, p: &Value, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let now = time::now();
        let number = d.number;
        let mut shown = vec![
            page::comment(
                format!("pr-{number}-body"),
                at(p, &["user", "login"]),
                &time::ago(s(p, "created_at"), now),
                s(p, "body"),
            )
            .into_any_element(),
        ];
        shown.extend(d.reviews.data().into_iter().flatten().map(|r| {
            let verb = match s(r, "state") {
                "APPROVED" => "approved",
                "CHANGES_REQUESTED" => "requested changes",
                _ => "reviewed",
            };
            let who = at(r, &["user", "login"]);
            let when = format!("{verb} {}", time::ago(s(r, "submitted_at"), now));
            if s(r, "body").trim().is_empty() {
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(12.0))
                    .text_size(px(theme::TEXT_SM))
                    .child(page::avatar(who))
                    .child(who.to_owned())
                    .child(muted(when))
                    .into_any_element()
            } else {
                page::comment(
                    format!("pr-review-{}", n(r, "id")),
                    who,
                    &when,
                    s(r, "body"),
                )
                .into_any_element()
            }
        }));
        shown.push(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(bordered(Textarea::new(&self.comment).appearance(false)))
                .child(div().flex().justify_end().child(self.act.button(
                    "pr-comment",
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
                            false,
                            format!("/repos/{{repo}}/issues/{number}/comments"),
                            "POST",
                            json!({ "body": text }),
                            cx,
                        );
                    }),
                )))
                .into_any_element(),
        );
        shown
    }

    fn files(&self, d: &PrDetail, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(files) = d.files.data() else {
            return vec![
                d.files
                    .error()
                    .map_or_else(loading, |e| problem(e).into_any_element()),
            ];
        };
        files
            .iter()
            .enumerate()
            .map(|(index, file)| self.file(index, file, cx))
            .collect()
    }

    /// A changed file: its name and counts, and its diff once clicked.
    fn file(&self, index: usize, file: &Value, cx: &mut Context<Self>) -> AnyElement {
        let name = s(file, "filename").to_owned();
        let open = self.diffs.get(&name);
        let key = name.clone();
        let patch = file.get("patch").and_then(Value::as_str).map(str::to_owned);
        let lines = patch.as_ref().map_or(0, |p| p.lines().count());
        let head = div()
            .id(("pr-file", index))
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(12.0))
            .py(px(7.0))
            .bg(color(theme::palette().surface_1))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _e, _w, cx| {
                this.toggle_diff(&key, patch.as_deref(), cx);
            }))
            .child(
                Icon::new(if open.is_some() {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .size(px(13.0))
                .text_color(color(theme::palette().ink_subtle)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(theme::MONO)
                    .text_size(px(theme::TEXT_SM))
                    .child(name),
            )
            .children(
                (s(file, "status") != "modified").then(|| muted(s(file, "status").to_owned())),
            )
            .child(counts(n(file, "additions"), n(file, "deletions")));
        let body = open.map(|diff| match diff {
            Some(diff) => {
                #[allow(clippy::cast_precision_loss)]
                let height = (lines as f32 * DIFF_LINE + 12.0).min(DIFF_MAX);
                div()
                    .h(px(height))
                    .border_t_1()
                    .border_color(color(theme::palette().hairline))
                    .child(Diff::new(diff).header_visible(false).size_full())
                    .into_any_element()
            }
            None => div()
                .p(px(12.0))
                .child(muted(
                    "No text diff (binary, or too large for GitHub to show).",
                ))
                .into_any_element(),
        });
        div()
            .rounded(px(theme::RADIUS_SURFACE))
            .border_1()
            .border_color(color(theme::palette().hairline))
            .overflow_hidden()
            .child(head)
            .children(body)
            .into_any_element()
    }

    fn checks(d: &PrDetail) -> Vec<AnyElement> {
        let now = time::now();
        let Some(checks) = d.checks.data() else {
            return vec![
                d.checks
                    .error()
                    .map_or_else(loading, |e| problem(e).into_any_element()),
            ];
        };
        if checks.is_empty() {
            return vec![page::empty(
                "icons/circle-check.svg",
                "No checks on this commit.",
            )];
        }
        checks
            .iter()
            .map(|c| {
                let url = s(c, "html_url").to_owned();
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(theme::RADIUS_SURFACE))
                    .border_1()
                    .border_color(color(theme::palette().hairline))
                    .child(status_mark(s(c, "status"), s(c, "conclusion")))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(theme::TEXT_SM))
                            .child(s(c, "name").to_owned()),
                    )
                    .child(muted(time::duration(
                        c.get("started_at").and_then(Value::as_str),
                        c.get("completed_at").and_then(Value::as_str),
                        now,
                    )))
                    .children((!url.is_empty()).then(|| {
                        Button::new(SharedString::from(format!("check-{}", n(c, "id"))))
                            .ghost()
                            .xsmall()
                            .label("Details")
                            .on_click(move |_e, _w, cx| cx.open_url(&url))
                    }))
                    .into_any_element()
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::component::diff::DiffFile;

    use super::whole_patch;

    #[test]
    fn added_deleted_and_renamed_files_have_diffs_too() {
        // The patches as GitHub gives them for a new file, a removed one and a renamed one with an edit.
        for patch in [
            "@@ -0,0 +1,2 @@\n+one\n+two",
            "@@ -1,2 +0,0 @@\n-one\n-two",
            "@@ -1,2 +1,2 @@\n one\n-two\n+TWO\n\\ No newline at end of file",
        ] {
            let files = DiffFile::parse(&whole_patch("a.rs", patch));
            assert_eq!(files.map(|f| f.len()).ok(), Some(1), "{patch}");
        }
    }

    #[test]
    fn githubs_patch_is_readable_as_a_diff_of_that_file() {
        let patch = "@@ -1,2 +1,2 @@\n one\n-two\n+TWO";
        let files = DiffFile::parse(&whole_patch("src/a.rs", patch)).expect("parses");
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path().as_ref(), "src/a.rs");
    }
}
