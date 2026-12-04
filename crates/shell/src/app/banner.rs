//! The banner at the top of the sidebar: the picture chosen for this workspace, or two colours made from its name,
//! with the collapse button above and the workspace's name, search and new chat along the bottom.

use std::path::{Path, PathBuf};

use gpui_kit::component::button::{ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Div, MouseButton, ObjectFit, PathPromptOptions, PromptLevel, Window,
    WindowControlArea, div, hsla, img, linear_color_stop, linear_gradient, px,
};

use super::AppView;
use super::sidebar::{collapse_button, project_name};
use super::switcher;
use crate::theme;

pub const HEIGHT: f32 = 132.0;
/// The room macOS's window buttons take at the top left.
const MAC_BUTTONS: f32 = if cfg!(target_os = "macos") { 72.0 } else { 0.0 };
pub use vivianne_host::app::banner::{hue, is_picture, saved};

/// Dark enough under white text, whatever the picture.
fn shade(alpha: f32) -> gpui_kit::Hsla {
    hsla(0.0, 0.0, 0.0, alpha)
}

/// Words and icons on the banner are light in either mode: what is behind them is always dark.
fn light(alpha: f32) -> gpui_kit::Hsla {
    hsla(0.0, 0.0, 1.0, alpha)
}

/// A button that sits on the banner.
pub(super) fn on_banner(cx: &App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .foreground(light(0.95))
        .hover(shade(0.35))
        .active(shade(0.5))
}

pub(super) fn chevron() -> gpui_kit::Hsla {
    light(0.7)
}

fn backdrop(app: &AppView) -> Div {
    let full = div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .overflow_hidden();
    if let Some(picture) = &app.banner {
        return full.child(
            img(picture.clone())
                .size_full()
                .object_fit(ObjectFit::Cover),
        );
    }
    let hue = hue(&project_name(&app.workspace));
    full.bg(linear_gradient(
        135.0,
        linear_color_stop(hsla(hue, 0.45, 0.36, 1.0), 0.0),
        linear_color_stop(hsla((hue + 0.14).fract(), 0.45, 0.16, 1.0), 1.0),
    ))
}

pub fn render(app: &AppView, cx: &mut Context<AppView>) -> impl IntoElement {
    let variant = on_banner(cx);
    div()
        .relative()
        .h(px(HEIGHT))
        .w_full()
        .flex_none()
        .flex()
        .flex_col()
        .justify_between()
        .child(backdrop(app))
        // The top drags the window: there is no header bar above it.
        .child(
            div()
                .relative()
                .h(px(34.0))
                .flex()
                .items_center()
                .pt(px(4.0))
                .px(px(10.0))
                .child(
                    div()
                        .ml(px(MAC_BUTTONS))
                        .rounded(px(theme::RADIUS_CONTROL))
                        .bg(shade(0.45))
                        .child(collapse_button(cx).custom(variant)),
                )
                .child(
                    div()
                        .flex_1()
                        .h_full()
                        .window_control_area(WindowControlArea::Drag)
                        .on_mouse_down(MouseButton::Left, |_, window, _| {
                            window.start_window_move()
                        }),
                ),
        )
        .child(
            div()
                .relative()
                .px(px(10.0))
                .pt(px(24.0))
                .pb(px(10.0))
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(shade(0.0), 0.0),
                    linear_color_stop(shade(0.75), 1.0),
                ))
                .child(switcher::render(app, cx)),
        )
}

impl AppView {
    /// Asks for a picture and keeps its path for this workspace. The file stays where it is.
    pub(super) fn choose_banner(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = self.workspace.clone();
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Use as banner".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = chosen.await else {
                return;
            };
            let Some(picture) = paths.into_iter().next() else {
                return;
            };
            this.update_in(cx, |app, window, cx| {
                if is_picture(&picture) {
                    app.keep_banner(&workspace, Some(&picture), cx);
                } else {
                    // Nothing waits for the answer: there is only OK.
                    drop(window.prompt(
                        PromptLevel::Info,
                        "That isn't a picture",
                        Some(vivianne_host::app::banner::NOT_A_PICTURE),
                        &["OK"],
                        cx,
                    ));
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn keep_banner(
        &mut self,
        workspace: &Path,
        picture: Option<&Path>,
        cx: &mut Context<Self>,
    ) {
        let picture = picture.map(|p| p.display().to_string());
        crate::ui_state::save_banner(&workspace.display().to_string(), picture.as_deref());
        self.banner = saved(&self.workspace);
        cx.notify();
    }
}
