//! The top of the Account page: a banner, a borderless round photo that overlaps it, and the person's name. The
//! photo and banner are pictures the person picks (copied into `~/.viv/profile/`); without them there is the
//! initials in the accent colour and a plain surface. Nothing shows a button: hovering the photo or the banner
//! shows a pencil over it and clicking it picks a picture, and a pencil beside the name edits the name in place.
//! Everything stays in this app.

use gpui_kit::base::h_flex;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::setting::SettingItem;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    FontWeight, Hsla, IntoElement, ObjectFit, PathPromptOptions, StatefulInteractiveElement as _,
    Styled, div, img, px,
};

use std::rc::Rc;

use crate::crop;
use crate::profile::{self, Kind};
use crate::values::Shared;
use crate::widgets::{confirm, error_text, keyed_input_with, typed_or};
use vivianne_ui_base::focus::Reachable as _;
use crate::theme::{self, color};

const BANNER_HEIGHT: f32 = 136.0;
const AVATAR: f32 = 92.0;
const NAME_KEY: &str = "profile-name";
/// Set in the drafts while the name is being edited.
const EDITING_KEY: &str = "profile-editing";
/// Why the last Save failed, shown under the name; kept in the drafts with the editor.
const ERROR_KEY: &str = "profile-name-error";
/// Why the last picture chosen, or the last Remove, could not be used; shown under the photo row.
const PICTURE_ERROR_KEY: &str = "profile-picture-error";

/// Whether a picture the person chose can be used; one that cannot is refused and the reason is kept for the page.
/// Returns whether the picture can be cropped.
fn choose_picture(values: &Shared, path: &std::path::Path) -> bool {
    let checked = profile::check_image(path).and_then(|_| {
        image::image_dimensions(path).map_err(|why| format!("That picture could not be read: {why}"))
    });
    let mut v = values.borrow_mut();
    match checked {
        Ok(_) => {
            v.key_drafts.remove(PICTURE_ERROR_KEY);
            true
        }
        Err(why) => {
            v.key_drafts.insert(PICTURE_ERROR_KEY.to_owned(), why);
            false
        }
    }
}

/// Asks for a picture, then opens the dialog to choose the part of it to use.
fn pick(kind: Kind, values: &Shared, window: &mut gpui_kit::Window, cx: &mut gpui_kit::App) {
    let values = values.clone();
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some("Use".into()),
    });
    window
        .spawn(cx, async move |cx| {
            if let Ok(Ok(Some(paths))) = chosen.await
                && let Some(path) = paths.into_iter().next()
            {
                // A file the picture cannot be read from is refused before the dialog opens.
                cx.update(|window, cx| {
                    if choose_picture(&values, &path) {
                        crop::open(kind, path, window, cx);
                    }
                    cx.refresh_windows();
                })
                .ok();
            }
        })
        .detach();
}

/// A pencil on a dimmed layer over a picture, shown only while the pointer is over it.
fn pencil_overlay(group: &'static str, round: bool) -> impl IntoElement {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .when(round, gpui_kit::Styled::rounded_full)
        .bg(Hsla {
            h: 0.0,
            s: 0.0,
            l: 0.0,
            a: 0.5,
        })
        .opacity(0.0)
        .group_hover(group, |style| style.opacity(1.0))
        .child(
            Icon::empty()
                .path("icons/pencil.svg")
                .size(px(if round { 22.0 } else { 20.0 }))
                .text_color(color(theme::palette().on_accent)),
        )
}

fn banner(p: &profile::Profile, values: &Shared) -> impl IntoElement {
    let values = values.clone();
    let base = div()
        .id("profile-banner")
        .group("profile-banner")
        .relative()
        .w_full()
        .h(px(BANNER_HEIGHT))
        .rounded(px(theme::RADIUS_SURFACE))
        .overflow_hidden()
        .cursor_pointer()
        // Without a picture: one step above the dialog's surface, so there is something to see and click.
        .bg(color(theme::palette().surface_2))
        .reachable_framed()
        .on_click(move |_e, window, cx| pick(Kind::Banner, &values, window, cx));
    let base = match &p.banner {
        Some(path) => base.child(
            img(path.clone())
                .size_full()
                .rounded(px(theme::RADIUS_SURFACE))
                .object_fit(ObjectFit::Cover),
        ),
        None => base,
    };
    base.child(pencil_overlay("profile-banner", false))
}

fn avatar(p: &profile::Profile, values: &Shared) -> impl IntoElement {
    let values = values.clone();
    // Borderless: the photo is cut to a circle and sits on the banner with nothing drawn around it.
    let base = div()
        .id("profile-avatar")
        .group("profile-avatar")
        .absolute()
        .left(px(20.0))
        .top(px(BANNER_HEIGHT - AVATAR / 2.0))
        .size(px(AVATAR))
        .rounded_full()
        .overflow_hidden()
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .reachable_framed()
        .on_click(move |_e, window, cx| pick(Kind::Avatar, &values, window, cx));
    let base = match &p.avatar {
        Some(path) => base.child(
            img(path.clone())
                .size_full()
                .rounded_full()
                .object_fit(ObjectFit::Cover),
        ),
        None => base
            .bg(color(theme::palette().accent))
            .text_size(theme::rem(34.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color(theme::palette().on_accent))
            .child(profile::initials(&p.name)),
    };
    base.child(pencil_overlay("profile-avatar", true))
}

/// The name being edited: its box, Save, Cancel and, when there are pictures, Remove pictures. `current` is the name as
/// it is now (passed in, so a test can give a fake one); `save` stores what was typed.
fn name_editor(
    values: &Shared,
    current: String,
    has_pictures: bool,
    save: impl Fn(&str) -> Result<(), String> + 'static,
    clear: impl Fn() -> Result<(), String> + 'static,
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
) -> impl IntoElement {
    let clear = Rc::new(clear);
    let shown = typed_or(values, NAME_KEY, &current);
    let problem = values
        .borrow()
        .key_drafts
        .get(ERROR_KEY)
        .cloned()
        .filter(|e| !e.is_empty());
    let input = keyed_input_with(
        NAME_KEY,
        values,
        shown,
        |v, x| {
            v.key_drafts.insert(NAME_KEY.to_owned(), x);
        },
        "Your name",
        window,
        cx,
    );
    let (save_values, cancel, clear_values) = (values.clone(), values.clone(), values.clone());
    let row = h_flex()
        .gap_2()
        .items_center()
        .child(
            div()
                .debug_selector(|| "profile-name-input".to_owned())
                .w_full()
                .child(input),
        )
        .child(
            div()
                .debug_selector(|| "profile-save".to_owned())
                .child(Button::new("profile-save").small().label("Save").on_click(
                    move |_e, window, cx| {
                        // What was typed (even if the box was cleared), else the name as it is now.
                        let text = typed_or(&save_values, NAME_KEY, &current);
                        save_values.borrow_mut().key_drafts.remove(ERROR_KEY);
                        match save(&text) {
                            Ok(()) => {
                                let mut v = save_values.borrow_mut();
                                v.key_drafts.remove(NAME_KEY);
                                v.key_drafts.remove(EDITING_KEY);
                            }
                            // The editor stays open with the text, and the reason is shown under the row.
                            Err(why) => {
                                save_values
                                    .borrow_mut()
                                    .key_drafts
                                    .insert(ERROR_KEY.to_owned(), why);
                            }
                        }
                        window.refresh();
                        cx.refresh_windows();
                    },
                )),
        )
        .child(
            Button::new("profile-cancel")
                .ghost()
                .small()
                .label("Cancel")
                .on_click(move |_e, window, cx| {
                    {
                        let mut v = cancel.borrow_mut();
                        v.key_drafts.remove(NAME_KEY);
                        v.key_drafts.remove(EDITING_KEY);
                        v.key_drafts.remove(ERROR_KEY);
                    }
                    window.refresh();
                    cx.refresh_windows();
                }),
        )
        .when(has_pictures, |row| {
            row.child(
                div()
                    .debug_selector(|| "profile-clear".to_owned())
                    .child(
                        Button::new("profile-clear")
                            .ghost()
                            .small()
                            .label("Remove pictures")
                            .on_click(move |_e, window, cx| {
                                let (values, clear) = (clear_values.clone(), clear.clone());
                                confirm(
                                    window,
                                    cx,
                                    "Remove your pictures?",
                                    "The photo and the banner go. Your name stays.",
                                    "Remove",
                                    true,
                                    move |window, cx| {
                                        remove_pictures(&values, &*clear, window, cx);
                                    },
                                );
                            }),
                    ),
            )
        });
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(row)
        .children(problem.map(|why| {
            div()
                .debug_selector(|| "profile-name-error".to_owned())
                .child(error_text(why))
        }))
}

/// Runs the removal the person confirmed. A failure is kept in the drafts so the page says why; success closes the
/// editor.
fn remove_pictures(
    values: &Shared,
    clear: &dyn Fn() -> Result<(), String>,
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
) {
    let result = clear();
    {
        let mut v = values.borrow_mut();
        match result {
            Ok(()) => {
                v.key_drafts.remove(PICTURE_ERROR_KEY);
                v.key_drafts.remove(EDITING_KEY);
            }
            Err(why) => {
                v.key_drafts.insert(PICTURE_ERROR_KEY.to_owned(), why);
            }
        }
    }
    window.refresh();
    cx.refresh_windows();
}

pub(super) fn item(values: &Shared) -> SettingItem {
    let values = values.clone();
    SettingItem::render(move |_options, window, cx| {
        let p = profile::current();
        let editing = values.borrow().key_drafts.contains_key(EDITING_KEY);
        let has_pictures = p.avatar.is_some() || p.banner.is_some();

        let name_row = if editing {
            name_editor(
                &values,
                profile::current().name,
                has_pictures,
                profile::set_name,
                profile::clear_pictures,
                window,
                cx,
            )
            .into_any_element()
        } else {
            let start = values.clone();
            h_flex()
                .gap(px(8.0))
                .items_center()
                .child(
                    div()
                        .text_size(theme::rem(theme::TEXT_TITLE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color(theme::palette().ink))
                        .child(p.name.clone()),
                )
                .child(
                    Button::new("profile-edit-name")
                        .ghost()
                        .small()
                        .icon(Icon::empty().path("icons/pencil.svg"))
                        .tooltip("Edit name")
                        .on_click(move |_e, window, cx| {
                            {
                                let mut v = start.borrow_mut();
                                v.key_drafts.remove(ERROR_KEY);
                                v.key_drafts.insert(EDITING_KEY.to_owned(), "1".to_owned());
                            }
                            window.refresh();
                            cx.refresh_windows();
                        }),
                )
                .into_any_element()
        };

        div()
            .relative()
            .w_full()
            .child(banner(&p, &values))
            .child(avatar(&p, &values))
            // The name sits to the right of the photo, under the banner.
            .child(
                div()
                    .pl(px(20.0 + AVATAR + 16.0))
                    .pt(px(12.0))
                    .child(name_row)
                    .children(
                        values
                            .borrow()
                            .key_drafts
                            .get(PICTURE_ERROR_KEY)
                            .cloned()
                            .map(error_text),
                    ),
            )
            .into_any_element()
    })
}

#[cfg(test)]
#[path = "account_profile_tests.rs"]
mod tests;
