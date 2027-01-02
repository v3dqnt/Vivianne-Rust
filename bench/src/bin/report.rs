//! Puts this run's rows beside `baseline.json` and the checklist targets. Usage: `report <baseline.json>`.

use std::collections::BTreeMap;

use serde_json::Value;
use vivianne_bench::{full, out_dir};

/// A difference smaller than this is noise on a desktop with antivirus and other programs running.
const SAME: f64 = 0.30;
/// Samples whose middle half spreads wider than this share of the median are not compared.
const NOISY: f64 = 0.30;

/// The table "Measured today" of CHECKLIST.md: label, row name, size, target.
const ITEMS: &[(&str, &str, &str, &str)] = &[
    (
        "Run a shell command (echo)",
        "tools: shell echo (PowerShell)",
        "-",
        "5",
    ),
    (
        "git --version through the shell",
        "tools: shell git --version",
        "-",
        "32",
    ),
    (
        "Git summary in the app",
        "tools: git status summary (tools::git::summary, used by the UI)",
        "2000 tracked + 20 untracked",
        "65",
    ),
    (
        "Search 2,000 files",
        "tools: grep (rare match, full scan)",
        "2000 files x 200 lines, ~22 MB",
        "80",
    ),
    (
        "Memory to bytes, 50,000 facts",
        "memory: save whole memory to bytes (to_bytes)",
        "50000",
        "1",
    ),
    (
        "List 500 threads",
        "threads: list 500 threads (store::list)",
        "500 threads x 20 messages",
        "0.5",
    ),
    ("Edit a file", "tools: edit file", "11180 bytes", "-"),
    (
        "Explore, one frame",
        "ui: explore/projects (still) frame",
        "1100x800 offscreen",
        "6.9",
    ),
    (
        "Start viv",
        "cli: viv.exe start, simplest command (`viv config`, usage error)",
        "viv binary",
        "-",
    ),
    (
        "Newest facts, 50,000 stored",
        "memory: load from disk (Memory::open + latest(1))",
        "50000",
        "0.2",
    ),
    (
        "Save to a 2,000-message thread",
        "threads: append one message (store::save of grown thread)",
        "2000 messages",
        "0.5",
    ),
    (
        "  and read it back",
        "threads: load thread",
        "2000 messages",
        "-",
    ),
    (
        "One text turn, model excluded",
        "turn: text-only turn",
        "history 2, 100 chunks",
        "-",
    ),
    (
        "Recall a planted fact, 50,000",
        "memory: recall (planted fact)",
        "50000",
        "<=base",
    ),
    (
        "Recall a named person, 50,000",
        "memory: recall (named person)",
        "50000",
        "<=base",
    ),
    (
        "Recall by value words, 50,000",
        "memory: recall (value words)",
        "50000",
        "<=base",
    ),
    (
        "Recall a long request, 50,000",
        "memory: recall (long request)",
        "50000",
        "<=base",
    ),
];

type Key = (String, String);

fn key(row: &Value) -> Key {
    (
        row["name"].as_str().unwrap_or_default().to_owned(),
        row["size"].as_str().unwrap_or_default().to_owned(),
    )
}

fn num(v: Option<f64>) -> String {
    match v {
        None => "-".into(),
        Some(v) if v >= 100.0 => format!("{v:.0}"),
        Some(v) if v >= 1.0 => format!("{v:.1}"),
        Some(v) if v >= 0.01 => format!("{v:.2}"),
        Some(v) => format!("{v:.5}"),
    }
}

fn verdict(now: &Value, base: Option<&Value>) -> String {
    let (Some(median), Some(q1), Some(q3)) = (
        now["median_ms"].as_f64(),
        now["q1_ms"].as_f64(),
        now["q3_ms"].as_f64(),
    ) else {
        return String::new();
    };
    // The plainest program doing the same work moved too: the machine changed, so the code cannot be judged.
    if let (Some(floor), Some(then)) = (
        now["raw_floor_ms"].as_f64(),
        base.and_then(|b| b["raw_floor_ms"].as_f64()),
    ) && floor >= median * 0.1
        && (floor > then * 2.0 || then > floor * 2.0)
    {
        return format!(
            "machine differs (floor {} -> {})",
            num(Some(then)),
            num(Some(floor))
        );
    }
    // The slope is one number worked out from others, and one run of a bulk fill is not a sample either.
    if now["n"].as_u64() == Some(1) {
        return "one sample".into();
    }
    let spread = (q3 - q1) / median;
    if spread > NOISY {
        return format!("too noisy ({:.0}%)", spread * 100.0);
    }
    let Some(base) = base.and_then(|b| b["median_ms"].as_f64()) else {
        return "no baseline".into();
    };
    if median > base * (1.0 + SAME) {
        format!("slower {:.1}x", median / base)
    } else if median < base * (1.0 - SAME) {
        format!("faster {:.1}x", base / median)
    } else {
        "same".into()
    }
}

fn line(
    label: &str,
    now: Option<&Value>,
    base: Option<&Value>,
    floor: Option<f64>,
    target: &str,
    missing: &str,
) {
    let median = now.and_then(|r| r["median_ms"].as_f64());
    let spread = now
        .filter(|r| r["n"].as_u64() > Some(1))
        .map_or("-".into(), |r| {
            format!("{}..{}", num(r["q1_ms"].as_f64()), num(r["q3_ms"].as_f64()))
        });
    let note = now.map_or_else(|| missing.to_owned(), |r| verdict(r, base));
    let baseline = num(base.and_then(|b| b["median_ms"].as_f64()));
    println!(
        "{label:<44} {:>8} {spread:>15} {baseline:>8} {:>8} {target:>7}  {note}",
        num(median),
        num(floor)
    );
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: report <baseline.json>");
    let baseline: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let base: BTreeMap<Key, Value> = baseline["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (key(r), r.clone()))
        .collect();
    let mut rows = Vec::new();
    for group in ["memory", "threads", "cli", "tools", "turn"] {
        let text =
            std::fs::read_to_string(out_dir().join(format!("{group}.jsonl"))).unwrap_or_default();
        rows.extend(
            text.lines()
                .map(|l| serde_json::from_str::<Value>(l).unwrap()),
        );
    }
    let now: BTreeMap<Key, &Value> = rows.iter().map(|r| (key(r), r)).collect();

    println!(
        "\nMilliseconds. Baseline: commit {} on {}. Compare only on similar hardware.",
        baseline["commit"].as_str().unwrap_or("?"),
        baseline["machine"].as_str().unwrap_or("?")
    );
    if let Ok(bytes) = std::fs::read_to_string(out_dir().join("viv_bytes")) {
        println!(
            "viv binary: {:.1} MB",
            bytes.parse::<f64>().unwrap_or(0.0) / 1e6
        );
    }
    let header = format!(
        "{:<44} {:>8} {:>15} {:>8} {:>8} {:>7}",
        "what", "now", "middle half", "baseline", "floor", "target"
    );
    println!("\nCHECKLIST.md, \"Measured today\"\n{header}");
    let warm = now.get(&(
        "tools: shell echo in a kept-open shell (prototype, no sandbox)".to_owned(),
        "-".to_owned(),
    ));
    let mut listed = Vec::new();
    for &(label, name, size, target) in ITEMS {
        let k = (name.to_owned(), size.to_owned());
        let row = now.get(&k).copied();
        let floor = if name == "tools: shell echo (PowerShell)" {
            warm.and_then(|r| r["median_ms"].as_f64())
        } else {
            row.and_then(|r| r["raw_floor_ms"].as_f64())
        };
        let missing = if name.starts_with("ui:") {
            "not measured"
        } else if size == "50000" && !full() {
            "needs --full"
        } else {
            "MISSING"
        };
        line(label, row, base.get(&k), floor, target, missing);
        listed.push(k);
    }

    println!("\nEverything else\n{header}");
    let mut unmatched = Vec::new();
    for row in &rows {
        let k = key(row);
        if !base.contains_key(&k) {
            unmatched.push(format!("{} [{}]", k.0, k.1));
        }
        if !listed.contains(&k) {
            line(
                &format!("{} [{}]", k.0, k.1),
                Some(row),
                base.get(&k),
                row["raw_floor_ms"].as_f64(),
                "-",
                "",
            );
        }
    }
    if !unmatched.is_empty() {
        eprintln!(
            "\nbench: rows with no entry in baseline.json: {}",
            unmatched.join("; ")
        );
        std::process::exit(1);
    }
}
