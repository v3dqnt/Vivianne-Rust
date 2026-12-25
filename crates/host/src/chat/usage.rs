//! The "this thread" line in the chat's status row: what the thread has used so far.

use vivianne_ai::inference::usage_store::DayUsage;

/// "this thread: 12.0K in · 400 out · 80.0K from cache · $0.030 · cache saved $0.210", or `None` before the
/// thread has used anything. A cost that is not known says so: it is never shown as $0. A coding agent's cost is
/// what the API would charge, not what a plan is billed.
pub fn line(usage: &DayUsage, agent: bool) -> Option<String> {
    if usage.requests == 0 {
        return None;
    }
    let cost = match (usage.has_unknown_cost, usage.cost > 0.0) {
        (false, _) => money(usage.cost),
        (true, true) => format!("{}+ (some calls unpriced)", money(usage.cost)),
        (true, false) => "cost unknown".to_owned(),
    };
    let mut parts = vec![
        format!("{} in", tokens(usage.input)),
        format!("{} out", tokens(usage.output)),
    ];
    if usage.cache_read > 0 {
        parts.push(format!("{} from cache", tokens(usage.cache_read)));
    }
    if usage.cache_write > 0 {
        parts.push(format!("{} cached", tokens(usage.cache_write)));
    }
    parts.push(if agent && usage.cost > 0.0 {
        format!("{cost} at API prices")
    } else {
        cost
    });
    if usage.saved >= 0.001 {
        parts.push(format!("cache saved {}", money(usage.saved)));
    }
    Some(format!("this thread: {}", parts.join(" · ")))
}

/// "context 45.0K of 200.0K (22%)", as a coding agent reports it: only it knows what it holds.
pub fn context(used: u64, size: u64) -> String {
    let share = used.min(size) * 100 / size.max(1);
    format!("context {} of {} ({share}%)", tokens(used), tokens(size))
}

fn tokens(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1e6)
    } else if n >= 1_000 {
        format!("{:.1}K", n as f64 / 1e3)
    } else {
        n.to_string()
    }
}

fn money(c: f64) -> String {
    if c < 0.1 {
        format!("${c:.3}")
    } else {
        format!("${c:.2}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usage(cost: f64, unknown: bool, requests: u32) -> DayUsage {
        DayUsage {
            input: 12_000,
            output: 400,
            cost,
            requests,
            has_unknown_cost: unknown,
            ..DayUsage::default()
        }
    }

    #[test]
    fn how_full_an_agents_context_is_reads_as_a_share() {
        assert_eq!(context(45_000, 200_000), "context 45.0K of 200.0K (22%)");
        assert_eq!(context(300, 200), "context 300 of 200 (100%)");
    }

    #[test]
    fn nothing_is_shown_before_the_first_call() {
        assert_eq!(line(&usage(0.0, false, 0), false), None);
    }

    #[test]
    fn a_known_cost_is_shown_and_an_unknown_one_says_so_never_zero() {
        assert_eq!(
            line(&usage(0.034, false, 1), false).as_deref(),
            Some("this thread: 12.0K in · 400 out · $0.034")
        );
        assert_eq!(
            line(&usage(0.0, true, 1), false).as_deref(),
            Some("this thread: 12.0K in · 400 out · cost unknown")
        );
        assert!(line(&usage(0.5, true, 2), false).is_some_and(|l| l.contains("$0.50+")));
        let cached = DayUsage {
            cache_read: 80_000,
            cache_write: 2_000,
            saved: 0.21,
            ..usage(0.034, false, 1)
        };
        assert_eq!(
            line(&cached, true).as_deref(),
            Some(
                "this thread: 12.0K in · 400 out · 80.0K from cache · 2.0K cached · $0.034 at API prices · cache saved $0.21"
            )
        );
    }
}
