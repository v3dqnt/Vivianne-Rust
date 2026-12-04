//! The front page: the header with who you are, the public directory, and your own projects.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::tab::{Tab, TabBar};
use gpui_kit::component::{Disableable as _, IconName, Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, ClipboardItem, Context, FontWeight, Window, div, px};
use vivianne_projects::about::CATEGORIES;
use vivianne_projects::membership::Status;
use vivianne_projects::wire::Listing;

use super::ui::{
    avatar, card, chip, done, label, loading, muted, nothing, problem, row, title,
    warning_chip,
};
use super::{ExploreView, Front};
use vivianne_ui_base::explore::{host_of, person};
use crate::theme::{self, color};

impl ExploreView {
    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let signed_in = self.user.is_some();
        let top = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(theme::rem(theme::TEXT_TITLE))
                    .text_color(color(theme::palette().ink))
                    .child("Shared projects"),
            )
            .child(div().flex_1())
            .when(signed_in, |top| {
                top.child(
                    Button::new("explore-new")
                        .primary()
                        .small()
                        .icon(IconName::Plus)
                        .label("New project")
                        .on_click(cx.listener(|view, _, window, cx| view.new_project(window, cx))),
                )
            })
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
                    .icon(IconName::Settings)
                    .tooltip("Which service")
                    .selected(self.connecting)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.connecting = !view.connecting;
                        cx.notify();
                    })),
            );
        let whose = self.address.as_ref().map(|a| format!("Using {a}"));
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(top)
            .children(whose.map(label))
            .child(self.account(cx))
    }

    /// Who you are, or the one button that makes you someone.
    fn account(&self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(user) = &self.user {
            let id = user.clone();
            let shown = person(user, self.name.as_deref());
            return row("explore-account")
                .child(avatar(shown.clone()))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(format!("Signed in as {shown}")),
                )
                .child(
                    Button::new("explore-copy-id")
                        .ghost()
                        .xsmall()
                        .label("Copy my member id")
                        .tooltip("Give it to someone who wants to invite you")
                        .on_click(cx.listener(move |view, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(id.clone()));
                            view.notice = Some("Your member id is copied.".to_owned());
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("explore-sign-out")
                        .ghost()
                        .xsmall()
                        .label("Sign out")
                        .on_click(cx.listener(|view, _, _, cx| view.sign_out(cx))),
                )
                .into_any_element();
        }
        let Some(settings) = &self.sign_in else {
            return div().into_any_element();
        };
        let said = if self.waiting.is_some() {
            "Finish signing in in your browser, then come back.".to_owned()
        } else {
            format!(
                "Sign in to join projects or make your own. Opens {} in your browser.",
                host_of(&settings.authorize_endpoint)
            )
        };
        let again = self.waiting.as_ref().map(|(url, _)| url.clone());
        card()
            .child(muted(said))
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        Button::new("explore-sign-in")
                            .primary()
                            .small()
                            .label("Sign in")
                            .disabled(self.waiting.is_some())
                            .on_click(cx.listener(|view, _, _, cx| view.browser_sign_in(cx))),
                    )
                    .children(again.map(|url| {
                        Button::new("explore-open-again")
                            .ghost()
                            .small()
                            .label("Open the page again")
                            .on_click(move |_, _, cx| cx.open_url(&url))
                    }))
                    .when(self.waiting.is_some(), |row| {
                        row.child(
                            Button::new("explore-cancel-sign-in")
                                .ghost()
                                .small()
                                .label("Cancel")
                                .on_click(cx.listener(|view, _, _, cx| {
                                    view.waiting = None;
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .into_any_element()
    }

    fn front_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let yours = self.mine.projects.len() + self.mine.requests.len();
        TabBar::new("explore-front")
            .segmented()
            .selected_index(usize::from(self.front == Front::Yours))
            .on_click(cx.listener(|view, index: &usize, _, cx| {
                view.front = if *index == 0 {
                    Front::Discover
                } else {
                    Front::Yours
                };
                cx.notify();
            }))
            .child(Tab::new().label("Discover"))
            .child(Tab::new().label(format!("Yours ({yours})")))
    }

    fn listing_row(
        listing: &Listing,
        index: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let open = listing.clone();
        let chips = std::iter::once(listing.about.category.clone())
            .chain(listing.about.tags.iter().cloned())
            .filter(|t| !t.is_empty())
            .map(chip);
        row(format!("listing-{index}"))
            .flex_col()
            .items_start()
            .gap(px(4.0))
            .child(title(listing.name.clone()))
            .when(!listing.summary.is_empty(), |card| {
                card.child(
                    div()
                        .w_full()
                        .truncate()
                        .text_color(color(theme::palette().ink_muted))
                        .child(listing.summary.clone()),
                )
            })
            .child(div().flex().flex_wrap().gap(px(4.0)).children(chips))
            .on_click(cx.listener(move |view, _, _, cx| view.show(open.clone(), cx)))
    }

    fn discover(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let categories: Vec<_> = std::iter::once("")
            .chain(CATEGORIES)
            .enumerate()
            .map(|(index, category)| {
                Button::new(("category", index))
                    .ghost()
                    .xsmall()
                    .label(if category.is_empty() { "all" } else { category })
                    .selected(self.category == category)
                    .flex_none()
                    // The chosen category is also bold, so it is not told by its tint alone.
                    .font_weight(if self.category == category {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.category = category;
                        view.search_again(cx);
                    }))
            })
            .collect();
        let listings: Vec<_> = self
            .listings
            .iter()
            .enumerate()
            .map(|(index, listing)| Self::listing_row(listing, index, cx).into_any_element())
            .collect();
        let waiting = self.answered != self.asked;
        let empty = !waiting && self.listings.is_empty() && self.problem.is_none();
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
                        .tooltip("Search projects")
                        .on_click(cx.listener(|view, _, _, cx| view.search_again(cx))),
                ),
            )
            // One row that scrolls sideways, never wrapped into several.
            .child(
                div()
                    .id("explore-categories")
                    .flex()
                    .gap(px(4.0))
                    .overflow_x_scroll()
                    .children(categories),
            )
            .when(waiting, |list| list.child(loading("Looking…")))
            .when(empty, |list| {
                list.child(nothing(
                    "No projects here yet",
                    "Sign in and press New project to make the first.",
                ))
            })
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

    fn yours(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let memberships = self.mine.projects.iter().enumerate().map(|(index, entry)| {
            let listing = entry.project.clone();
            let id = listing.id.clone();
            let invited = entry.status == Status::Invited;
            let state = match entry.status {
                Status::Active => entry.role.label().to_owned(),
                Status::Invited => format!("invited as {}", entry.role.label()),
                Status::Suspended => "suspended".to_owned(),
                Status::Removed => "removed".to_owned(),
            };
            row(format!("mine-{index}"))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(entry.project.name.clone()),
                )
                .when(
                    entry.project.lifecycle == vivianne_projects::model::Lifecycle::Draft,
                    |row| row.child(warning_chip("not published")),
                )
                .child(chip(state))
                .when(invited, |row| {
                    row.child(
                        Button::new(("accept", index))
                            .primary()
                            .xsmall()
                            .label("Accept")
                            .on_click(
                                cx.listener(move |view, _, _, cx| view.accept(id.clone(), cx)),
                            ),
                    )
                })
                .on_click(cx.listener(move |view, _, _, cx| view.show(listing.clone(), cx)))
        });
        let memberships: Vec<_> = memberships.map(IntoElement::into_any_element).collect();
        let requests = self.mine.requests.iter().enumerate().map(|(index, asked)| {
            let request = asked.request.id.clone();
            let name = asked.project.as_ref().map_or_else(
                || "A project you can no longer see".to_owned(),
                |p| p.name.clone(),
            );
            row(format!("asked-{index}"))
                .child(div().flex_1().min_w_0().truncate().child(name))
                .child(warning_chip("waiting for approval"))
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
        let requests: Vec<_> = requests.map(IntoElement::into_any_element).collect();
        let empty = memberships.is_empty() && requests.is_empty();
        let hint = if self.user.is_some() {
            "Make a project, or ask to join one."
        } else {
            "Sign in to see your projects."
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .when(empty, |list| list.child(nothing("Nothing yet", hint)))
            .children(memberships)
            .children(requests)
    }
}

impl Render for ExploreView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.clear_inputs) {
            self.note
                .update(cx, |note, cx| note.set_value("", window, cx));
            self.invite
                .update(cx, |invite, cx| invite.set_value("", window, cx));
            self.repository_input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        let connected = self.service.is_some();
        let body = div()
            .w_full()
            .max_w(px(theme::COLUMN_MAX))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(self.header(cx))
            .children(self.problem.clone().map(problem))
            .children(self.notice.clone().map(done))
            .when(self.connecting, |body| {
                body.child(self.connection_panel(cx))
            })
            .when(!connected && self.problem.is_none(), |body| {
                if self.connecting {
                    body.child(nothing(
                        "The saved address can't be used",
                        "Enter the service's address above.",
                    ))
                } else {
                    body.child(loading("Opening…"))
                }
            })
            .when(connected, |body| match (&self.form, &self.open) {
                (Some(form), _) => body.child(Self::form_page(form, cx)),
                (None, Some(open)) => body.child(self.project_page(open, cx)),
                (None, None) => body.child(self.front_tabs(cx)).child(match self.front {
                    Front::Discover => self.discover(cx).into_any_element(),
                    Front::Yours => self.yours(cx).into_any_element(),
                }),
            });
        div()
            .id("explore")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .justify_center()
            .px(px(theme::SIDE_PAD))
            .py(px(theme::GAP))
            .text_size(theme::rem(theme::TEXT_SM))
            .child(body)
    }
}
