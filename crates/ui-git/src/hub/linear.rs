//! Linear's issues on the Issues page: offered only when a Linear key is saved (Settings > Source control). The open
//! issues assigned to the person; clicking one opens it in Linear.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Div, FontWeight, div, px};
use vivianne_tools::connections::linear::{self, Assigned};

use super::issues::Issues;
use super::loading;
use crate::theme::{self, color};
use crate::ui::{self, Load, list_row, problem, split};

#[derive(Default)]
pub(super) struct Pane {
    pub(super) connected: bool,
    pub(super) shown: bool,
    list: Load<Assigned>,
}

impl Issues {
    pub(super) fn find_linear(&mut self, cx: &mut Context<Self>) {
        let view = cx.entity().downgrade();
        crate::backend::run(cx, linear::account(), move |account, cx| {
            view.update(cx, |this, cx| {
                this.linear.connected = account.is_some();
                cx.notify();
            })
            .ok();
        });
    }

    fn read_linear(&mut self, cx: &mut Context<Self>) {
        self.linear.list = Load::Loading;
        let view = cx.entity().downgrade();
        crate::backend::run(cx, linear::assigned(), move |answer, cx| {
            view.update(cx, |this, cx| {
                this.linear.list = Load::from(answer);
                cx.notify();
            })
            .ok();
        });
        cx.notify();
    }

    /// Which tracker the page lists.
    pub(super) fn source_choice(&self, cx: &mut Context<Self>) -> Div {
        let choice = |id: &'static str, said: &'static str, linear: bool, cx: &mut Context<Self>| {
            let chosen = self.linear.shown == linear;
            let button = Button::new(id).xsmall().label(said).font_weight(if chosen { FontWeight::SEMIBOLD } else { FontWeight::NORMAL }).on_click(cx.listener(move |this, _, _, cx| {
                this.linear.shown = linear;
                if linear {
                    this.read_linear(cx);
                }
                cx.notify();
            }));
            if chosen { button.primary() } else { button.ghost() }
        };
        div().flex().flex_none().gap(px(6.0)).px(px(14.0)).py(px(8.0)).child(choice("issues-github", "GitHub", false, cx)).child(choice("issues-linear", "Linear", true, cx))
    }

    pub(super) fn linear_view(&self, cx: &mut Context<Self>) -> Div {
        let found = self.linear.list.data();
        let rows: Vec<AnyElement> = found.map_or_else(Vec::new, |found| {
            found
                .issues
                .iter()
                .enumerate()
                .map(|(at, issue)| {
                    let url = issue.url.clone();
                    list_row(
                        ("linear-row", at),
                        false,
                        Icon::empty().path("icons/circle-dot.svg").size(px(15.0)).text_color(color(theme::palette().ink_muted)).into_any_element(),
                        issue.title.clone(),
                        format!("{} · {} · {}", issue.identifier, issue.state, issue.priority),
                        None,
                        move |_, _, cx| cx.open_url(&url),
                    )
                    .into_any_element()
                })
                .collect()
        });
        let listing = div()
            .flex()
            .flex_col()
            .child(ui::muted("Open issues assigned to you in Linear").px(px(14.0)).py(px(4.0)))
            .child(div().flex().px(px(14.0)).pb(px(6.0)).child(Button::new("linear-again").ghost().xsmall().label("Refresh").on_click(cx.listener(|this, _, _, cx| this.read_linear(cx)))))
            .children(self.linear.list.error().map(problem))
            .children(matches!(self.linear.list, Load::Loading).then(loading))
            .children(rows)
            .children(found.is_some_and(|f| f.more).then(|| ui::faint("Showing the 50 changed last; see the rest in Linear").px(px(12.0)).py(px(8.0))));
        let empty = if found.is_some_and(|f| f.issues.is_empty()) { "Nothing is assigned to you." } else { "An issue opens in Linear." };
        split(listing, None, empty, "linear-issues")
    }
}
