//! The Turn on/off and Remove buttons of a machine drawn in a test window and clicked. The machines file is one in a
//! temporary folder that cannot be read, so the change fails and the page must say so. Nothing here touches the real
//! machines file or reaches a machine.

use std::path::PathBuf;

use gpui::{Context, Modifiers, TestAppContext, VisualTestContext};
use gpui_kit::prelude::*;
use gpui_kit::{IntoElement, Render, Window, div, px};

use super::{change_buttons, problem};

struct Row {
    file: PathBuf,
}

impl Render for Row {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(700.0))
            .child(change_buttons("machine-1".to_owned(), true, self.file.clone()))
    }
}

/// A machines file that is not a catalog, in a folder of its own.
fn unreadable_file() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("viv-machines-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("a temporary folder");
    let file = dir.join("machines.json");
    std::fs::write(&file, "not a machines file").expect("a file to break");
    file
}

fn open(cx: &mut TestAppContext, file: PathBuf) -> &mut VisualTestContext {
    cx.update(gpui_kit::component::init);
    let (_view, cx) = cx.add_window_view(|_, _| Row { file: file.clone() });
    cx.run_until_parked();
    cx
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).expect(selector);
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn turning_a_machine_off_says_why_when_its_file_cannot_be_read(cx: &mut TestAppContext) {
    let file = unreadable_file();
    let cx = open(cx, file.clone());
    click(cx, "machine-toggle-machine-1");
    assert!(
        problem().contains("could not be read"),
        "the page said {:?}",
        problem()
    );
    let _ = std::fs::remove_dir_all(file.parent().expect("its folder"));
}

#[gpui::test]
fn removing_a_machine_says_why_when_its_file_cannot_be_read(cx: &mut TestAppContext) {
    let file = unreadable_file();
    let cx = open(cx, file.clone());
    click(cx, "machine-remove-machine-1");
    assert!(
        problem().contains("could not be read"),
        "the page said {:?}",
        problem()
    );
    let _ = std::fs::remove_dir_all(file.parent().expect("its folder"));
}
