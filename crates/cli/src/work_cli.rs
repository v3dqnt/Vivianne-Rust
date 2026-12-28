//! `viv work`: does jobs from the person's phone (`vivianne_host::work`). On for whoever is signed in, and
//! only the user can turn it off or on: the switch lives in `~/.viv`, which no repository writes.

use std::sync::Arc;
use std::time::Duration;

use tokio::runtime::Runtime;
use vivianne_host::{services, sync, work};

const USAGE: &str = "usage: viv work [--cloud [--setup]] | on|off|status | allow <phone> | forget <phone> | \
                     share-keys <what the cloud machine printed> | export-sign-in <file>";

async fn status() -> Result<(), String> {
    let on = if work::is_on() { "on" } else { "off" };
    println!("jobs from your phones are {on}");
    let phones = work::phones(&sync::client().await?).await?;
    if phones.is_empty() {
        println!("no phone is signed in to your account yet");
    }
    for phone in phones {
        println!("  {}  {}", phone.id, phone.name);
    }
    for (id, name) in work::waiting_phones() {
        println!("waiting for your yes: {id}  {name}  (`viv work allow {id}`)");
    }
    Ok(())
}

pub(crate) async fn run(args: &[String]) -> Result<(), String> {
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => serve(None),
        ["--cloud"] => serve(Some(false)),
        // What the service gives a machine it rented comes on its standard input: it holds a key.
        ["--cloud", "--setup"] => serve(Some(true)),
        ["on"] => {
            work::turn(true)?;
            println!(
                "This computer now does jobs from your phone while Vivianne is open (or `viv work` runs).\n\
                 The jobs, their files and their results pass through your account on the service, where\n\
                 whoever runs it can read them for up to 7 days. Every phone signed in to your account can send\n\
                 them: `viv work status` lists those."
            );
            Ok(())
        }
        ["off"] => {
            work::turn(false)?;
            println!("This computer takes no more jobs from your phones.");
            Ok(())
        }
        ["status"] => status().await,
        ["allow", phone] => {
            // Said by a person at a keyboard: an agent's shell has none.
            if !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
                return Err(
                    "Type this yourself in a terminal: it is not run for anyone else.".to_owned(),
                );
            }
            work::allow_phone(phone)?;
            println!("That phone may give this computer work now. Send it again from there.");
            Ok(())
        }
        ["forget", phone] => {
            let client = sync::client().await?;
            let gone = client.forget_device(phone).await;
            gone.map_err(|e| e.to_string())?;
            println!("Nothing it sends is done any more. To use it again, sign out and in on it.");
            Ok(())
        }
        ["share-keys", ref typed @ ..] if !typed.is_empty() => {
            let (machine, names) =
                work::share_keys(&sync::client().await?, &typed.join(" ")).await?;
            println!("Sent to {machine}: {}.", names.join(", "));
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

/// A rented machine ends after this long with nothing to do.
const QUIET: Duration = Duration::from_mins(10);

/// Runs on a runtime of its own, as `viv serve` does: the engine blocks on it while starting. `cloud` is for a machine
/// in the cloud, and says whether the service rented it.
fn serve(cloud: Option<bool>) -> Result<(), String> {
    let rented = cloud == Some(true);
    if cloud.is_some() {
        // A cloud host covers parts of `/proc`, so commands could not be confined otherwise.
        vivianne_tools::confinement::allow_without_new_proc();
    }
    std::thread::spawn(move || {
        let runtime = Arc::new(Runtime::new().map_err(|e| e.to_string())?);
        services::init_headless(&runtime);
        let done = runtime.block_on(async {
            let mut setup = work::Setup::new(runtime.clone(), cloud.is_some());
            setup.say = Box::new(|text| println!("{text}"));
            let client = if rented {
                setup.leave_after = Some(QUIET);
                // Before the keys are read, so nothing else on this machine can take them from this process.
                vivianne_tools::confinement::seal_process()?;
                let given = std::io::read_to_string(std::io::stdin()).map_err(|e| e.to_string())?;
                work::settle(&given).await?
            } else {
                sync::client().await?
            };
            println!("Waiting for jobs from your phone. Ctrl+C stops.");
            if cloud.is_none() {
                // What a job adds to a conversation of this computer's reaches the phone.
                tokio::spawn(sync::keep(None));
            }
            let done = tokio::select! {
                done = work::run(client.clone(), setup) => done,
                () = crate::serve_cli::stopped() => Ok(()),
            };
            if rented {
                // Its time runs out by itself if this does not arrive.
                let _ = client.cloud_sleep().await;
            }
            done
        });
        runtime.block_on(services::shutdown());
        done
    })
    .join()
    .map_err(|_| "the worker stopped unexpectedly".to_owned())?
}
