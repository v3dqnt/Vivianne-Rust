//! The moments and the commits as one list, newest first, and the words on its rows.

use vivianne_runtime::edits::{Moment, Source};

/// One row of the Timeline, by its place in the moments or the commits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Moment(usize),
    Commit(usize),
}

/// Both lists are newest first; this is the one list, newest first. A tie puts the moment first, and a commit whose
/// date cannot be read is taken as the oldest.
pub fn interleave(moments_ms: &[u64], commits_secs: &[Option<i64>]) -> Vec<Entry> {
    let moment = |i: usize| i64::try_from(moments_ms[i] / 1000).unwrap_or(i64::MAX);
    let commit = |i: usize| commits_secs[i].unwrap_or(i64::MIN);
    let (mut m, mut c) = (0, 0);
    let mut all = Vec::with_capacity(moments_ms.len() + commits_secs.len());
    while m < moments_ms.len() || c < commits_secs.len() {
        let take_moment = c >= commits_secs.len() || (m < moments_ms.len() && moment(m) >= commit(c));
        if take_moment {
            all.push(Entry::Moment(m));
            m += 1;
        } else {
            all.push(Entry::Commit(c));
            c += 1;
        }
    }
    all
}

/// `90_000` ago as `1m ago`; a month or more back, or a clock ahead, as a date.
#[must_use]
pub fn ago(at_ms: u64, now_ms: u64) -> String {
    let secs = |ms: u64| i64::try_from(ms / 1000).unwrap_or(i64::MAX);
    vivianne_tools::git::time::ago_secs(secs(at_ms), secs(now_ms))
}

/// What a moment is called: the message that caused it, or why there is none.
#[must_use]
pub fn title(moment: &Moment) -> String {
    match (&moment.origin.prompt, moment.source) {
        (Some(prompt), _) => prompt.clone(),
        (None, Source::Unclear) => "Unclear which chat".to_owned(),
        (None, Source::Outside) => "Outside".to_owned(),
        (None, Source::Tool | Source::Run) => "A chat's message".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    

    #[test]
    fn moments_and_commits_are_one_list_newest_first() {
        let moments = [9_000_000, 5_000_000, 1_000_000];
        let commits = [Some(8000), Some(5000), Some(500)];
        assert_eq!(
            interleave(&moments, &commits),
            [
                Entry::Moment(0),
                Entry::Commit(0),
                // The same second: the moment first.
                Entry::Moment(1),
                Entry::Commit(1),
                Entry::Moment(2),
                Entry::Commit(2),
            ]
        );
    }

    #[test]
    fn one_list_alone_and_unreadable_dates_keep_their_order() {
        assert!(interleave(&[], &[]).is_empty());
        assert_eq!(
            interleave(&[3000, 2000], &[]),
            [Entry::Moment(0), Entry::Moment(1)]
        );
        assert_eq!(
            interleave(&[], &[Some(5), None, Some(1)]),
            [Entry::Commit(0), Entry::Commit(1), Entry::Commit(2)]
        );
        // A commit with no readable date sorts below every moment.
        assert_eq!(
            interleave(&[1000], &[None]),
            [Entry::Moment(0), Entry::Commit(0)]
        );
    }

    

    #[test]
    fn a_time_reads_in_its_largest_unit() {
        let now = 10 * 86_400_000;
        assert_eq!(ago(now, now), "just now");
        assert_eq!(ago(now - 90_000, now), "1m ago");
        assert_eq!(ago(now - 3 * 3_600_000, now), "3h ago");
        assert_eq!(ago(now - 2 * 86_400_000, now), "2d ago");
        // A month or more back is a date; so is a clock that is hours ahead.
        assert_eq!(ago(0, 400 * 86_400_000), "Jan 1, 1970");
        assert_eq!(ago(now + 3_600_000, now), "Jan 11, 1970");
    }
}
