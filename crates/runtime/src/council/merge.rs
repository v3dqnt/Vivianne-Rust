//! Several reviewers, one answer. Pure: each member's verdict in, one verdict out, with a dissenter's points kept and
//! named so the person sees where the members differ.

use crate::advisor::reply::{Call, MAX_POINTS, Verdict};

/// Fewest members that must answer for a council's word to count; with fewer the council is as good as down.
pub const MIN_ANSWERING: usize = 2;

/// Tags a member's points with who said them.
fn tagged(label: &str, points: &[String]) -> Vec<String> {
    points.iter().map(|p| format!("[{label}] {p}")).collect()
}

/// What the council decided, from `(member, verdict)` pairs of those that answered.
///
/// A strict majority of those who answered decides: more than half approve is an approve, with every dissenter's
/// points kept; otherwise any `revise` makes it a revise with all points; otherwise it asks for the facts any
/// member wanted. A tie is never an approve.
#[must_use]
pub fn merge(voices: &[(String, Verdict)]) -> Verdict {
    let count = |call| voices.iter().filter(|(_, v)| v.call == call).count();
    let approving = count(Call::Approve);
    let points: Vec<String> = voices
        .iter()
        .filter(|(_, v)| v.call != Call::Approve || !v.points.is_empty())
        .flat_map(|(who, v)| tagged(who, &v.points))
        .collect();
    let dissent: Vec<String> = voices
        .iter()
        .filter(|(_, v)| v.call != Call::Approve)
        .flat_map(|(who, v)| tagged(who, &v.points))
        .collect();
    if approving * 2 > voices.len() {
        return Verdict {
            call: Call::Approve,
            points: dissent,
            needs: Vec::new(),
        };
    }
    if count(Call::Revise) > 0 {
        return Verdict {
            call: Call::Revise,
            points: capped(points),
            needs: Vec::new(),
        };
    }
    let mut needs: Vec<String> = Vec::new();
    for need in voices.iter().flat_map(|(_, v)| &v.needs) {
        if !needs.iter().any(|n| n.eq_ignore_ascii_case(need)) {
            needs.push(need.clone());
        }
    }
    Verdict {
        call: Call::NeedFacts,
        points: capped(points),
        needs,
    }
}

fn capped(mut points: Vec<String>) -> Vec<String> {
    points.truncate(MAX_POINTS * 2);
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(call: Call, points: &[&str], needs: &[&str]) -> Verdict {
        Verdict {
            call,
            points: points.iter().map(|s| (*s).to_owned()).collect(),
            needs: needs.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    fn voices(list: Vec<(&str, Verdict)>) -> Vec<(String, Verdict)> {
        list.into_iter().map(|(n, v)| (n.to_owned(), v)).collect()
    }

    #[test]
    fn two_of_three_approving_approves_and_the_dissenter_is_named() {
        let out = merge(&voices(vec![
            ("a", v(Call::Approve, &[], &[])),
            ("b", v(Call::Approve, &[], &[])),
            ("c", v(Call::Revise, &["no index"], &[])),
        ]));
        assert_eq!(out.call, Call::Approve);
        assert_eq!(out.points, ["[c] no index"]);
    }

    #[test]
    fn a_tie_or_a_minority_of_approvals_is_a_revise_with_everyones_points() {
        let out = merge(&voices(vec![
            ("a", v(Call::Approve, &[], &[])),
            ("b", v(Call::Revise, &["x"], &[])),
        ]));
        assert_eq!(
            (out.call, out.points),
            (Call::Revise, vec!["[b] x".to_owned()])
        );
        let out = merge(&voices(vec![
            ("a", v(Call::Revise, &["p"], &[])),
            ("b", v(Call::Revise, &["q"], &[])),
            ("c", v(Call::Approve, &[], &[])),
        ]));
        assert_eq!(out.call, Call::Revise);
        assert_eq!(out.points.len(), 2);
    }

    #[test]
    fn needs_are_pooled_without_repeats_when_nobody_decides() {
        let out = merge(&voices(vec![
            ("a", v(Call::NeedFacts, &[], &["Which db?"])),
            (
                "b",
                v(Call::NeedFacts, &[], &["which db?", "how many users?"]),
            ),
            ("c", v(Call::Approve, &[], &[])),
        ]));
        assert_eq!(out.call, Call::NeedFacts);
        assert_eq!(out.needs, ["Which db?", "how many users?"]);
    }

    #[test]
    fn one_member_alone_is_that_member() {
        let one = v(Call::Revise, &["p"], &[]);
        let out = merge(&voices(vec![("a", one)]));
        assert_eq!(out.call, Call::Revise);
    }
}
