//! Keys against a real text box in a test window.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use gpui_kit::component::input::{InputEvent, TextareaState};
use vivianne_core::Mode;
use vivianne_runtime::mentions::Command;

use super::MenuBox;

struct Seen {
    sent: Rc<RefCell<u32>>,
    commands: Rc<RefCell<Vec<Command>>>,
    input: Entity<TextareaState>,
    menu: Entity<MenuBox>,
}

/// The text box inside its menu, with the keyboard on it, counting what would have been sent.
fn open<'a>(
    cx: &'a mut TestAppContext,
    folder: &std::path::Path,
) -> (Seen, &'a mut VisualTestContext) {
    cx.update(gpui_kit::component::init);
    let mut input = None;
    let (menu, cx) = cx.add_window_view(|window, cx| {
        let state = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 8)
                .submit_on_enter(true)
        });
        input = Some(state.clone());
        let mut menu = MenuBox::new(state, cx);
        menu.point_at(folder, "menu-test");
        menu
    });
    let input = input.expect("made");
    let sent = Rc::new(RefCell::new(0));
    let commands = Rc::new(RefCell::new(Vec::new()));
    cx.update(|window, cx| {
        let count = sent.clone();
        cx.subscribe(&input, move |_, event: &InputEvent, _| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                *count.borrow_mut() += 1;
            }
        })
        .detach();
        let got = commands.clone();
        cx.subscribe(&menu, move |_, command: &Command, _| {
            got.borrow_mut().push(*command);
        })
        .detach();
        input.update(cx, |input, cx| input.focus(window, cx));
    });
    cx.run_until_parked();
    (
        Seen {
            sent,
            commands,
            input,
            menu,
        },
        cx,
    )
}

fn text(seen: &Seen, cx: &mut VisualTestContext) -> String {
    cx.read(|cx| seen.input.read(cx).value().to_string())
}

#[gpui::test]
fn enter_picks_while_the_menu_is_open_and_sends_once_it_is_closed(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join(format!("viv-menu-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("readme.md"), "x").unwrap();
    std::fs::write(dir.join("recipe.md"), "x").unwrap();
    let (seen, cx) = open(cx, &dir);

    // A quoted mention offers files only, so no saved conversation is read (R7).
    cx.simulate_input("see @\"re");
    cx.run_until_parked();
    let labels = cx.read(|cx| seen.menu.read(cx).labels());
    assert!(labels.len() >= 2, "{labels:?}");

    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    assert_eq!(*seen.sent.borrow(), 0, "picking never sends");
    assert_eq!(text(&seen, cx), format!("see @\"{}\" ", labels[1]));

    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(*seen.sent.borrow(), 1, "with the menu closed Enter sends");
    let _ = std::fs::remove_dir_all(dir);
}

#[gpui::test]
fn escape_closes_and_a_command_changes_a_setting_without_staying_in_the_text(
    cx: &mut TestAppContext,
) {
    let (seen, cx) = open(cx, &std::env::temp_dir().join("viv-menu-none"));

    cx.simulate_input("/pla");
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.simulate_input("n");
    cx.run_until_parked();
    assert!(
        cx.read(|cx| seen.menu.read(cx).labels()).is_empty(),
        "stays closed"
    );

    cx.update(|window, cx| {
        seen.input
            .update(cx, |input, cx| input.set_value("", window, cx));
    });
    cx.run_until_parked();
    cx.simulate_input("/plan");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(*seen.commands.borrow(), [Command::Mode(Mode::Plan)]);
    assert_eq!(text(&seen, cx), "");
    assert_eq!(*seen.sent.borrow(), 0);
}
