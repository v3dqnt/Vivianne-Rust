//! Who a change is put down to: the one place that decides it, from how the change was seen, how many turns are
//! working in the folder, and whether git has the file as committed.

use super::store::Source;

/// How a change came to light.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Seen {
    /// After a file tool's call, which named the file.
    Tool,
    /// As a file tool is about to change the file.
    BeforeTool,
    /// As a run begins, once it is counted: what it finds was there before it.
    RunStart,
    /// By a run's own look, after a command or at its end.
    DuringRun,
    /// By the watcher, or when watching starts.
    Watched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Verdict {
    Record(Source),
    /// Remember what the file holds, without calling it a change.
    Note,
    /// Do not look: someone else will.
    Leave,
}

/// `turns` is how many are working in the folder now, the looking run among them.
// One arm for each way of seeing, so it reads as the table it is.
#[allow(clippy::match_same_arms)]
pub(super) fn verdict(seen: Seen, turns: usize, as_committed: bool) -> Verdict {
    match seen {
        Seen::Tool => Verdict::Record(Source::Tool),
        // A run in the folder looks after what changes while it works.
        Seen::Watched if turns > 0 => Verdict::Leave,
        // A checkout, pull or rebase leaves files as git has them: that is not editing. A tool's call is.
        _ if as_committed => Verdict::Note,
        Seen::Watched => Verdict::Record(Source::Outside),
        Seen::RunStart if turns > 1 => Verdict::Record(Source::Unclear),
        Seen::RunStart => Verdict::Record(Source::Outside),
        Seen::BeforeTool | Seen::DuringRun if turns > 1 => Verdict::Record(Source::Unclear),
        Seen::BeforeTool => Verdict::Record(Source::Outside),
        Seen::DuringRun => Verdict::Record(Source::Run),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_way_of_seeing_a_change_has_one_answer() {
        use Source::{Outside, Run, Tool, Unclear};
        let record = Verdict::Record;
        let table = [
            (Seen::Tool, 3, true, record(Tool)),
            (Seen::Watched, 1, false, Verdict::Leave),
            (Seen::Watched, 1, true, Verdict::Leave),
            (Seen::Watched, 0, true, Verdict::Note),
            (Seen::Watched, 0, false, record(Outside)),
            (Seen::RunStart, 1, false, record(Outside)),
            (Seen::RunStart, 2, false, record(Unclear)),
            (Seen::BeforeTool, 1, false, record(Outside)),
            (Seen::BeforeTool, 2, false, record(Unclear)),
            (Seen::DuringRun, 1, false, record(Run)),
            (Seen::DuringRun, 2, false, record(Unclear)),
            (Seen::DuringRun, 1, true, Verdict::Note),
        ];
        for (seen, turns, committed, expected) in table {
            assert_eq!(
                verdict(seen, turns, committed),
                expected,
                "{seen:?} {turns} {committed}"
            );
        }
    }
}
