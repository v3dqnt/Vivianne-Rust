//! Runs a file of tool calls through the toolbox, checks the answers and times them. See README.md.

use std::path::Path;
use std::time::Instant;

use serde_json::Value;
use vivianne_tools::on_demand::MoreTools;
use vivianne_tools::{Toolbox, validate};

/// One call the way the agent makes it: whether it did what was asked, its text and how long it took.
async fn call(toolbox: &Toolbox, name: &str, args: &Value, expect: &str) -> (bool, String, f64) {
    let started = Instant::now();
    let args = toolbox.tuned_arguments(name, args);
    let refused = toolbox
        .definitions()
        .into_iter()
        .find(|tool| tool.name == name)
        .and_then(|tool| validate::invalid_arguments(&tool.parameters, &args))
        .or_else(|| toolbox.confinement().asked(name, &args).err());
    let (ok, text) = match refused {
        Some(why) => (false, why),
        None => match toolbox.execute(name, &args).await {
            Some(result) => (!result.is_error, result.content),
            None => (false, format!("no tool called {name}")),
        },
    };
    let took = started.elapsed().as_secs_f64() * 1000.0;
    (ok && text.contains(expect), text, took)
}

/// The word of `text` that starts with `prefix`, for a later call to name.
fn word<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let start = text.find(prefix)?;
    let rest = &text[start..];
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .unwrap_or(rest.len());
    Some(&rest[..end])
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let [_, folder, script] = args.as_slice() else {
        println!("usage: run_tools <folder> <calls.jsonl>");
        return;
    };
    let calls = std::fs::read_to_string(script).unwrap_or_default();
    let mut toolbox = Toolbox::coding(Path::new(folder));
    let groups = toolbox.on_demand().clone();
    toolbox.add(MoreTools(groups));
    let (mut failed, mut count) = (0, 0);
    let (mut job, mut kept) = (String::new(), String::new());
    println!("     tool                    first   median      max  runs");
    for line in calls.lines().filter(|line| !line.trim().is_empty()) {
        let line = line.replace("{job}", &job).replace("{kept}", &kept);
        let Ok(asked) = serde_json::from_str::<Value>(&line) else {
            println!("not JSON: {line}");
            continue;
        };
        let name = asked["tool"].as_str().unwrap_or_default();
        let expect = asked["expect"].as_str().unwrap_or_default();
        let runs = asked["runs"].as_u64().unwrap_or(1).max(1);
        let (mut times, mut good, mut last) = (Vec::new(), 0, String::new());
        for _ in 0..runs {
            let (ok, text, took) = call(&toolbox, name, &asked["args"], expect).await;
            good += u64::from(ok);
            times.push(took);
            last = text;
        }
        if let Some(id) = word(&last, "bash-") {
            id.clone_into(&mut job);
        }
        if let Some((_, rest)) = last.split_once("saved as tool result ") {
            word(rest, "").unwrap_or_default().clone_into(&mut kept);
        }
        count += runs;
        failed += runs - good;
        let first = times[0];
        times.sort_by(f64::total_cmp);
        let said: String = last.lines().take(3).collect::<Vec<_>>().join(" / ");
        println!(
            "{} {name:<18} {first:>9.2} {:>8.2} {:>8.2}  {good}/{runs}  {}",
            if good == runs { "ok  " } else { "FAIL" },
            times[times.len() / 2],
            times[times.len() - 1],
            said.chars().take(110).collect::<String>()
        );
    }
    println!("{count} calls, {failed} failed. Times in ms.");
}
