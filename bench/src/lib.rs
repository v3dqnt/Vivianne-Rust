//! What every timing shares: the clock, the spread of a set of samples, the result rows and the isolation check.

use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use serde_json::{Value, json};

#[must_use]
pub fn ms(from: Instant) -> f64 {
    from.elapsed().as_secs_f64() * 1e3
}

/// Median, first and third quartile.
#[must_use]
pub fn stats(samples: &[f64]) -> (f64, f64, f64) {
    let mut s = samples.to_vec();
    s.sort_by(f64::total_cmp);
    let at = |q: f64| {
        let x = (s.len() - 1) as f64 * q;
        let (lo, hi) = (x.floor() as usize, x.ceil() as usize);
        s[lo] + (s[hi] - s[lo]) * (x - lo as f64)
    };
    (at(0.5), at(0.25), at(0.75))
}

/// Appends one result row to `<group>.jsonl`. `name` and `size` are the keys `baseline.json` is matched by.
pub fn emit(group: &str, name: &str, size: &str, ours: &[f64], floor: Option<&[f64]>, notes: &str) {
    let (median, q1, q3) = stats(ours);
    let row: Value = json!({"name": format!("{group}: {name}"), "size": size, "median_ms": median, "q1_ms": q1,
        "q3_ms": q3, "n": ours.len(), "raw_floor_ms": floor.map(|f| stats(f).0), "notes": notes});
    let file = out_dir().join(format!("{group}.jsonl"));
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .unwrap();
    writeln!(f, "{row}").unwrap();
}

#[must_use]
pub fn out_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("VIV_BENCH_OUT").expect("run bench/run.sh"))
}

/// Whether the run asked for the large sizes (`--full`).
#[must_use]
pub fn full() -> bool {
    std::env::var("VIV_BENCH_FULL").is_ok_and(|v| v == "1")
}

/// The throwaway home. Every timing refuses to run anywhere else, so none can touch a real `~/.viv`.
#[must_use]
pub fn isolated() -> PathBuf {
    let var = |name: &str| {
        PathBuf::from(
            std::env::var_os(name).unwrap_or_else(|| panic!("{name} is not set: run bench/run.sh")),
        )
    };
    let (root, home) = (var("VIV_BENCH_ROOT"), var("VIV_HOME"));
    assert!(
        home.starts_with(&root),
        "VIV_HOME is not inside the bench folder"
    );
    assert!(
        var("HOME").starts_with(&root),
        "HOME is not inside the bench folder"
    );
    assert!(
        std::env::var_os("VIV_OFFLINE_SIGNINS").is_some(),
        "sign-ins are not offline"
    );
    home
}

/// The repository's rows are all in one thread store under this made-up project folder.
pub const WORKSPACE: &str = "/synthetic/project";
