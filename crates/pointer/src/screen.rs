//! The 0 to 1000 grid onto the screen's own pixels.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// The pixel for a grid point: the far edge lands on the last pixel, never off the screen.
#[must_use]
pub fn to_pixel(bounds: Bounds, x: f64, y: f64) -> (i32, i32) {
    let along = |origin: i32, size: i32, grid: f64| {
        if size <= 0 {
            return origin;
        }
        let size = f64::from(size);
        let at = (grid.clamp(0.0, 1000.0) * size / 1000.0)
            .round()
            .min(size - 1.0);
        #[allow(clippy::cast_possible_truncation)]
        let offset = at as i32;
        origin + offset
    };
    (
        along(bounds.x, bounds.width, x),
        along(bounds.y, bounds.height, y),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL: Bounds = Bounds {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };

    #[test]
    fn the_grid_spreads_over_the_screen() {
        assert_eq!(to_pixel(FULL, 500.0, 500.0), (960, 540));
        assert_eq!(to_pixel(FULL, 0.0, 0.0), (0, 0));
        assert_eq!(to_pixel(FULL, 250.0, 750.0), (480, 810));
    }

    #[test]
    fn the_far_edge_is_the_last_pixel() {
        assert_eq!(to_pixel(FULL, 1000.0, 1000.0), (1919, 1079));
        assert_eq!(
            to_pixel(FULL, 5000.0, -5.0),
            (1919, 0),
            "out of range is clamped, never off screen"
        );
    }

    #[test]
    fn a_screen_not_at_the_origin_is_offset() {
        let second = Bounds {
            x: 1920,
            y: -200,
            width: 1000,
            height: 500,
        };
        assert_eq!(to_pixel(second, 0.0, 0.0), (1920, -200));
        assert_eq!(to_pixel(second, 1000.0, 1000.0), (2919, 299));
    }

    #[test]
    fn a_screen_with_no_size_is_its_corner() {
        assert_eq!(
            to_pixel(
                Bounds {
                    x: 7,
                    y: 9,
                    width: 0,
                    height: 0
                },
                500.0,
                500.0
            ),
            (7, 9)
        );
    }
}
