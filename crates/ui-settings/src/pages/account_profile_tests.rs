//! The top of the Account page drawn in a test window. The name editor is drawn with a fake current name and a fake
//! save, so these tests never read or write the real profile.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Context, Modifiers, TestAppContext, VisualTestContext};
use gpui_kit::prelude::*;
use gpui_kit::{Hsla, IntoElement, Render, Window, div, px};

use super::{
    BANNER_HEIGHT, EDITING_KEY, ERROR_KEY, PICTURE_ERROR_KEY, banner, choose_picture, name_editor,
    remove_pictures,
};
use crate::profile::Profile;
use crate::theme::{self, color};
use crate::values::{Shared, Values};

struct Top;

impl Render for Top {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // The sheet the Settings dialog is painted on.
        div()
            .w(px(400.0))
            .bg(color(theme::palette().surface_1))
            .child(banner(&Profile::default(), &Shared::default()))
    }
}

#[gpui::test]
fn a_banner_without_a_picture_can_be_told_from_the_dialog_behind_it(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let (_view, cx) = cx.add_window_view(|_, _| Top);
    cx.run_until_parked();
    let sheet = Hsla::from(color(theme::palette().surface_1));
    let told_apart = cx.update(|window, _| {
        let scale = window.scale_factor();
        window.painted_quads().iter().any(|quad| {
            let height = quad.bounds.size.height.as_f32() / scale;
            (height - BANNER_HEIGHT).abs() < 1.0
                && quad
                    .background
                    .as_solid()
                    .is_some_and(|fill| fill.a > 0.5 && fill != sheet)
        })
    });
    assert!(told_apart, "the banner is a blank gap above the photo");
}

type Saved = Rc<RefCell<Vec<String>>>;
/// How many times the Remove pictures action ran.
type Cleared = Rc<RefCell<u32>>;

struct Editor {
    values: Shared,
    saved: Saved,
    reply: Result<(), String>,
    cleared: Cleared,
    clear_reply: Result<(), String>,
}

impl Render for Editor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (saved, reply) = (self.saved.clone(), self.reply.clone());
        let (cleared, clear_reply) = (self.cleared.clone(), self.clear_reply.clone());
        div().w(px(600.0)).child(name_editor(
            &self.values,
            "Ana".to_owned(),
            true,
            move |text| {
                saved.borrow_mut().push(text.to_owned());
                reply.clone()
            },
            move || {
                *cleared.borrow_mut() += 1;
                clear_reply.clone()
            },
            window,
            cx,
        ))
    }
}

/// Draws the name editor already open, where `reply` is what the save gives back and `clear_reply` what Remove
/// pictures gives back.
fn open_with(
    cx: &mut TestAppContext,
    reply: Result<(), String>,
    clear_reply: Result<(), String>,
) -> (Shared, Saved, Cleared, &mut VisualTestContext) {
    cx.update(gpui_kit::component::init);
    let values: Shared = Rc::new(RefCell::new(Values::default()));
    values
        .borrow_mut()
        .key_drafts
        .insert(EDITING_KEY.to_owned(), "1".to_owned());
    let saved: Saved = Rc::new(RefCell::new(Vec::new()));
    let cleared: Cleared = Rc::new(RefCell::new(0));
    // A dialog (the Remove confirm) needs the window's Root, as in the app.
    let (_view, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Editor {
            values: values.clone(),
            saved: saved.clone(),
            reply,
            cleared: cleared.clone(),
            clear_reply,
        });
        gpui_kit::base::Root::new(view, window, cx)
    });
    cx.run_until_parked();
    (values, saved, cleared, cx)
}

fn open(
    cx: &mut TestAppContext,
    reply: Result<(), String>,
) -> (Shared, Saved, &mut VisualTestContext) {
    let (values, saved, _, cx) = open_with(cx, reply, Ok(()));
    (values, saved, cx)
}

fn open_clearing(
    cx: &mut TestAppContext,
    clear_reply: Result<(), String>,
) -> (Shared, Cleared, &mut VisualTestContext) {
    let (values, _, cleared, cx) = open_with(cx, Ok(()), clear_reply);
    (values, cleared, cx)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).expect(selector);
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn saving_without_typing_keeps_the_name_and_closes_the_editor(cx: &mut TestAppContext) {
    let (values, saved, cx) = open(cx, Ok(()));
    click(cx, "profile-save");
    assert_eq!(*saved.borrow(), vec!["Ana".to_owned()]);
    assert!(!values.borrow().key_drafts.contains_key(EDITING_KEY));
}

#[gpui::test]
fn saving_after_typing_saves_what_was_typed(cx: &mut TestAppContext) {
    let (_values, saved, cx) = open(cx, Ok(()));
    click(cx, "profile-name-input");
    cx.simulate_keystrokes("end");
    for _ in 0..3 {
        cx.simulate_keystrokes("backspace");
    }
    cx.simulate_input("Bea");
    click(cx, "profile-save");
    assert_eq!(*saved.borrow(), vec!["Bea".to_owned()]);
}

#[gpui::test]
fn saving_after_clearing_the_box_saves_an_empty_name(cx: &mut TestAppContext) {
    let (_values, saved, cx) = open(cx, Ok(()));
    click(cx, "profile-name-input");
    cx.simulate_keystrokes("end");
    for _ in 0..3 {
        cx.simulate_keystrokes("backspace");
    }
    click(cx, "profile-save");
    assert_eq!(*saved.borrow(), vec![String::new()]);
}

#[gpui::test]
fn a_name_that_cannot_be_saved_says_why_and_keeps_the_editor_open(cx: &mut TestAppContext) {
    let (values, _saved, cx) = open(cx, Err("could not write the profile".to_owned()));
    click(cx, "profile-save");
    assert!(cx.debug_bounds("profile-name-error").is_some(), "the reason is shown under the row");
    assert_eq!(
        values.borrow().key_drafts.get(ERROR_KEY).map(String::as_str),
        Some("could not write the profile")
    );
    assert!(values.borrow().key_drafts.contains_key(EDITING_KEY), "the editor stays open");
    assert!(cx.debug_bounds("profile-name-input").is_some(), "the name box is still drawn");
}

/// A file in a new folder under the temp directory, with `bytes` as its content.
fn temp_file(name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("viv-picture-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("creates");
    let path = dir.join(name);
    std::fs::write(&path, bytes).expect("writes");
    path
}

#[test]
fn a_picture_of_the_wrong_type_is_refused_and_the_reason_is_kept() {
    let values: Shared = Rc::new(RefCell::new(Values::default()));
    let path = temp_file("setup.exe", b"x");
    assert!(!choose_picture(&values, &path));
    let kept = values.borrow().key_drafts.get(PICTURE_ERROR_KEY).cloned();
    assert!(kept.is_some_and(|why| why.contains("png")), "the page is told which types are taken");
}

#[test]
fn a_picture_that_cannot_be_decoded_is_refused_and_the_reason_is_kept() {
    let values: Shared = Rc::new(RefCell::new(Values::default()));
    let path = temp_file("corrupt.png", b"not really a picture");
    assert!(!choose_picture(&values, &path));
    assert!(values.borrow().key_drafts.contains_key(PICTURE_ERROR_KEY));
}

#[test]
fn a_usable_picture_is_accepted_and_an_old_reason_is_cleared() {
    let values: Shared = Rc::new(RefCell::new(Values::default()));
    values
        .borrow_mut()
        .key_drafts
        .insert(PICTURE_ERROR_KEY.to_owned(), "an old reason".to_owned());
    let path = temp_file("fine.png", b"");
    image::RgbaImage::from_pixel(2, 2, image::Rgba([0, 0, 0, 255]))
        .save(&path)
        .expect("writes a real picture");
    assert!(choose_picture(&values, &path));
    assert!(!values.borrow().key_drafts.contains_key(PICTURE_ERROR_KEY));
}

#[gpui::test]
fn remove_pictures_asks_before_anything_is_removed(cx: &mut TestAppContext) {
    let (_values, cleared, cx) = open_clearing(cx, Ok(()));
    click(cx, "profile-clear");
    assert_eq!(*cleared.borrow(), 0, "nothing is removed until the person confirms");
}

#[gpui::test]
fn a_picture_that_cannot_be_removed_says_why(cx: &mut TestAppContext) {
    let (values, _cleared, cx) = open_clearing(cx, Ok(()));
    cx.update(|window, app| {
        remove_pictures(
            &values,
            &|| Err("could not remove the photo".to_owned()),
            window,
            app,
        );
    });
    assert_eq!(
        values.borrow().key_drafts.get(PICTURE_ERROR_KEY).map(String::as_str),
        Some("could not remove the photo")
    );
}
