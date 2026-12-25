//! The app's services that live outside any window (keys, ChatGPT sign-in, coding agents), opened once at start.

use std::sync::{Arc, OnceLock};

use tokio::runtime::{Handle, Runtime};
use vivianne_ai::events::Events;
use vivianne_ai::inference::usage_store;
use vivianne_ai::providers::Hub;
use vivianne_providers::acp::Acp;

pub struct Services {
    handle: Handle,
    /// The service registry the provider layer and memory use to find the keys.
    pub events: Events,
    pub hub: Arc<Hub>,
    /// The coding agents that are running.
    pub acp: Arc<Acp>,
}

impl std::fmt::Debug for Services {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Services").finish_non_exhaustive()
    }
}

impl Services {
    /// The runtime the services run on.
    #[must_use]
    pub fn handle(&self) -> &Handle {
        &self.handle
    }
}

static SERVICES: OnceLock<Services> = OnceLock::new();

/// Opens the services. Call once, before the window.
pub fn init(runtime: &Runtime) {
    start(runtime, true);
}

/// The same for a program with no desktop, such as `viv serve`: nothing listens on the network, no other machine is
/// called, and neither the screen nor a browser is taken over.
pub fn init_headless(runtime: &Runtime) {
    start(runtime, false);
}

fn start(runtime: &Runtime, desktop: bool) {
    let events = Events::new();
    let hub = runtime.block_on(Hub::start(&events));
    // The MCP servers added in an earlier session reconnect in the background, so a slow one holds nothing up.
    runtime.spawn(async {
        vivianne_tools::mcp::restore_servers(vivianne_tools::mcp::load_persisted_configs().await)
            .await
    });
    if desktop {
        // Multiplayer listens from the start, so a partner can connect without this side doing anything. It needs the
        // network; without it, pairing is simply unavailable.
        runtime.spawn(async {
            let _ = vivianne_multiplayer::Multiplayer::start(std::sync::Arc::new(
                crate::pairing::PairedProjects,
            ))
            .await;
        });
        // Computer use, when the person turned it on: its server connects in the background. A failure (the program is
        // gone, say) leaves it off and is shown on its Settings page.
        runtime.spawn(async {
            if let Err(e) = vivianne_tools::computer::apply().await {
                vivianne_core::debuglog::log("app", format!("computer use: {e}"));
            }
        });
        runtime.spawn(async {
            if let Err(e) = vivianne_tools::browser::apply().await {
                vivianne_core::debuglog::log("app", format!("browser: {e}"));
            }
        });
    }
    runtime.spawn(async {
        vivianne_core::debuglog::log("app", "services started");
    });
    // The micro-app API listens from the start (127.0.0.1 only; every app still needs the person's approval), unless
    // `VIV_APPS=0`, or `viv apps serve` is already serving it.
    if desktop && std::env::var("VIV_APPS").as_deref() != Ok("0") {
        runtime.spawn(async {
            let Ok(home) = vivianne_ai::paths::viv_home() else {
                return;
            };
            let stop = tokio_util::sync::CancellationToken::new();
            let served = vivianne_remote::apps::serve(&home, 0, stop, |addr| {
                vivianne_core::debuglog::log("app", format!("app API on ws://{addr}"));
            })
            .await;
            if let Err(e) = served {
                vivianne_core::debuglog::log("app", format!("app API: {e}"));
            }
        });
    }
    // Ledgers of tasks that ended a month ago are not kept.
    runtime.spawn(async { vivianne_runtime::ledger::prune(30) });
    // Usage is kept in memory and written on a timer, so the last of a session is not lost to a crash.
    runtime.spawn(usage_store::flush_periodically());
    vivianne_tools::reflect::set_enabled(vivianne_providers::env::reflect_on_use_in(
        &vivianne_ai::host::settings_blocking(),
    ));
    // Tools improve from their recorded mistakes while the app is idle, when the person turned that on.
    runtime.spawn(crate::tuning::run());
    let _ = SERVICES.set(Services {
        handle: runtime.handle().clone(),
        events,
        hub,
        acp: Arc::new(Acp::new()),
    });
    // The saved machines connect in the background; a machine that is down never holds anything up.
    if desktop {
        sync_machines();
    }
}

/// Brings the links to the saved machines in line with the catalog (after it changed, and at start).
pub fn sync_machines() {
    let Some(services) = get() else { return };
    match vivianne_remote::catalog::Catalog::load() {
        Ok(catalog) => vivianne_remote::client::Hub::global().sync(&catalog, &services.handle),
        Err(_) => {
            // An unreadable catalog leaves the current links as they are; the Machines page says so.
        }
    }
}

#[must_use]
pub fn get() -> Option<&'static Services> {
    SERVICES.get()
}

/// Starts memory's background tidying for these project folders: it runs while nothing is working.
pub fn start_memory(projects: Vec<String>) {
    let Some(services) = get() else { return };
    let _entered = services.handle.enter();
    vivianne_memory::sleep::start(services.events.clone(), projects);
}

/// Opens the command bar (a shortcut that works from any program) once, if computer use is on. Another copy already
/// holding the shortcut, such as `viv computer bar`, leaves this one without a bar rather than failing anything.
pub fn start_bar() {
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let Some(services) = get() else { return };
    if !vivianne_tools::computer::enabled()
        || STARTED.swap(true, std::sync::atomic::Ordering::SeqCst)
    {
        return;
    }
    let runtime = services.handle.clone();
    std::thread::spawn(move || {
        if let Err(why) =
            vivianne_runtime::bar::run_forever(&vivianne_tools::computer::shortcut(), runtime)
        {
            vivianne_core::debuglog::log("app", format!("command bar not started: {why}"));
        }
    });
}

/// Starts a dev server. It is a child process watched by tasks on the async runtime, so it is started with that
/// runtime entered.
pub fn start_dev_server(id: &str, cwd: &str, command: &str) -> Result<(), String> {
    let services = get().ok_or("The background services did not start.")?;
    let _entered = services.handle.enter();
    vivianne_tools::dev_server::DEV_SERVERS.start(id, cwd, command)
}

/// Names the `viv-sandbox-run` program shipped beside an app that cannot be its own runner. `false` if it is not
/// there, and confined commands are then refused on Windows.
pub fn use_sandbox_helper(program: std::path::PathBuf) -> bool {
    vivianne_tools::confinement::use_sandbox_helper(program)
}

/// What has to happen before the program ends: a dev server started from the app would otherwise outlive it, and
/// usage still in memory would be lost.
pub async fn shutdown() {
    vivianne_tools::dev_server::DEV_SERVERS.stop_all();
    vivianne_tools::mcp::shutdown_all().await;
    usage_store::flush_all().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_there_before_init_and_starting_a_dev_server_says_why() {
        assert!(get().is_none());
        assert_eq!(
            start_dev_server("a", ".", "x"),
            Err("The background services did not start.".to_owned())
        );
    }
}

/// Has every panic written to `~/.viv/agent/crashes/` before the process goes on, so a crash leaves evidence. Once.
pub fn install_crash_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| vivianne_telemetry::install_panic_hook(env!("CARGO_PKG_VERSION")));
}

/// Writes down a failure the interface caught (an uncaught error, an unhandled rejection, a failing exit).
pub fn record_crash(message: &str, location: &str, backtrace: &str) {
    vivianne_telemetry::record_crash(message, location, backtrace);
}
