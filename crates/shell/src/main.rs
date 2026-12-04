//! The native Vivianne app.
//!
//! Set `VIV_MODEL` plus a provider key to chat for real (see
//! `vivianne_providers::env`), or `VIV_DEMO=1` for an offline canned reply.

mod app;

// What every screen stands on lives in its own crate; the names stay as they were, so `crate::theme` still reads.
pub(crate) use vivianne_ui_usage as usage;
pub(crate) use vivianne_ui_base::{assets, backend, brand, confirm, demo, diff_view, notify, pair, perf, requests, theme, ui_state};
pub(crate) use vivianne_ui_git as git;
pub(crate) use vivianne_ui_chat as chat;
pub(crate) use vivianne_ui_chat::agent_setup;
pub(crate) use vivianne_ui_explore as explore;
pub(crate) use vivianne_ui_settings as settings;
pub(crate) use vivianne_ui_characters as characters;
pub(crate) use vivianne_ui_signin as signin;
pub(crate) use vivianne_ui_panels as panels;
pub(crate) use vivianne_ui_home as home;

use std::sync::Arc;

use gpui_kit::component::TitleBar;
use gpui_kit::prelude::*;
use gpui_kit::{Bounds, WindowBackgroundAppearance, WindowBounds, WindowOptions, px, size};
use tokio::runtime::Runtime;

use app::AppView;

fn main() {
    // Before anything else: a start as the sandbox runner does only that.
    vivianne_tools::confinement::run_sandbox_helper_if_asked();
    // First, so a panic anywhere after this leaves a crash record.
    vivianne_telemetry::install_panic_hook(env!("CARGO_PKG_VERSION"));
    // The agent and its HTTP calls need tokio; the UI runs on GPUI's own executor.
    let runtime = match Runtime::new() {
        Ok(runtime) => Arc::new(runtime),
        Err(error) => {
            eprintln!("vivianne: cannot start the async runtime: {error}");
            std::process::exit(1);
        }
    };
    backend::init(&runtime);
    vivianne_telemetry::track(
        "app.start",
        serde_json::json!({ "version": env!("CARGO_PKG_VERSION"), "os": std::env::consts::OS }),
    );
    let workspace = match std::env::current_dir() {
        Ok(dir) => dir,
        Err(error) => {
            eprintln!("vivianne: cannot read the current folder: {error}");
            std::process::exit(1);
        }
    };

    // Icons are looked up by path (Iconoir over the Kit's set), so the app must register the source.
    // Every icon of the catalog: the Files tab picks one per file type.
    let assets = assets::Assets::new();
    gpui_kit::application().with_assets(assets).run(move |cx| {
        gpui_kit::init(cx);
        // The typeface is registered before the theme asks for it by name.
        if let Err(why) = cx.text_system().add_fonts(assets::fonts()) {
            vivianne_core::debuglog::log("app", format!("could not load the typeface: {why}"));
        }
        backend::flush_on_quit(cx);
        // A few hundred bytes, read before the first paint so it is not drawn in colours the person turned off.
        vivianne_ui_base::appearance::restore();
        // The sidebar's side and the keys are read before the first paint, as the appearance is.
        vivianne_ui_base::layout_prefs::restore();
        theme::apply(cx);
        vivianne_ui_base::motion::follow_system(cx);
        let layout = vivianne_ui_base::layout_prefs::get();
        vivianne_ui_base::shortcuts::bind(cx, &vivianne_ui_base::layout_prefs::Layout::default(), &layout);
        let bounds = Bounds::centered(None, size(px(1100.0), px(680.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_background: WindowBackgroundAppearance::Opaque,
            ..TitleBar::window_options()
        };
        let opened = gpui_kit::open_window(options, cx, |window, cx| {
            theme::follow_system(window, cx);
            cx.new(|cx| AppView::new(runtime, workspace, window, cx))
        });
        if let Err(error) = opened {
            eprintln!("vivianne: cannot open the window: {error}");
            cx.quit();
            return;
        }
        cx.activate(true);
    });
}

#[cfg(test)]
mod key_tests {
    /// Changed from counting two hard-coded bindings: the table is now the shared list, and every default in it must
    /// read, since a keystroke the window cannot read is refused at startup instead.
    #[test]
    fn every_shortcut_can_be_read() {
        for def in vivianne_ui_base::shortcuts::CATALOG {
            assert!(
                vivianne_ui_base::shortcuts::chord(def.default, "ctrl").is_ok(),
                "{} default {}",
                def.id,
                def.default
            );
        }
    }
}
