//! The workspace's name drawn in a test window.

use gpui::TestAppContext;
use gpui_kit::prelude::*;
use gpui_kit::{Context, IntoElement, Render, Window, div, px};

use super::{banner, name_cell};

struct Row;

impl Render for Row {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = "a-folder-with-a-very-long-name-that-cannot-fit".to_owned();
        div()
            .w(px(220.0))
            .flex()
            .child(name_cell(name, banner::on_banner(cx), |menu, _, _| menu))
            .child(
                div()
                    .debug_selector(|| "beside".to_owned())
                    .flex_none()
                    .w(px(56.0))
                    .h(px(24.0)),
            )
    }
}

#[gpui::test]
fn a_long_name_stops_before_the_buttons_beside_it(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let (_view, cx) = cx.add_window_view(|_, _| Row);
    cx.run_until_parked();

    let name = cx.debug_bounds("workspace-name").expect("the name");
    let beside = cx.debug_bounds("beside").expect("the buttons");
    assert!(
        name.right() <= beside.left(),
        "name at {name:?}, buttons at {beside:?}"
    );
}
