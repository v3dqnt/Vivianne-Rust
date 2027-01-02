//! `viv apps ...`: the micro-app API server and the person's decisions about each app. A thin layer over
//! `vivianne_app_api` (the rules) and `vivianne_remote::apps` (the runner).
//!
//! - `viv apps serve [--port N]`: serves the app API on 127.0.0.1 until stopped.
//! - `viv apps list [--json]`: the paired apps, their status, grants and folders.
//! - `viv apps approve <id> --project <dir>... [--grant network|write_outside_project|model_routing]... [--daily-tokens N] [--code CODE]`: a new or switched-off app needs the pairing code it shows.
//! - `viv apps mcp`: an MCP server (standard input and output) offering the agent the tools apps registered.
//! - `viv apps disable <id>`: the kill switch. `viv apps revoke <id>`: forget the app.

use tokio_util::sync::CancellationToken;
use vivianne_app_api::Capability;
use vivianne_app_api::grants::Grants;

fn usage(why: &str) -> ! {
    eprintln!("viv apps: {why}");
    eprintln!(
        "usage: viv apps serve [--port N] | list [--json] | approve <id> --project <dir>... [--grant <cap>]... [--daily-tokens N] [--daily-usd D] [--code CODE] | mcp | approvals | allow <key> | deny <key> | panels | disable <id> | revoke <id>"
    );
    std::process::exit(2);
}

#[allow(clippy::too_many_lines)] // one flat match over the subcommands
pub async fn apps(mut args: Vec<String>) -> Result<(), String> {
    let home = vivianne_ai::paths::viv_home()?;
    let Some(command) = (!args.is_empty()).then(|| args.remove(0)) else {
        usage("which command?")
    };
    match command.as_str() {
        "serve" => {
            let port = match take_all(&mut args, "--port").as_slice() {
                [] => 0,
                [p] => p.parse().unwrap_or_else(|_| usage("--port takes a number")),
                _ => usage("one --port"),
            };
            if !args.is_empty() {
                usage("serve takes only --port");
            }
            let stop = CancellationToken::new();
            let on_ctrl_c = stop.clone();
            tokio::spawn(async move {
                let _ = tokio::signal::ctrl_c().await;
                on_ctrl_c.cancel();
            });
            let endpoint = vivianne_app_api::server::endpoint_path(&home);
            vivianne_remote::apps::serve(&home, port, stop, |addr| {
                eprintln!(
                    "viv: app API on ws://{addr} (endpoint in {})",
                    endpoint.display()
                );
            })
            .await?;
            Ok(())
        }
        "mcp" => {
            if !args.is_empty() {
                usage("mcp takes nothing");
            }
            vivianne_app_api::mcp::serve_stdio(&home).await
        }
        "list" => {
            let json = take_switch(&mut args, "--json");
            if !args.is_empty() {
                usage("list takes only --json");
            }
            let grants = Grants::load(&home)?;
            if json {
                let apps: Vec<_> = grants
                    .apps
                    .iter()
                    .map(|(id, a)| {
                        serde_json::json!({
                            "id": id, "name": a.name, "version": a.version, "status": a.status,
                            "requested": a.requested, "granted": a.granted, "projects": a.projects,
                            "tokens_left_today": grants.tokens_left(id, vivianne_app_api::grants::today()),
                        })
                    })
                    .collect();
                println!("{}", serde_json::Value::Array(apps));
            } else if grants.apps.is_empty() {
                println!("No micro-apps have connected yet.");
            } else {
                for (id, a) in &grants.apps {
                    let names = |caps: &[Capability]| {
                        caps.iter()
                            .map(|c| c.wire_name())
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    println!("{id}  {} {}  {:?}", a.name, a.version, a.status);
                    if a.status != vivianne_app_api::wire::Status::Approved {
                        println!(
                            "  approve only if {id} shows the code {}",
                            vivianne_app_api::grants::pairing_code(&a.token_sha256)
                        );
                    }
                    println!("  asks for: {}", names(&a.requested));
                    println!("  granted:  {}", names(&a.granted));
                    println!("  folders:  {}", a.projects.join(", "));
                    if a.granted.contains(&Capability::ModelRouting) {
                        let left = grants.tokens_left(id, vivianne_app_api::grants::today());
                        println!("  model tokens left today: {left}");
                    }
                }
            }
            Ok(())
        }
        "approve" => {
            let projects = take_all(&mut args, "--project");
            let grants_extra = take_all(&mut args, "--grant");
            let code = match take_all(&mut args, "--code").as_slice() {
                [] => None,
                [c] => Some(c.clone()),
                _ => usage("one --code"),
            };
            let daily = match take_all(&mut args, "--daily-tokens").as_slice() {
                [] => None,
                [n] => Some(
                    n.parse::<u64>()
                        .unwrap_or_else(|_| usage("--daily-tokens takes a number")),
                ),
                _ => usage("one --daily-tokens"),
            };
            let daily_usd = match take_all(&mut args, "--daily-usd").as_slice() {
                [] => None,
                [n] => Some(
                    n.parse::<f64>()
                        .unwrap_or_else(|_| usage("--daily-usd takes a number")),
                ),
                _ => usage("one --daily-usd"),
            };
            let [id] = args.as_slice() else {
                usage("approve takes one app id")
            };
            let mut folders = Vec::new();
            for p in &projects {
                let canonical =
                    std::fs::canonicalize(p).map_err(|_| format!("{p} is not a folder"))?;
                if !canonical.is_dir() {
                    return Err(format!("{p} is not a folder"));
                }
                folders.push(
                    vivianne_app_api::grants::plain_path(canonical)
                        .display()
                        .to_string(),
                );
            }
            let mut extra = Vec::new();
            for g in &grants_extra {
                match Capability::from_wire(g) {
                    Some(c) if c.is_sensitive() => extra.push(c),
                    Some(_) => usage(
                        "--grant is only for network, write_outside_project and model_routing; the rest come with approval",
                    ),
                    None => usage("--grant: unknown capability"),
                }
            }
            Grants::update(&home, |g| {
                g.approve(id, &extra, &folders, code.as_deref())?;
                if let Some(n) = daily {
                    g.set_daily_tokens(id, n)?;
                }
                if let Some(usd) = daily_usd {
                    g.set_daily_usd(id, usd)?;
                }
                Ok(((), true))
            })?;
            println!("Approved {id}.");
            Ok(())
        }
        "approvals" => {
            let waiting = vivianne_app_api::approvals::list(&home);
            if waiting.is_empty() {
                println!("Nothing waits for you.");
            }
            for p in waiting {
                println!("{}  {}  {}", p.key, p.app, p.title);
            }
            Ok(())
        }
        "allow" | "deny" => {
            let [key] = args.as_slice() else {
                usage("one approval key (see `viv apps approvals`)")
            };
            vivianne_app_api::approvals::decide(&home, key, command == "allow")?;
            println!(
                "{}.",
                if command == "allow" {
                    "Allowed"
                } else {
                    "Refused"
                }
            );
            Ok(())
        }
        "panels" => {
            let all = vivianne_app_api::panels::list(&home);
            if all.is_empty() {
                println!("No app has a panel.");
            }
            for p in all {
                println!("== {} ({})\n{}\n", p.title, p.app, p.text);
            }
            Ok(())
        }
        "disable" | "revoke" => {
            let [id] = args.as_slice() else {
                usage("one app id")
            };
            Grants::update(&home, |g| {
                if command == "disable" {
                    g.disable(id)
                } else {
                    g.revoke(id)
                }
                .map(|()| ((), true))
            })?;
            if command == "revoke" {
                vivianne_app_api::server::sessions::forget_app(&home, id);
                vivianne_app_api::panels::clear(&home, id);
            }
            println!(
                "{} {id}. Its runs stop and its connections close.",
                if command == "disable" {
                    "Switched off"
                } else {
                    "Forgot"
                }
            );
            Ok(())
        }
        other => usage(&format!("no command {other}")),
    }
}

/// Every value after `flag`, removing them.
fn take_all(args: &mut Vec<String>, flag: &str) -> Vec<String> {
    let mut out = Vec::new();
    while let Some(at) = args.iter().position(|a| a == flag) {
        let Some(value) = args.get(at + 1).cloned() else {
            usage(&format!("{flag} needs a value"))
        };
        args.drain(at..=at + 1);
        out.push(value);
    }
    out
}

fn take_switch(args: &mut Vec<String>, flag: &str) -> bool {
    let before = args.len();
    args.retain(|a| a != flag);
    args.len() != before
}
