//! The releases tab.

use super::*;

/// Releases asked for in one page.
const PER_PAGE: usize = 30;

pub struct Releases {
    list: Load<Vec<Value>>,
}

impl Releases {
    pub fn new(root: String, cx: &mut Context<Self>) -> Self {
        ui::call(
            cx,
            &root,
            format!("/repos/{{repo}}/releases?per_page={PER_PAGE}"),
            "GET",
            None,
            |this: &mut Self, answer, cx| {
                this.list = Load::from(answer.map(|v| list(&v).to_vec()));
                cx.notify();
            },
        );
        Self {
            list: Load::Loading,
        }
    }
}

impl Render for Releases {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let now = time::now();
        let body: AnyElement = match &self.list {
            Load::Loading => loading(),
            Load::Failed(e) => problem(e).into_any_element(),
            Load::Done(releases) if releases.is_empty() => div()
                .p(px(16.0))
                .child(muted("No releases yet."))
                .into_any_element(),
            Load::Done(releases) => div()
                .max_w(px(880.0))
                .px(px(16.0))
                .py(px(12.0))
                .flex()
                .flex_col()
                .gap(px(16.0))
                .children(ui::cap_note(releases.len(), PER_PAGE))
                .children(releases.iter().map(|r| {
                    let url = s(r, "html_url").to_owned();
                    let published = if s(r, "published_at").is_empty() {
                        s(r, "created_at")
                    } else {
                        s(r, "published_at")
                    };
                    let tag = |text: &'static str, hex: u32| {
                        div()
                            .px(px(4.0))
                            .rounded(px(4.0))
                            .bg(color(theme::palette().surface_2))
                            .text_size(vivianne_ui_base::theme::rem(theme::TEXT_XS))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color(hex))
                            .child(text)
                    };
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .pb(px(16.0))
                        .border_b_1()
                        .border_color(color(theme::palette().hairline))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(vivianne_ui_base::theme::rem(14.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(
                                            if s(r, "name").is_empty() {
                                                s(r, "tag_name")
                                            } else {
                                                s(r, "name")
                                            }
                                            .to_owned(),
                                        ),
                                )
                                .child(
                                    div()
                                        .px(px(4.0))
                                        .rounded(px(4.0))
                                        .border_1()
                                        .border_color(color(theme::palette().hairline_strong))
                                        .font_family(theme::MONO)
                                        .text_size(vivianne_ui_base::theme::rem(theme::TEXT_XS))
                                        .text_color(color(theme::palette().ink_muted))
                                        .child(s(r, "tag_name").to_owned()),
                                )
                                .children(
                                    r.get("prerelease")
                                        .and_then(Value::as_bool)
                                        .unwrap_or(false)
                                        .then(|| tag("Pre-release", theme::palette().warning)),
                                )
                                .children(
                                    r.get("draft")
                                        .and_then(Value::as_bool)
                                        .unwrap_or(false)
                                        .then(|| tag("Draft", theme::palette().ink_muted)),
                                )
                                .child(div().flex_1())
                                .child(muted(time::ago(published, now)))
                                .child(
                                    Button::new(SharedString::from(format!(
                                        "release-{}",
                                        n(r, "id")
                                    )))
                                    .ghost()
                                    .xsmall()
                                    .label("Open")
                                    .on_click(move |_e, _w, cx| cx.open_url(&url)),
                                ),
                        )
                        .children((!s(r, "body").is_empty()).then(|| {
                            markdown(format!("release-{}-body", n(r, "id")), s(r, "body"))
                        }))
                        .child(
                            div().flex().flex_wrap().gap(px(12.0)).children(
                                list(r.get("assets").unwrap_or(&Value::Null))
                                    .iter()
                                    .map(|a| {
                                        let url = s(a, "browser_download_url").to_owned();
                                        div()
                                            .id(SharedString::from(format!("asset-{}", n(a, "id"))))
                                            .font_family(theme::MONO)
                                            .text_size(vivianne_ui_base::theme::rem(theme::TEXT_XS))
                                            .text_color(color(theme::palette().accent_text))
                                            .cursor_pointer()
                                            .on_click(move |_e, _w, cx| cx.open_url(&url))
                                            .child(format!(
                                                "{} ({} MB · {}↓)",
                                                s(a, "name"),
                                                n(a, "size") / 1024 / 1024,
                                                n(a, "download_count")
                                            ))
                                    }),
                            ),
                        )
                }))
                .into_any_element(),
        };
        div()
            .id("releases")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(body)
    }
}
