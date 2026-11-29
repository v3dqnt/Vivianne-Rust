//! The page as drawn: its header, your own projects, and the directory.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{IconName, Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, SharedString, Window, div, px};
use vivianne_projects::about::CATEGORIES;

use super::ExploreView;
use crate::theme::{self, color};

impl ExploreView {
    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let who = match (&self.address, &self.user) {
            (Some(address), Some(user)) => format!("{user} at {address}"),
            (Some(address), None) => format!("browsing {address}, not signed in"),
            (None, _) => "not connected".to_owned(),
        };
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(20.0))
                    .text_color(color(theme::TEXT))
                    .child("Explore shared projects"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(color(theme::FAINT))
                    .child(who),
            )
            .child(
                Button::new("explore-refresh")
                    .ghost()
                    .small()
                    .label("Refresh")
                    .on_click(cx.listener(|view, _, _, cx| view.refresh(cx))),
            )
            .child(
                Button::new("explore-connection")
                    .ghost()
                    .small()
                    .label("Connection")
                    .selected(self.connecting)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.connecting = !view.connecting;
                        cx.notify();
                    })),
            )
    }

    /// Your memberships, invitations and requests waiting.
    fn yours(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if self.mine.projects.is_empty() && self.mine.requests.is_empty() {
            return None;
        }
        let memberships = self.mine.projects.iter().enumerate().map(|(index, entry)| {
            let listing = entry.project.clone();
            let id = listing.id.clone();
            let invited = entry.status == vivianne_projects::membership::Status::Invited;
            let what = format!("{:?}, {:?}", entry.role, entry.status).to_lowercase();
            row(("mine", index))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(entry.project.name.clone()),
                )
                .child(div().text_color(color(theme::MUTED)).child(what))
                .when(invited, |row| {
                    row.child(
                        Button::new(("accept", index))
                            .outline()
                            .xsmall()
                            .label("Accept invitation")
                            .on_click(
                                cx.listener(move |view, _, _, cx| view.accept(id.clone(), cx)),
                            ),
                    )
                })
                .on_click(cx.listener(move |view, _, _, cx| view.show(listing.clone(), cx)))
        });
        let requests = self.mine.requests.iter().enumerate().map(|(index, asked)| {
            let request = asked.request.id.clone();
            let name = asked.project.as_ref().map_or_else(
                || "A project you can no longer see".to_owned(),
                |p| p.name.clone(),
            );
            row(("asked", index))
                .child(div().flex_1().min_w_0().truncate().child(name))
                .child(div().text_color(color(theme::MUTED)).child("waiting"))
                .child(
                    Button::new(("withdraw", index))
                        .ghost()
                        .xsmall()
                        .label("Withdraw")
                        .on_click(
                            cx.listener(move |view, _, _, cx| view.withdraw(request.clone(), cx)),
                        ),
                )
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(div().text_color(color(theme::MUTED)).child("Yours"))
                .children(memberships)
                .children(requests),
        )
    }

    fn directory(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let categories =
            std::iter::once("")
                .chain(CATEGORIES)
                .enumerate()
                .map(|(index, category)| {
                    Button::new(("category", index))
                        .ghost()
                        .xsmall()
                        .label(if category.is_empty() { "all" } else { category })
                        .selected(self.category == category)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.category = category;
                            view.search_again(cx);
                        }))
                });
        let listings = self.listings.iter().enumerate().map(|(index, listing)| {
            let open = listing.clone();
            let tags = listing.about.tags.join(", ");
            let facts: Vec<&str> = [listing.about.category.as_str(), tags.as_str()]
                .into_iter()
                .filter(|f| !f.is_empty())
                .collect();
            div()
                .id(("listing", index))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .px(px(12.0))
                .py(px(9.0))
                .rounded(px(10.0))
                .bg(color(theme::SURFACE))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(color(theme::TEXT))
                                .child(listing.name.clone()),
                        )
                        .child(
                            div()
                                .text_color(color(theme::FAINT))
                                .child(listing.slug.clone()),
                        ),
                )
                .child(
                    div()
                        .truncate()
                        .text_color(color(theme::MUTED))
                        .child(listing.summary.clone()),
                )
                .child(
                    div()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(color(theme::FAINT))
                        .child(facts.join(" · ")),
                )
                .on_click(cx.listener(move |view, _, _, cx| view.show(open.clone(), cx)))
        });
        let empty = if self.answered != self.asked {
            Some("Loading…")
        } else if self.listings.is_empty() && self.problem.is_none() {
            Some("No public projects match.")
        } else {
            None
        };
        let last = self.listings.last().map(|l| l.slug.clone());
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                Input::new(&self.search).cleanable(true).suffix(
                    Button::new("explore-search")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Search)
                        .on_click(cx.listener(|view, _, _, cx| view.search_again(cx))),
                ),
            )
            .child(div().flex().flex_wrap().gap(px(4.0)).children(categories))
            .children(empty.map(|text| div().text_color(color(theme::MUTED)).child(text)))
            .children(listings)
            .children(last.filter(|_| self.more).map(|after| {
                Button::new("explore-more")
                    .outline()
                    .small()
                    .label("Show more")
                    .on_click(
                        cx.listener(move |view, _, _, cx| view.load_page(Some(after.clone()), cx)),
                    )
            }))
    }
}

fn row(id: (&'static str, usize)) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(SharedString::from(format!("{}-{}", id.0, id.1)))
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(12.0))
        .py(px(6.0))
        .rounded(px(10.0))
        .bg(color(theme::SURFACE))
}

impl Render for ExploreView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.clear_note) {
            self.note
                .update(cx, |note, cx| note.set_value("", window, cx));
        }
        let unconnected = self.service.is_none();
        let body = div()
            .w_full()
            .max_w(px(theme::COLUMN_MAX))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(self.header(cx))
            .children(
                self.problem
                    .clone()
                    .map(|why| div().text_color(color(theme::DANGER)).child(why)),
            )
            .when(self.connecting || unconnected, |body| {
                body.child(self.connection_form(cx))
            })
            .when(!unconnected, |body| match &self.open {
                Some(open) => body.child(self.project_page(open, cx)),
                None => body.children(self.yours(cx)).child(self.directory(cx)),
            });
        div()
            .id("explore")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .justify_center()
            .px(px(theme::SIDE_PAD))
            .py(px(theme::GAP))
            .text_size(px(theme::TEXT_SM))
            .child(body)
    }
}
