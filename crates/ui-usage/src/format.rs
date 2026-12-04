//! How the Usage page says numbers, days and names.

use vivianne_ui_base::dates;

use crate::report::Sum;

pub const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// 12.4M, 340.0K, 512.
#[must_use]
pub fn compact(n: u64) -> String {
    if n >= 1_000_000_000 {
        format!("{:.1}B", n as f64 / 1e9)
    } else if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1e6)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1e3)
    } else {
        n.to_string()
    }
}

/// 1,234,567.
#[must_use]
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let len = digits.len();
    let mut out = String::with_capacity(len + len / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `$9.13`, with a third decimal under a dime.
#[must_use]
pub fn money(c: f64) -> String {
    if c > 0.0 && c < 0.1 {
        format!("${c:.3}")
    } else {
        format!("${c:.2}")
    }
}

/// The cost of a sum: `≈` when some of it is worked out from list prices, `+` when some requests have no price,
/// and "unpriced" rather than $0 when none has.
#[must_use]
pub fn cost(sum: &Sum) -> String {
    match sum.cost {
        _ if sum.requests == 0 => "—".to_owned(),
        None => "unpriced".to_owned(),
        Some(c) => format!(
            "{}{}{}",
            if sum.estimated { "≈" } else { "" },
            money(c),
            if sum.unpriced { "+" } else { "" }
        ),
    }
}

/// "3 Dec" for `2026-12-03`; anything else as it is.
#[must_use]
pub fn day(date: &str) -> String {
    dates::epoch_day(date).map_or_else(
        || date.to_owned(),
        |n| {
            let (_, month, day) = dates::civil(n);
            format!("{day} {}", MONTH_NAMES[month as usize - 1])
        },
    )
}

/// "just now", "5m ago", "3h ago", "2d ago".
#[must_use]
pub fn ago(then: u64, now: u64) -> String {
    match now.saturating_sub(then) {
        0..60 => "just now".to_owned(),
        s @ 60..3_600 => format!("{}m ago", s / 60),
        s @ 3_600..86_400 => format!("{}h ago", s / 3_600),
        s => format!("{}d ago", s / 86_400),
    }
}

/// A name for an agent id: the well-known ones by their product name, others made readable.
#[must_use]
pub fn agent_name(id: &str) -> String {
    match id {
        "claude-acp" | "claude" | "claude-code" => "Claude Code".to_owned(),
        "codex-acp" | "codex" => "Codex".to_owned(),
        "gemini" | "gemini-cli" => "Gemini CLI".to_owned(),
        "opencode" => "OpenCode".to_owned(),
        other => {
            let base = other.strip_suffix("-acp").unwrap_or(other);
            let words: Vec<String> = base
                .split(['-', '_'])
                .filter_map(|word| {
                    let mut letters = word.chars();
                    letters
                        .next()
                        .map(|first| first.to_uppercase().collect::<String>() + letters.as_str())
                })
                .collect();
            if words.is_empty() {
                other.to_owned()
            } else {
                words.join(" ")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cost_says_whether_it_is_estimated_partial_or_unknown() {
        let sum = |cost, estimated, unpriced| Sum {
            requests: 1,
            cost,
            estimated,
            unpriced,
            ..Sum::default()
        };
        assert_eq!(cost(&sum(Some(1.5), false, false)), "$1.50");
        assert_eq!(cost(&sum(Some(0.012), true, true)), "≈$0.012+");
        assert_eq!(cost(&sum(None, false, true)), "unpriced");
        assert_eq!(cost(&Sum::default()), "—");
    }

    #[test]
    fn numbers_days_and_ages_read_plainly() {
        assert_eq!(compact(512), "512");
        assert_eq!(compact(167_097), "167.1K");
        assert_eq!(compact(12_400_000), "12.4M");
        assert_eq!(thousands(1_234_567), "1,234,567");
        assert_eq!(day("2026-12-03"), "3 Dec");
        assert_eq!(ago(100, 130), "just now");
        assert_eq!(ago(0, 7_200), "2h ago");
        assert_eq!(ago(0, 200_000), "2d ago");
    }

    #[test]
    fn agent_names_are_the_products_name_or_a_readable_version_of_the_id() {
        assert_eq!(agent_name("claude-acp"), "Claude Code");
        assert_eq!(agent_name("codex-acp"), "Codex");
        assert_eq!(agent_name("my-cool-agent-acp"), "My Cool Agent");
        assert_eq!(agent_name("x"), "X");
    }
}
