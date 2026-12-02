//! Review guides (beta) on a pull request's page: a button, and the writer model's explanation under it. Shown when
//! guides are on for the project; the words come from `vivianne_runtime::review::guide`.

use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, div};
use vivianne_runtime::review::guide;
use vivianne_ui_base::error::error_text;

use super::markdown;
use super::prs::Prs;

impl Prs {
    fn explain(&mut self, cx: &mut Context<Self>) {
        let number = self.review.number;
        let (Some(pull), Some(backend)) = (self.pull_ref(number), crate::backend::get()) else { return };
        let events = backend.events.clone();
        let folder = PathBuf::from(self.root_folder());
        self.review.explaining = true;
        self.review.guide = None;
        let view = cx.entity().downgrade();
        crate::backend::run(cx, async move { guide::explain(events, &folder, &pull).await }, move |said, cx| {
            view.update(cx, |this, cx| {
                // Another pull request may have been opened meanwhile.
                if this.review.number == number {
                    this.review.explaining = false;
                    this.review.guide = Some(said);
                    cx.notify();
                }
            })
            .ok();
        });
        cx.notify();
    }

    /// The guide part of pull request `number`; nothing when guides are off.
    pub(super) fn guide_block(&self, number: i64, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let pane = &self.review;
        if pane.number != number || !pane.guides {
            return Vec::new();
        }
        if pane.explaining {
            return vec![vivianne_ui_base::motion::busy("Writing a guide\u{2026}").into_any_element()];
        }
        let button = Button::new("review-guide")
            .ghost()
            .small()
            .icon(IconName::BookOpen)
            .label(if pane.guide.is_some() { "Explain again" } else { "Explain this change" })
            .on_click(cx.listener(|this, _, _, cx| this.explain(cx)));
        let mut shown = vec![div().flex().child(button).into_any_element()];
        match &pane.guide {
            Some(Ok(said)) => shown.push(markdown("review-guide-text", said)),
            Some(Err(why)) => shown.push(error_text(why.clone()).into_any_element()),
            None => {}
        }
        shown
    }
}
