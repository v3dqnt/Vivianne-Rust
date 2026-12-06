//! Choosing the part of a picture to use as the photo or the banner: the frame, how it is drawn in a preview, and
//! cutting it out. Plain maths, tested without a window.

use std::path::Path;

use serde::Serialize;

use super::profile::{self, Kind};

pub const MAX_ZOOM: f32 = 8.0;

/// The shape and the size the saved picture gets.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shape {
    /// Width over height of the frame.
    pub aspect: f32,
    /// The saved picture's width in pixels.
    pub out_width: u32,
    pub round: bool,
}

impl Shape {
    #[must_use]
    pub fn of(kind: Kind) -> Self {
        match kind {
            Kind::Avatar => Self {
                aspect: 1.0,
                out_width: 512,
                round: true,
            },
            // The banner is drawn about six times as wide as it is high.
            Kind::Banner => Self {
                aspect: 6.4,
                out_width: 1920,
                round: false,
            },
        }
    }
}

/// A rectangle in the picture's own pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// The frame for a picture of `size`, of the given `aspect`, `zoom` times smaller than the biggest that fits,
/// centred on `(cx, cy)` as far as the picture allows (it never leaves the picture).
#[must_use]
pub fn frame(size: (f32, f32), aspect: f32, zoom: f32, cx: f32, cy: f32) -> Frame {
    let (iw, ih) = size;
    let (mut w, mut h) = if iw / ih > aspect {
        (ih * aspect, ih)
    } else {
        (iw, iw / aspect)
    };
    let zoom = zoom.clamp(1.0, MAX_ZOOM);
    w /= zoom;
    h /= zoom;
    Frame {
        x: (cx - w / 2.0).clamp(0.0, (iw - w).max(0.0)),
        y: (cy - h / 2.0).clamp(0.0, (ih - h).max(0.0)),
        w,
        h,
    }
}

/// How the picture is drawn in the preview: the scale, and where its top-left corner sits.
#[must_use]
pub fn fit(size: (f32, f32), area: (f32, f32)) -> (f32, (f32, f32)) {
    let scale = (area.0 / size.0).min(area.1 / size.1);
    (
        scale,
        (
            (area.0 - size.0 * scale) / 2.0,
            (area.1 - size.1 * scale) / 2.0,
        ),
    )
}

/// Cuts `frame` out of the picture at `source`, scales it to `shape`, and writes it as a PNG to `dest`.
pub fn cut(source: &Path, frame: Frame, shape: Shape, dest: &Path) -> Result<(), String> {
    let picture =
        image::open(source).map_err(|e| format!("That picture could not be read: {e}"))?;
    let crop_w = (frame.w.round() as u32).max(1);
    let crop_h = (frame.h.round() as u32).max(1);
    let cropped = image::imageops::crop_imm(
        &picture,
        frame.x.round() as u32,
        frame.y.round() as u32,
        crop_w,
        crop_h,
    )
    .to_image();
    let out_h = ((shape.out_width as f32 / shape.aspect).round() as u32).max(1);
    // Never made bigger than it was: a small picture stays sharp instead of blurred up.
    let (out_w, out_h) = if crop_w < shape.out_width {
        (
            crop_w,
            ((crop_w as f32 / shape.aspect).round() as u32).max(1),
        )
    } else {
        (shape.out_width, out_h)
    };
    let scaled = image::imageops::resize(
        &cropped,
        out_w,
        out_h,
        image::imageops::FilterType::Lanczos3,
    );
    scaled
        .save_with_format(dest, image::ImageFormat::Png)
        .map_err(|e| e.to_string())
}

/// A picture's size, once it is one that can be used.
///
/// # Errors
/// Not a picture of a kind that is taken, too large, or one that cannot be read.
pub fn size(source: &Path) -> Result<(u32, u32), String> {
    profile::check_image(source)?;
    image::image_dimensions(source).map_err(|why| format!("That picture could not be read: {why}"))
}

/// Cuts `frame` out of the picture at `source` and keeps it as the photo or the banner. Decoding and scaling a large
/// picture is not quick: not for a drawing thread.
///
/// # Errors
/// A picture that cannot be read or saved.
pub fn keep(kind: Kind, source: &Path, frame: Frame) -> Result<(), String> {
    let temp = std::env::temp_dir().join(format!("viv-crop-{}.png", uuid::Uuid::new_v4()));
    let result =
        cut(source, frame, Shape::of(kind), &temp).and_then(|()| profile::set_image(kind, &temp));
    // The temporary file is ours; the profile has its own copy.
    let _ = std::fs::remove_file(&temp);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_biggest_frame_fits_the_picture_and_zoom_makes_it_smaller() {
        let wide = frame((2000.0, 1000.0), 1.0, 1.0, 1000.0, 500.0);
        assert_eq!(
            (wide.w, wide.h),
            (1000.0, 1000.0),
            "a square frame is as tall as a wide picture"
        );
        let tall = frame((1000.0, 2000.0), 1.0, 1.0, 500.0, 1000.0);
        assert_eq!((tall.w, tall.h), (1000.0, 1000.0));
        let strip = frame((2000.0, 1000.0), 6.4, 1.0, 1000.0, 500.0);
        assert_eq!(
            (strip.w, strip.h),
            (2000.0, 312.5),
            "a banner frame is as wide as the picture"
        );
        let zoomed = frame((2000.0, 1000.0), 1.0, 2.0, 1000.0, 500.0);
        assert_eq!((zoomed.w, zoomed.h), (500.0, 500.0));
        // Zoom is bounded.
        assert_eq!(
            frame((2000.0, 1000.0), 1.0, 100.0, 0.0, 0.0).w,
            1000.0 / MAX_ZOOM
        );
    }

    #[test]
    fn the_frame_never_leaves_the_picture() {
        let f = frame((2000.0, 1000.0), 1.0, 2.0, -5000.0, 9000.0);
        assert!(
            f.x >= 0.0 && f.y >= 0.0 && f.x + f.w <= 2000.0 && f.y + f.h <= 1000.0,
            "{f:?}"
        );
        let g = frame((2000.0, 1000.0), 1.0, 2.0, 9000.0, -9000.0);
        assert_eq!((g.x + g.w, g.y), (2000.0, 0.0));
    }

    #[test]
    fn the_picture_is_fitted_and_centred_in_the_preview() {
        let (scale, (x, y)) = fit((2000.0, 1000.0), (560.0, 340.0));
        assert_eq!(scale, 0.28);
        assert_eq!((x, y), (0.0, 30.0));
    }

    #[test]
    fn cutting_makes_a_picture_of_the_frames_shape_and_never_blows_a_small_one_up() {
        let dir = std::env::temp_dir().join(format!("viv-crop-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("creates");
        let source = dir.join("in.png");
        image::RgbaImage::from_pixel(300, 200, image::Rgba([200, 30, 30, 255]))
            .save(&source)
            .expect("writes");
        let dest = dir.join("out.png");
        cut(
            &source,
            Frame {
                x: 50.0,
                y: 0.0,
                w: 200.0,
                h: 200.0,
            },
            Shape::of(Kind::Avatar),
            &dest,
        )
        .expect("cuts");
        let out = image::open(&dest).expect("reads");
        assert_eq!(
            (out.width(), out.height()),
            (200, 200),
            "a small crop keeps its own size"
        );
        assert!(
            cut(
                &dir.join("missing.png"),
                Frame {
                    x: 0.0,
                    y: 0.0,
                    w: 1.0,
                    h: 1.0
                },
                Shape::of(Kind::Avatar),
                &dest
            )
            .is_err()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
