//! How long a discussion with the advisor may go on. Pure: what was asked so far and the newest verdict in, what
//! happens next out.

use super::reply::{Call, Verdict};

/// Most times the advisor may ask for more facts about one question.
pub const MAX_ROUNDS: usize = 4;

/// What the loop does after a verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The advisor wants these found out; the agent gathers them and consults again.
    Ask(Vec<String>),
    /// The advisor has spoken: approve or revise.
    Done(Verdict),
    /// It kept asking and nothing moved. These needs are still open.
    GiveUp(Vec<String>),
}

fn same(a: &[String], b: &[String]) -> bool {
    let norm = |v: &[String]| {
        let mut v: Vec<String> = v.iter().map(|s| s.trim().to_lowercase()).collect();
        v.sort();
        v
    };
    norm(a) == norm(b)
}

/// `earlier` is the needs of every earlier round of this question, oldest first.
#[must_use]
pub fn next(earlier: &[Vec<String>], latest: Verdict) -> Step {
    if latest.call != Call::NeedFacts {
        return Step::Done(latest);
    }
    // Asking for the same things twice running is no progress, and the fourth ask is the last.
    if earlier.last().is_some_and(|prev| same(prev, &latest.needs))
        || earlier.len() + 1 >= MAX_ROUNDS
    {
        return Step::GiveUp(latest.needs);
    }
    Step::Ask(latest.needs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn need(what: &str) -> Verdict {
        Verdict {
            call: Call::NeedFacts,
            points: Vec::new(),
            needs: vec![what.to_owned()],
        }
    }

    #[test]
    fn a_decision_ends_the_discussion() {
        let v = Verdict {
            call: Call::Revise,
            points: vec!["p".into()],
            needs: Vec::new(),
        };
        assert_eq!(next(&[vec!["a".into()]], v.clone()), Step::Done(v));
    }

    #[test]
    fn new_needs_are_asked_for_up_to_the_fourth_round() {
        let mut earlier: Vec<Vec<String>> = Vec::new();
        for n in 1..MAX_ROUNDS {
            let latest = need(&format!("fact {n}"));
            assert_eq!(
                next(&earlier, latest.clone()),
                Step::Ask(latest.needs.clone())
            );
            earlier.push(latest.needs);
        }
        assert_eq!(
            next(&earlier, need("fact 4")),
            Step::GiveUp(vec!["fact 4".into()])
        );
    }

    #[test]
    fn the_same_needs_twice_running_is_no_progress_whatever_the_case_or_order() {
        let earlier = vec![vec!["B".to_owned(), "a".to_owned()]];
        let latest = Verdict {
            call: Call::NeedFacts,
            points: Vec::new(),
            needs: vec![" A ".into(), "b".into()],
        };
        assert!(matches!(next(&earlier, latest), Step::GiveUp(_)));
    }
}
