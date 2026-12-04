//! Choosing the part of a picture to use as the photo or the banner. A dialog shows the picture with a frame of the
//! right shape (a circle for the photo, a wide strip for the banner); the frame is dragged to where it should be and
//! made smaller or larger with the zoom buttons or the mouse wheel. Saving cuts that part out, scales it to a sensible
//! size and stores it as the picture. The maths and the cutting are `vivianne_host::saved::picture`.

use std::path::PathBuf;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Entity, Hsla, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ObjectFit, Render, ScrollWheelEvent, Styled, Window, div, img, px,
};

use vivianne_ui_base::picture::{Frame, MAX_ZOOM, Shape, fit, frame, keep};
use vivianne_ui_base::profile::Kind;
use crate::theme::{self, color};

/// The preview area, in pixels.
const PREVIEW_W: f32 = 560.0;
const PREVIEW_H: f32 = 340.0;
const ZOOM_STEP: f32 = 1.2;

/// The state of the dialog.
pub struct CropView {
    kind: Kind,
    source: PathBuf,
    size: (f32, f32),
    shape: Shape,
    zoom: f32,
    /// The frame's centre, in the picture's pixels.
    center: (f32, f32),
    /// While the mouse is down on the frame: where it went down, and the centre then.
    drag: Option<((f32, f32), (f32, f32))>,
    error: Option<String>,
    saving: bool,
}

impl CropView {
    fn new(kind: Kind, source: PathBuf, size: (f32, f32)) -> Self {
        Self {
            kind,
            source,
            size,
            shape: Shape::of(kind),
            zoom: 1.0,
            center: (size.0 / 2.0, size.1 / 2.0),
            drag: None,
            error: None,
            saving: false,
        }
    }

    fn current(&self) -> Frame {
        frame(
            self.size,
            self.shape.aspect,
            self.zoom,
            self.center.0,
            self.center.1,
        )
    }

    fn zoom_by(&mut self, factor: f32, cx: &mut Context<Self>) {
        self.zoom = (self.zoom * factor).clamp(1.0, MAX_ZOOM);
        // Keep the frame inside the picture at its new size.
        let f = self.current();
        self.center = (f.x + f.w / 2.0, f.y + f.h / 2.0);
        cx.notify();
    }

    fn save(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        self.saving = true;
        self.error = None;
        let (source, f, kind) = (self.source.clone(), self.current(), self.kind);
        let view = cx.entity().downgrade();
        let dialog_window = window.window_handle();
        cx.notify();
        let work = async move {
            // Decoding and scaling a large picture is not quick, so it is not done on the window's thread.
            tokio::task::spawn_blocking(move || keep(kind, &source, f))
            .await
            .unwrap_or_else(|e| Err(e.to_string()))
        };
        crate::backend::run(cx, work, move |result, cx| {
            let result_ok = result.is_ok();
            view.update(cx, |this, cx| {
                this.saving = false;
                match &result {
                    Ok(()) => {}
                    Err(why) => this.error = Some(why.clone()),
                }
                cx.notify();
            })
            .ok();
            if result_ok {
                // Saved: the dialog closes and the page draws the new picture.
                let _ = dialog_window.update(cx, |_view, window, cx| window.close_dialog(cx));
            }
            cx.refresh_windows();
        });
    }
}

impl Render for CropView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (scale, (ox, oy)) = fit(self.size, (PREVIEW_W, PREVIEW_H));
        let f = self.current();
        // The frame in the preview's own pixels.
        let (fx, fy, fw, fh) = (ox + f.x * scale, oy + f.y * scale, f.w * scale, f.h * scale);
        let dim = Hsla {
            h: 0.0,
            s: 0.0,
            l: 0.0,
            a: 0.62,
        };
        let shade = move |x: f32, y: f32, w: f32, h: f32| {
            div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(w.max(0.0)))
                .h(px(h.max(0.0)))
                .bg(dim)
        };
        let round = self.shape.round;
        let frame_edge = div()
            .absolute()
            .left(px(fx))
            .top(px(fy))
            .w(px(fw))
            .h(px(fh))
            .border_2()
            .border_color(color(theme::palette().ink))
            .cursor_move()
            .when(round, gpui_kit::Styled::rounded_full);
        // A circle is shown by its outline; what is outside the square is dimmed, and the corners of the square
        // inside the circle are left as they are (the saved picture is square, and drawn round).
        let canvas = div()
            .relative()
            .w(px(PREVIEW_W))
            .h(px(PREVIEW_H))
            .overflow_hidden()
            .bg(color(theme::palette().recess))
            .rounded(px(theme::RADIUS_SURFACE))
            .child(
                img(self.source.clone())
                    .absolute()
                    .left(px(ox))
                    .top(px(oy))
                    .w(px(self.size.0 * scale))
                    .h(px(self.size.1 * scale))
                    .object_fit(ObjectFit::Fill),
            )
            .child(shade(0.0, 0.0, PREVIEW_W, fy))
            .child(shade(0.0, fy + fh, PREVIEW_W, PREVIEW_H - fy - fh))
            .child(shade(0.0, fy, fx, fh))
            .child(shade(fx + fw, fy, PREVIEW_W - fx - fw, fh))
            .child(frame_edge)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, _w, cx| {
                    this.drag = Some((
                        (f32::from(e.position.x), f32::from(e.position.y)),
                        this.center,
                    ));
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _w, cx| {
                let Some((start, from)) = this.drag else {
                    return;
                };
                if e.pressed_button != Some(MouseButton::Left) {
                    this.drag = None;
                    return;
                }
                // Mouse movement in the preview is movement in the picture, scaled back up.
                let (dx, dy) = (
                    (f32::from(e.position.x) - start.0) / scale,
                    (f32::from(e.position.y) - start.1) / scale,
                );
                let moved = frame(
                    this.size,
                    this.shape.aspect,
                    this.zoom,
                    from.0 - dx,
                    from.1 - dy,
                );
                this.center = (moved.x + moved.w / 2.0, moved.y + moved.h / 2.0);
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _e: &MouseUpEvent, _w, cx| {
                    this.drag = None;
                    cx.notify();
                }),
            )
            .on_scroll_wheel(cx.listener(|this, e: &ScrollWheelEvent, _w, cx| {
                let dy = f32::from(e.delta.pixel_delta(px(16.0)).y);
                if dy != 0.0 {
                    this.zoom_by(if dy < 0.0 { ZOOM_STEP } else { 1.0 / ZOOM_STEP }, cx);
                }
            }));

        let zoom_text = format!("{:.1}×", self.zoom);
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(canvas)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                Button::new("crop-out")
                                    .outline()
                                    .small()
                                    .label("−")
                                    .on_click(cx.listener(|this, _e, _w, cx| {
                                        this.zoom_by(1.0 / ZOOM_STEP, cx)
                                    })),
                            )
                            .child(
                                div()
                                    .w(px(44.0))
                                    .text_center()
                                    .text_size(theme::rem(theme::TEXT_SM))
                                    .text_color(color(theme::palette().ink_muted))
                                    .child(zoom_text),
                            )
                            .child(
                                Button::new("crop-in")
                                    .outline()
                                    .small()
                                    .label("+")
                                    .on_click(
                                        cx.listener(|this, _e, _w, cx| this.zoom_by(ZOOM_STEP, cx)),
                                    ),
                            )
                            .child(
                                div()
                                    .pl(px(8.0))
                                    .text_size(theme::rem(theme::TEXT_SM))
                                    .text_color(color(theme::palette().ink_muted))
                                    .child("Drag the frame, scroll to zoom"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(
                                Button::new("crop-cancel")
                                    .ghost()
                                    .small()
                                    .label("Cancel")
                                    .on_click(|_e, window, cx| window.close_dialog(cx)),
                            )
                            .child(
                                Button::new("crop-save")
                                    .primary()
                                    .small()
                                    .label(if self.saving { "Saving…" } else { "Use this" })
                                    .on_click(
                                        cx.listener(|this, _e, window, cx| this.save(window, cx)),
                                    ),
                            ),
                    ),
            )
            .children(self.error.clone().map(|e| {
                div()
                    .text_size(theme::rem(theme::TEXT_SM))
                    .text_color(color(theme::palette().danger))
                    .child(e)
            }))
    }
}

/// Opens the crop dialog for a picture. The picture's size is read first; one that cannot be read says so in a log
/// line and nothing opens.
pub fn open(kind: Kind, source: PathBuf, window: &mut Window, cx: &mut gpui_kit::App) {
    let Ok((w, h)) = image::image_dimensions(&source) else {
        vivianne_core::debuglog::log(
            "app",
            format!("{} is not a picture this app can read", source.display()),
        );
        return;
    };
    let entity: Entity<CropView> = cx.new(|_| CropView::new(kind, source, (w as f32, h as f32)));
    let title = if kind == Kind::Avatar {
        "Crop your photo"
    } else {
        "Crop your banner"
    };
    window.open_dialog(cx, move |dialog, _window, _cx| {
        dialog
            .title(title)
            .w(px(PREVIEW_W + 48.0))
            .child(entity.clone())
    });
}
