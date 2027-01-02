//! The loop's side of `viv lab`: candidate harnesses and their record, per-model profiles, the leakage audit, and
//! which run to build on next. The scoring itself is `lab_cli.rs`; the rules are in `vivianne_lab`.
//!
//! - `viv lab profile set|show|clear|rollback <model> [file]`: the harness `viv` runs a model under, in
//!   `~/.viv/agent/harness/<model>.json`. Without a file the default harness is used; `rollback` returns to the one
//!   before the last `set`.
//! - `viv lab audit <file>`: whether a proposer's trace or output names the held-out test split.
//! - `viv lab next [--split S]`: the runs no other run beats on every task, and the one to build on next.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use vivianne_lab::archive::{self, Entry};
use vivianne_lab::score::{Outcome, Trial};
use vivianne_lab::suite::{self, Split};
use vivianne_lab::{Harness, audit, install};

use crate::take_flag;

/// A usage error: said on standard error, exit 2 (R5.2).
fn usage(why: &str) -> ! {
    eprintln!("viv: {why}");
    std::process::exit(2);
}

fn profile_file(model: &str, extension: &str) -> PathBuf {
    let name: String = model
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    vivianne_ai::paths::viv_home_path(&["agent", "harness", &format!("{name}.{extension}")])
}

/// Installs the model's saved profile, if it has one, before the agent reads the harness. A profile that does not
/// read is reported and left unused: the agent runs under today's harness rather than not at all.
pub fn install_profile(model: &str) {
    let path = profile_file(model, "json");
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    match Harness::from_json(&text).and_then(install) {
        Ok(()) => eprintln!("viv: running {model} under its harness profile"),
        Err(why) => eprintln!(
            "viv: not using the harness profile {}: {why}",
            path.display()
        ),
    }
}

pub fn profile(args: &[String]) -> Result<(), String> {
    let [action, model, rest @ ..] = args else {
        usage("usage: viv lab profile set|show|clear|rollback <model> [file]");
    };
    let (current, previous) = (profile_file(model, "json"), profile_file(model, "prev"));
    match (action.as_str(), rest) {
        ("set", [file]) => {
            let text =
                std::fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?;
            let harness = Harness::from_json(&text)?;
            std::fs::create_dir_all(current.parent().unwrap_or(Path::new(".")))
                .map_err(|e| e.to_string())?;
            if current.exists() {
                std::fs::copy(&current, &previous).map_err(|e| e.to_string())?;
            }
            std::fs::write(&current, text).map_err(|e| e.to_string())?;
            println!("{model} now runs under harness {:016x}", harness.version());
        }
        ("show", []) => match std::fs::read_to_string(&current) {
            Ok(text) => println!("{text}"),
            Err(_) => println!("{model} runs under the default harness"),
        },
        ("clear", []) => {
            let _ = std::fs::remove_file(&previous);
            let _ = std::fs::remove_file(&current);
            println!("{model} runs under the default harness");
        }
        ("rollback", []) => {
            if previous.exists() {
                std::fs::rename(&previous, &current).map_err(|e| e.to_string())?;
                println!("{model} is back on its earlier harness profile");
            } else {
                let _ = std::fs::remove_file(&current);
                println!("{model} runs under the default harness");
            }
        }
        _ => usage("usage: viv lab profile set <model> <file> | show|clear|rollback <model>"),
    }
    Ok(())
}

pub fn audit_file(lab: &Path, args: &[String]) -> Result<(), String> {
    let [file] = args else {
        usage("usage: viv lab audit <file>");
    };
    let text = std::fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?;
    let hidden: Vec<String> = suite::load(lab, Some(Split::Test))?
        .into_iter()
        .map(|t| t.id)
        .collect();
    let found = audit::leaks(&text, &hidden);
    if found.is_empty() {
        println!("clean: {file} names nothing of the held-out split");
        return Ok(());
    }
    Err(format!(
        "{file} names the held-out split: {}",
        found.join(", ")
    ))
}

/// One run's record, written beside its trials: which harness it ran under and what it was built on.
pub fn write_meta(
    dir: &Path,
    version: u64,
    split: Split,
    parent: Option<&str>,
    file: Option<&str>,
) -> Result<(), String> {
    let meta = json!({"harness": format!("{version:016x}"), "split": split.name(), "parent": parent, "file": file});
    std::fs::write(dir.join("meta.json"), meta.to_string()).map_err(|e| e.to_string())
}

/// The harness versions already run on `split`.
pub fn seen_versions(lab: &Path, split: Split) -> Vec<u64> {
    runs(lab, split)
        .into_iter()
        .filter_map(|(_, meta)| u64::from_str_radix(meta["harness"].as_str()?, 16).ok())
        .collect()
}

/// Every run of `split` with its record.
fn runs(lab: &Path, split: Split) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(lab.join("runs"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let id = entry.file_name().to_string_lossy().into_owned();
        let meta = std::fs::read_to_string(entry.path().join("meta.json"))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok());
        if let Some(meta) = meta.filter(|m| m["split"] == split.name()) {
            out.push((id, meta));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// A run as an archive entry: the mean share of criteria passed on each task, over its valid trials.
fn entry(lab: &Path, id: &str, meta: &Value) -> Option<Entry> {
    let text = std::fs::read_to_string(lab.join("runs").join(id).join("trials.jsonl")).ok()?;
    let mut per_task: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for trial in text
        .lines()
        .filter_map(|line| serde_json::from_str::<Trial>(line).ok())
    {
        if let Outcome::Scored { passed, total, .. } = trial.outcome {
            per_task
                .entry(trial.task)
                .or_default()
                .push(f64::from(passed) / f64::from(total.max(1)));
        }
    }
    let scores = per_task
        .into_iter()
        .map(|(task, shares)| {
            let mean = shares.iter().sum::<f64>()
                / f64::from(u32::try_from(shares.len()).unwrap_or(u32::MAX));
            (task, mean)
        })
        .collect();
    Some(Entry {
        id: id.to_owned(),
        parent: meta["parent"].as_str().map(str::to_owned),
        scores,
    })
}

/// The brief for a proposer, a frontier coding agent run on demand: today's harness, how the dev runs scored, and the
/// rules. Text only: the proposer is shown scores, never the held-out split.
fn brief(lab: &Path) -> Result<String, String> {
    use std::fmt::Write as _;
    let entries: Vec<Entry> = runs(lab, Split::Dev)
        .iter()
        .filter_map(|(id, meta)| entry(lab, id, meta))
        .filter(|e| !e.scores.is_empty())
        .collect();
    let today = serde_json::to_string_pretty(&Harness::default()).map_err(|e| e.to_string())?;
    let mut out = format!(
        "# Propose a harness candidate\n\nToday's harness (a candidate names only what it changes):\n{today}\n\n"
    );
    out.push_str("Also settable: {\"repair\":{\"tool_call_json\":bool}}, {\"stop_gate\":{\"max_nudges\":n}}.\n\nDev runs so far:\n");
    for e in &entries {
        let low: Vec<String> = e
            .scores
            .iter()
            .filter(|(_, v)| **v < 1.0)
            .map(|(t, v)| format!("{t}={v:.2}"))
            .collect();
        let _ = writeln!(
            out,
            "- {} ({} tasks), below full marks: {}",
            e.id,
            e.scores.len(),
            if low.is_empty() {
                "none".to_owned()
            } else {
                low.join(", ")
            }
        );
    }
    if let Some(parent) = archive::pick_parent(&entries, 0) {
        let _ = writeln!(out, "\nBuild on: {}", parent.id);
    }
    Ok(out)
}

/// `viv lab propose`: print the brief. With `--run`, ask a coding agent over ACP for one candidate, check it reads as a
/// harness and has not been run, and save it under `lab/candidates/`.
pub async fn propose(lab: &Path, mut args: Vec<String>) -> Result<(), String> {
    let run = args
        .iter()
        .position(|a| a == "--run")
        .map(|at| args.remove(at))
        .is_some();
    let model = take_flag(&mut args, "--model").unwrap_or_else(|| "sonnet".to_owned());
    let agent = take_flag(&mut args, "--agent").unwrap_or_else(|| "claude-acp".to_owned());
    let brief = brief(lab)?;
    if !run {
        println!("{brief}Rules: never read lab/test. Reply with one candidate JSON file's text.");
        return Ok(());
    }
    let prompt = format!(
        "{brief}\nYou are proposing ONE change to an agent harness. Reply with ONLY a JSON object naming just the numbers you change, no prose and no code fence. Do not use tools."
    );
    let reply = vivianne_providers::acp::ask(&agent, &model, &prompt).await?;
    let (open, close) = (reply.find('{'), reply.rfind('}'));
    let (Some(open), Some(close)) = (open, close.filter(|c| Some(*c) > open)) else {
        return Err(format!(
            "{agent} did not answer with a JSON object: {}",
            reply.chars().take(200).collect::<String>()
        ));
    };
    let json = &reply[open..=close];
    let harness = Harness::from_json(json)
        .map_err(|e| format!("the proposal does not read as a harness: {e}"))?;
    let hidden: Vec<String> = suite::load(lab, Some(Split::Test))?
        .into_iter()
        .map(|t| t.id)
        .collect();
    if let Some(found) = audit::leaks(&reply, &hidden).first() {
        return Err(format!(
            "the proposal names the held-out split ({found}); discarded"
        ));
    }
    if archive::is_repeat(harness.version(), &seen_versions(lab, Split::Dev)) {
        return Err(format!(
            "harness {:016x} was already run on dev; nothing saved",
            harness.version()
        ));
    }
    let file = lab
        .join("candidates")
        .join(format!("{:016x}.json", harness.version()));
    std::fs::create_dir_all(file.parent().unwrap_or(lab)).map_err(|e| e.to_string())?;
    std::fs::write(&file, json).map_err(|e| e.to_string())?;
    println!(
        "saved {} (harness {:016x}) from {agent} on {model}",
        file.display(),
        harness.version()
    );
    println!(
        "run it: viv lab eval --split dev --harness {}",
        file.display()
    );
    Ok(())
}

pub fn next(lab: &Path, mut args: Vec<String>) -> Result<(), String> {
    let split = match take_flag(&mut args, "--split") {
        Some(name) => {
            Split::parse(&name).unwrap_or_else(|| usage(&format!("no split named {name}")))
        }
        None => Split::Dev,
    };
    let entries: Vec<Entry> = runs(lab, split)
        .iter()
        .filter_map(|(id, meta)| entry(lab, id, meta))
        .collect();
    if entries.is_empty() {
        return Err(format!(
            "no {} runs recorded in {}",
            split.name(),
            lab.join("runs").display()
        ));
    }
    let front = archive::pareto_front(&entries);
    println!("no other run beats these on every task they share:");
    for e in &front {
        println!("  {} ({} tasks)", e.id, e.scores.len());
    }
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if let Some(parent) = archive::pick_parent(&entries, seed) {
        println!("build on next: {}", parent.id);
    }
    Ok(())
}
