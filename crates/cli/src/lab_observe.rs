//! Loop B, observe then suggest: `viv lab observe` reads the saved threads and says where tool calls fail and which
//! harness change that points at. It reads only; nothing is written and no profile is changed.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

/// What the threads of one model show.
#[derive(Default, Debug, PartialEq, Eq)]
struct Seen {
    threads: u32,
    calls: u32,
    failed: u32,
    by_tool: BTreeMap<String, u32>,
}

/// Counts calls and failures in one thread file (one JSON object per line). A failed result is a `tool` message with
/// `failed` set; its call is found through `tool_call_id`.
fn read_thread(text: &str) -> Option<(String, Seen)> {
    let mut model = None;
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    let mut seen = Seen {
        threads: 1,
        ..Seen::default()
    };
    for line in text.lines() {
        let Ok(row) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if row["type"] == "header" {
            model = row["model"].as_str().map(str::to_owned);
        }
        let message = &row["message"];
        for call in message["tool_calls"].as_array().into_iter().flatten() {
            seen.calls += 1;
            if let (Some(id), Some(name)) = (call["id"].as_str(), call["name"].as_str()) {
                names.insert(id.to_owned(), name.to_owned());
            }
        }
        if message["failed"] == true {
            seen.failed += 1;
            let tool = message["tool_call_id"]
                .as_str()
                .and_then(|id| names.get(id))
                .map_or("?", String::as_str);
            *seen.by_tool.entry(tool.to_owned()).or_default() += 1;
        }
    }
    Some((model?, seen))
}

/// A harness change the failures point at, or nothing when they do not.
fn suggestion(seen: &Seen) -> Option<&'static str> {
    let rate = |n: u32| f64::from(n) / f64::from(seen.calls.max(1));
    if seen.calls >= 50 && rate(seen.failed) > 0.15 {
        return Some(
            "over 15% of its calls fail; the tools above fail most. The saved text cannot say whether malformed arguments are the cause: try {\"repair\":{\"tool_call_json\":true}} on the dev split and see",
        );
    }
    None
}

pub fn observe(threads: &Path) -> Result<(), String> {
    let mut per_model: BTreeMap<String, Seen> = BTreeMap::new();
    for entry in std::fs::read_dir(threads)
        .map_err(|e| format!("{}: {e}", threads.display()))?
        .flatten()
    {
        if entry.path().extension().is_none_or(|e| e != "jsonl") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        let Some((model, seen)) = read_thread(&text) else {
            continue;
        };
        let all = per_model.entry(model).or_default();
        all.threads += seen.threads;
        all.calls += seen.calls;
        all.failed += seen.failed;
        for (tool, n) in seen.by_tool {
            *all.by_tool.entry(tool).or_default() += n;
        }
    }
    for (model, seen) in &per_model {
        println!(
            "{model}: {} threads, {} calls, {} failed",
            seen.threads, seen.calls, seen.failed
        );
        let mut worst: Vec<_> = seen.by_tool.iter().collect();
        worst.sort_by(|a, b| b.1.cmp(a.1));
        for (tool, n) in worst.into_iter().take(3) {
            println!("  {tool}: {n} failed");
        }
        if let Some(advice) = suggestion(seen) {
            println!("  suggestion: {advice}");
        }
    }
    println!(
        "observed only: nothing was changed. Test a suggestion with viv lab eval --harness FILE."
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_result_is_counted_against_the_tool_that_was_called() {
        let thread = concat!(
            r#"{"type":"header","model":"m"}"#,
            "\n",
            r#"{"type":"message","message":{"role":"assistant","text":"","tool_calls":[{"id":"a","name":"read","args":{}},{"id":"b","name":"ls","args":{}}]}}"#,
            "\n",
            r#"{"type":"message","message":{"role":"tool","text":"no","tool_call_id":"b","failed":true}}"#,
            "\n",
            r#"{"type":"message","message":{"role":"tool","text":"ok","tool_call_id":"a"}}"#,
            "\n",
        );
        let (model, seen) = read_thread(thread).expect("reads");
        assert_eq!((model.as_str(), seen.calls, seen.failed), ("m", 2, 1));
        assert_eq!(seen.by_tool.get("ls"), Some(&1));
        assert_eq!(suggestion(&seen), None);
    }
}
