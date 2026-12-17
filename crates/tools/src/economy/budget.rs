//! One byte budget shared by several results.

/// How many bytes each of `sizes` may keep out of `total`: one that fits keeps all of it, and the rest share what is
/// left evenly (water-filling). The shares never add up to more than `total`.
#[must_use]
pub fn water_fill(sizes: &[usize], total: usize) -> Vec<usize> {
    let mut shares = vec![0usize; sizes.len()];
    let mut open: Vec<usize> = (0..sizes.len()).collect();
    let mut left = total;
    loop {
        if open.is_empty() {
            break;
        }
        let fair = left / open.len();
        let (fit, over): (Vec<usize>, Vec<usize>) = open.iter().partition(|&&i| sizes[i] <= fair);
        if fit.is_empty() {
            for &i in &over {
                shares[i] = fair;
            }
            break;
        }
        for &i in &fit {
            shares[i] = sizes[i];
            left -= sizes[i];
        }
        open = over;
    }
    shares
}

/// `text` cut to at most `max` bytes at a character boundary, with `…` to say so.
#[must_use]
pub fn clip(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let mut end = max.saturating_sub(3);
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_results_stay_whole_and_long_ones_share_the_rest() {
        assert_eq!(water_fill(&[100, 5000, 5000], 3100), vec![100, 1500, 1500]);
        assert_eq!(water_fill(&[10, 20], 1000), vec![10, 20]);
        assert_eq!(water_fill(&[], 10), Vec::<usize>::new());
    }

    #[test]
    fn shares_never_exceed_the_total() {
        for total in [0, 1, 7, 100, 999] {
            let shares = water_fill(&[400, 90, 3000, 12], total);
            assert!(shares.iter().sum::<usize>() <= total, "{total}: {shares:?}");
        }
    }

    #[test]
    fn clip_keeps_characters_whole() {
        assert_eq!(clip("héllo wörld", 6), "hé…");
        assert_eq!(clip("short", 10), "short");
    }
}
