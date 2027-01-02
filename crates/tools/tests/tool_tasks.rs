//! Tool tasks: a fixed set of tasks with known answers, run straight against the tools (no model), to see how often
//! a tool gives a wrong or silently partial result, and what it costs in characters and time.
//!
//! `cargo test -p vivianne-tools --test tool_tasks -- --ignored --nocapture` prints the report. The report never
//! fails the build: it is a measure, not a gate. The plain test only checks that the set is whole.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::pedantic)]

/// A list of cases for one tool, each named after its function.
macro_rules! cases {
    ($tool:expr; $($f:ident),* $(,)?) => {
        vec![$(crate::harness::Case { tool: $tool, name: stringify!($f), run: $f }),*]
    };
}

mod tool_tasks {
    pub mod edit;
    pub mod glob;
    pub mod grep;
    pub mod harness;
    pub mod ls;
    pub mod read;
    pub mod shell;
    pub mod write;
}
use tool_tasks::*;

use harness::{Case, Verdict};
use std::collections::BTreeMap;

fn all() -> Vec<Case> {
    let mut all = Vec::new();
    all.extend(read::cases());
    all.extend(ls::cases());
    all.extend(grep::cases());
    all.extend(glob::cases());
    all.extend(edit::cases());
    all.extend(write::cases());
    all.extend(shell::cases());
    all
}

#[test]
fn the_set_is_whole() {
    let all = all();
    assert!(all.len() >= 60, "only {} cases", all.len());
    let mut names: Vec<_> = all
        .iter()
        .map(|c| format!("{}/{}", c.tool, c.name))
        .collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), all.len(), "two cases share a name");
    for tool in ["read", "ls", "grep", "glob", "edit", "write", "shell"] {
        assert!(all.iter().any(|c| c.tool == tool), "no case for {tool}");
    }
}

#[derive(Default)]
struct Tally {
    passed: usize,
    failed: Vec<(&'static str, String)>,
    chars: usize,
    calls: usize,
    time: std::time::Duration,
}

#[test]
#[ignore = "a report: run with --ignored --nocapture"]
fn report() {
    let mut by_tool: BTreeMap<&str, Tally> = BTreeMap::new();
    let mut by_called: BTreeMap<String, (usize, usize, std::time::Duration)> = BTreeMap::new();
    for case in all() {
        let (verdict, samples) = harness::run(&case);
        let t = by_tool.entry(case.tool).or_default();
        let verdict: Verdict = verdict;
        match verdict {
            Ok(()) => t.passed += 1,
            Err(why) => t.failed.push((case.name, why)),
        }
        for s in samples {
            t.chars += s.chars;
            t.calls += 1;
            t.time += s.time;
            let e = by_called.entry(s.tool).or_default();
            e.0 += s.chars;
            e.1 += 1;
            e.2 += s.time;
        }
    }
    let specs: BTreeMap<String, usize> = harness::spec_chars().into_iter().collect();
    println!("\n== tool tasks: failures by tool ==");
    let (mut total, mut bad) = (0, 0);
    for (tool, t) in &by_tool {
        total += t.passed + t.failed.len();
        bad += t.failed.len();
        println!("{tool}: {} passed, {} failed", t.passed, t.failed.len());
        for (name, why) in &t.failed {
            println!("  FAIL {name}: {why}");
        }
    }
    println!("cases {total}, failed {bad}");
    println!("\n== cost by tool called (results over all cases) ==");
    println!(
        "{:<8} {:>10} {:>12} {:>7} {:>10}",
        "tool", "spec chars", "result chars", "calls", "wall ms"
    );
    for tool in ["read", "ls", "grep", "glob", "edit", "write", "shell"] {
        let (chars, calls, time) = by_called.get(tool).copied().unwrap_or_default();
        let spec = specs.get(tool).copied().unwrap_or(0);
        println!(
            "{tool:<8} {spec:>10} {chars:>12} {calls:>7} {:>10}",
            time.as_millis()
        );
    }
    let all_chars: usize = by_called.values().map(|v| v.0).sum();
    let all_time: std::time::Duration = by_called.values().map(|v| v.2).sum();
    println!(
        "{:<8} {:>10} {all_chars:>12} {:>7} {:>10}",
        "all",
        specs.values().sum::<usize>(),
        by_called.values().map(|v| v.1).sum::<usize>(),
        all_time.as_millis()
    );
}
