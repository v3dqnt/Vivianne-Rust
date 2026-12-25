//! `viv sync`: saved conversations and memories kept the same on a person's devices (`vivianne_hub_client::sync`). Off until
//! turned on, and only the user can turn it on: the switch lives in `~/.viv`, which no repository writes.

use vivianne_host::sync;
use vivianne_hub_client::sync::Report;
use vivianne_hub_client::usage::Row;

fn show_usage(rows: &[Row]) {
    println!(
        "{:<10}  {:<40} {:>8} {:>11} {:>11} {:>10}",
        "day", "model", "requests", "in", "out", "USD"
    );
    for r in rows {
        #[allow(clippy::cast_precision_loss)]
        let dollars = r.cost_micros as f64 / 1e6;
        let more = if r.cost_partial { "+" } else { "" };
        println!(
            "{:<10}  {:<40} {:>8} {:>11} {:>11} {:>9.4}{more}",
            r.day, r.model, r.requests, r.input, r.output, dollars
        );
    }
}

fn say(report: &Report) {
    println!(
        "fetched {}, sent {}, kept both versions of {}",
        report.pulled.len(),
        report.pushed.len(),
        report.kept_both.len()
    );
    for (id, why) in &report.skipped {
        println!("not synced: {id}: {why}");
    }
}

pub(crate) async fn run(args: &[String]) -> Result<(), String> {
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["on"] => {
            sync::turn_on()?;
            println!(
                "Sync is on. Conversations you have from now on are sent, with everything in them, tool output\n\
                 included, to your account on the service, where whoever runs it can read them.\n\
                 Tokens and cost per day and model are sent too.\n\
                 What Vivianne remembers of you, and of the projects where memory is on, is kept there as well.\n\
                 `viv sync all` sends the older conversations too."
            );
        }
        ["off"] => {
            sync::turn_off()?;
            println!("Sync is off. What was already sent stays until you delete it.");
        }
        ["status"] => println!("sync is {}", if sync::is_on() { "on" } else { "off" }),
        ["now" | "all"] => {
            println!(
                "Close this conversation in the desktop app first, or its next turn replaces what is fetched."
            );
            let workspace = std::env::current_dir().map_err(|e| e.to_string())?;
            let workspace = workspace.display().to_string();
            say(&sync::sync_now(workspace, None, args[0] == "all", true).await?);
        }
        ["usage"] => show_usage(
            &sync::client()
                .await?
                .usage()
                .await
                .map_err(|e| e.to_string())?,
        ),
        ["delete", id] => {
            sync::client()
                .await?
                .delete_thread(id)
                .await
                .map_err(|e| e.to_string())?;
            println!("deleted from the service; the copies on your devices stay");
        }
        _ => {
            return Err(
                "usage: viv sync on|off|status|now|all|usage|delete <thread id>".to_owned(),
            );
        }
    }
    Ok(())
}
