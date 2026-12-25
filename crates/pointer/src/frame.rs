//! Did the screen change? Two small captures (BGRA, four bytes a pixel) compared the way Opensky does: a pixel counts
//! when its colour moved by more than 84 in total, and it takes more than a third of a percent of them (at most 320)
//! to call the picture different, so a blinking cursor or a clock does not.

pub const PIXEL_JUMP: u32 = 84;

/// How many pixels may differ before the pictures count as different.
#[must_use]
pub fn allowed(pixels: usize) -> usize {
    (pixels.saturating_mul(3).div_ceil(1000)).min(320)
}

#[must_use]
pub fn differs(before: &[u8], after: &[u8]) -> bool {
    if before.len() != after.len() {
        return true;
    }
    let moved = before
        .chunks_exact(4)
        .zip(after.chunks_exact(4))
        .filter(|(a, b)| {
            a.iter()
                .take(3)
                .zip(b.iter())
                .map(|(x, y)| u32::from(x.abs_diff(*y)))
                .sum::<u32>()
                > PIXEL_JUMP
        })
        .count();
    moved > allowed(before.len() / 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(pixels: usize, value: u8) -> Vec<u8> {
        vec![value; pixels * 4]
    }

    fn recolour(mut frame: Vec<u8>, count: usize, value: u8) -> Vec<u8> {
        for pixel in 0..count {
            frame[pixel * 4..pixel * 4 + 3].fill(value);
        }
        frame
    }

    #[test]
    fn the_allowance_is_a_third_of_a_percent_up_to_320() {
        assert_eq!(allowed(5_184), 16);
        assert_eq!(allowed(1_000), 3);
        assert_eq!(allowed(1_000_000), 320);
        assert_eq!(allowed(0), 0);
    }

    #[test]
    fn the_same_picture_is_not_different() {
        assert!(!differs(&picture(5_184, 10), &picture(5_184, 10)));
    }

    #[test]
    fn a_few_pixels_moving_is_a_cursor_not_a_change() {
        let before = picture(5_184, 0);
        assert!(!differs(&before, &recolour(before.clone(), 16, 255)));
        assert!(differs(&before, &recolour(before.clone(), 17, 255)));
    }

    #[test]
    fn a_small_colour_shift_does_not_count() {
        let before = picture(5_184, 100);
        let slightly = recolour(before.clone(), 5_184, 110);
        assert!(!differs(&before, &slightly), "30 in total is under 84");
        assert!(
            differs(&before, &recolour(before.clone(), 5_184, 130)),
            "90 in total is over 84"
        );
    }

    #[test]
    fn pictures_of_different_sizes_or_empty_ones_are_different_unless_both_empty() {
        assert!(differs(&picture(10, 0), &picture(20, 0)));
        assert!(!differs(&[], &[]));
    }
}
