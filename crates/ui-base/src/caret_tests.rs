//! The gliding caret in real text boxes in a test window.

use std::time::Duration;

use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px,
};
use gpui_kit::component::input::{
    Input, InputState, Textarea, TextareaState, take_drawn_caret,
};

struct Boxes {
    line: Entity<InputState>,
    page: Entity<TextareaState>,
}

impl Render for Boxes {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(400.0))
            .child(Input::new(&self.line))
            .child(Textarea::new(&self.page))
    }
}

fn open(cx: &mut TestAppContext) -> (Entity<Boxes>, &mut VisualTestContext) {
    cx.update(gpui_kit::component::init);
    let (view, cx) = cx.add_window_view(|window, cx| Boxes {
        line: cx.new(|cx| InputState::new(window, cx)),
        page: cx.new(|cx| TextareaState::new(window, cx).auto_grow(2, 8)),
    });
    cx.update(|window, cx| {
        window.activate_window();
        view.read(cx).line.clone().update(cx, |line, cx| line.focus(window, cx));
    });
    cx.run_until_parked();
    (view, cx)
}

/// Draws a frame `after` the last one and says where the caret went.
fn frame(cx: &mut VisualTestContext, after: Duration) -> Option<gpui::Bounds<gpui::Pixels>> {
    cx.executor().advance_clock(after);
    cx.update(|window, cx| {
        take_drawn_caret(cx);
        window.refresh();
    });
    cx.run_until_parked();
    cx.update(|_, cx| take_drawn_caret(cx))
}

const A_FRAME: Duration = Duration::from_millis(16);
const LONG: Duration = Duration::from_secs(2);

#[gpui::test]
fn the_caret_glides_along_the_line_to_the_end_of_what_was_typed(cx: &mut TestAppContext) {
    let (_view, cx) = open(cx);
    let start = frame(cx, LONG).expect("a focused box has a caret");
    assert_eq!(start.size.width, px(2.0));

    cx.simulate_input("a long enough piece of text");
    let on_the_way = frame(cx, A_FRAME).expect("caret");
    frame(cx, LONG);
    let end = frame(cx, LONG).expect("caret");
    assert!(end.origin.x > start.origin.x + px(60.0), "{start:?} {end:?}");
    assert!(
        on_the_way.origin.x < end.origin.x - px(2.0),
        "it was already there: {on_the_way:?} {end:?}"
    );
}

#[gpui::test]
fn the_caret_is_gone_while_text_is_selected_and_when_the_box_loses_the_keyboard(
    cx: &mut TestAppContext,
) {
    let (_view, cx) = open(cx);
    cx.simulate_input("words");
    assert!(frame(cx, LONG).is_some());
    cx.simulate_keystrokes("shift-left shift-left");
    assert_eq!(frame(cx, LONG), None);
    cx.simulate_keystrokes("right");
    assert!(frame(cx, LONG).is_some());
    cx.update(gpui::Window::blur);
    assert_eq!(frame(cx, LONG), None);
}

#[gpui::test]
fn the_caret_jumps_to_a_new_line_instead_of_sweeping_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.update(|window, cx| {
        view.read(cx).page.clone().update(cx, |page, cx| page.focus(window, cx));
    });
    cx.run_until_parked();
    let start = frame(cx, LONG).expect("caret");
    cx.simulate_input("a long enough piece of text");
    frame(cx, LONG);
    let end = frame(cx, LONG).expect("caret");
    assert!(end.origin.x > start.origin.x + px(60.0));

    cx.simulate_keystrokes("enter");
    let next = frame(cx, A_FRAME).expect("caret");
    assert!(next.origin.y > end.origin.y, "{end:?} {next:?}");
    assert!(
        (next.origin.x - start.origin.x).abs() < px(1.0),
        "it swept back: {start:?} {next:?}"
    );
}

/// Every upright sliver on the screen that can be seen: what a caret looks like, whoever painted it.
fn visible_carets(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .painted_quads()
            .iter()
            .filter(|quad| {
                let width = quad.bounds.size.width.as_f32() / scale;
                let height = quad.bounds.size.height.as_f32() / scale;
                let seen = quad.background.as_solid().is_some_and(|ink| ink.a > 0.01);
                seen && width <= 3.0 && (8.0..32.0).contains(&height)
            })
            .count()
    })
}

#[gpui::test]
fn only_the_smooth_caret_can_be_seen(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    cx.simulate_input("words");
    frame(cx, A_FRAME);
    assert_eq!(visible_carets(cx), 1, "in a one-line box");

    cx.update(|window, cx| {
        view.read(cx).page.clone().update(cx, |page, cx| page.focus(window, cx));
    });
    cx.run_until_parked();
    cx.simulate_input("more words");
    frame(cx, A_FRAME);
    assert_eq!(visible_carets(cx), 1, "in a box of several lines");
}

#[gpui::test]
fn with_motion_reduced_the_caret_is_there_at_once(cx: &mut TestAppContext) {
    let (_view, cx) = open(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    frame(cx, LONG);
    cx.simulate_input("a long enough piece of text");
    let first = frame(cx, A_FRAME).expect("caret");
    frame(cx, LONG);
    assert_eq!(frame(cx, LONG), Some(first));
}
