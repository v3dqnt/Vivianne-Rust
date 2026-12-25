//! `viv work`: does jobs from the person's phone (`vivianne_host::work`). Off until turned on, and only the user can
//! turn it on: the switch lives in `~/.viv`, which no repository writes.

use std::io::Write as _;
use std::sync::Arc;

use tokio::runtime::Runtime;
use vivianne_host::{services, sync, work};

const USAGE: &str = "usage: viv work [--cloud] | on|off|status | pair [--new|--enter] | \
                     share-keys <what the cloud machine printed> | export-sign-in <file>";

async fn pair(how: Option<&str>) -> Result<(), String> {
    let code = match how {
        None => match work::code().await {
            Some(code) => code,
            None => work::new_code().await?,
        },
        Some("--new") => work::new_code().await?,
        _ => {
            print!("Pairing code: ");
            let _ = std::io::stdout().flush();
            let mut typed = String::new();
            std::io::stdin()
                .read_line(&mut typed)
                .map_err(|e| e.to_string())?;
            work::keep(&typed).await?;
            println!("Kept. This computer does jobs for the phone that has the same code.");
            return Ok(());
        }
    };
    println!(
        "Type this in the phone app, under Settings, Your computer:\n\n  {}\n\n\
         Whoever has it, and your account, can have this computer work for them. The service never sees it.",
        work::shown(&code)
    );
    Ok(())
}

pub(crate) async fn run(args: &[String]) -> Result<(), String> {
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => serve(false),
        ["--cloud"] => serve(true),
        ["on"] => {
            work::turn(true)?;
            println!(
                "This computer now does jobs from your phone while Vivianne is open (or `viv work` runs).\n\
                 The jobs, their files and their results pass through your account on the service, where\n\
                 whoever runs it can read them for up to 7 days.\n\
                 `viv work pair` shows the code the phone needs."
            );
            Ok(())
        }
        ["off"] => {
            work::turn(false)?;
            println!("This computer takes no more jobs from your phone.");
            Ok(())
        }
        ["status"] => {
            let on = if work::is_on() { "on" } else { "off" };
            let paired = if work::code().await.is_some() {
                "has a pairing code"
            } else {
                "has no pairing code yet"
            };
            println!("jobs from the phone are {on}; this computer {paired}");
            Ok(())
        }
        ["pair"] => pair(None).await,
        ["pair", how @ ("--new" | "--enter")] => pair(Some(how)).await,
        ["share-keys", ref typed @ ..] if !typed.is_empty() => {
            let (machine, names) =
                work::share_keys(&sync::client().await?, &typed.join(" ")).await?;
            println!(
                "Sent to {machine}: {} (and the pairing code).",
                names.join(", ")
            );
            Ok(())
        }
        ["export-sign-in", file] => {
            let address = vivianne_hub_client::config::address()
                .ok_or("The saved service address may not be used.")?;
            vivianne_hub_client::config::export(&address, std::path::Path::new(file)).await?;
            println!(
                "Wrote your sign-in to {file}. It is as good as your account until it ends: put it on the cloud\n\
                 machine as agent/auth.json in its VIV_HOME, then delete this copy."
            );
            Ok(())
        }
        _ => Err(USAGE.to_owned()),
    }
}

/// Runs on a runtime of its own, as `viv serve` does: the engine blocks on it while starting.
fn serve(cloud: bool) -> Result<(), String> {
    std::thread::spawn(move || {
        let runtime = Arc::new(Runtime::new().map_err(|e| e.to_string())?);
        services::init_headless(&runtime);
        let done = runtime.block_on(async {
            let mut setup = work::Setup::new(runtime.clone(), cloud);
            setup.say = Box::new(|text| println!("{text}"));
            let client = sync::client().await?;
            println!("Waiting for jobs from your phone. Ctrl+C stops.");
            tokio::select! {
                done = work::run(client, setup) => done,
                () = crate::serve_cli::stopped() => Ok(()),
            }
        });
        runtime.block_on(services::shutdown());
        done
    })
    .join()
    .map_err(|_| "the worker stopped unexpectedly".to_owned())?
}
