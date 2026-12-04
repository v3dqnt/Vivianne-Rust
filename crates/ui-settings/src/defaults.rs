//! What Settings starts from: the app's own defaults and catalogs (shortcuts, limits, optional
//! components, coding agents, starter models). Nothing here pretends to be the user's data; what
//! the user has (keys, memory, skills...) is read from where it is kept, and is empty until then.

use vivianne_runtime::config::stored::{
    DEFAULT_MAX_ACTIVE_SUBAGENTS, DEFAULT_SHELL_TIMEOUT_SECS, MAX_ACTIVE_RANGE, SHELL_TIMEOUT_RANGE,
};

use super::values::*;

/// Fill `values` with the defaults. Called once when Settings opens.
pub fn fill(v: &mut Values) {
    crate::pages::appearance::show(v, vivianne_ui_base::appearance::get());
    v.robot_scale = 1.0;
    v.robot_move = "busy".into();
    v.search_provider = "auto".into();
    v.guides_repo = "https://github.com/v3dqnt/vivianne-guides".into();
    v.remember_across_sessions = true;
    v.auto_consolidate = true;
    v.auto_extract = true;
    v.refuse_secrets = true;
    v.cloud_prefer = "local".into();
    reliability(v);
    layout(v);
    components(v);
}

fn reliability(v: &mut Values) {
    v.retry_transient = true;
    v.limits = vec![
        Limit {
            id: "shellTimeoutSecs".into(),
            label: "Shell command timeout".into(),
            unit: "seconds".into(),
            min: SHELL_TIMEOUT_RANGE.0 as f64,
            max: SHELL_TIMEOUT_RANGE.1 as f64,
            default: DEFAULT_SHELL_TIMEOUT_SECS as f64,
            value: DEFAULT_SHELL_TIMEOUT_SECS as f64,
            hint: String::new(),
        },
        Limit {
            id: "maxActiveSubagents".into(),
            label: "Subagents at once".into(),
            unit: "agents".into(),
            min: MAX_ACTIVE_RANGE.0 as f64,
            max: MAX_ACTIVE_RANGE.1 as f64,
            default: DEFAULT_MAX_ACTIVE_SUBAGENTS as f64,
            value: DEFAULT_MAX_ACTIVE_SUBAGENTS as f64,
            hint: "How many subagents may work at the same time. Each is a full agent \
                   run, so more of them use more of your plan and your machine."
                .into(),
        },
    ];
}

/// The sidebar's side and the shortcut rows as the person left them; the list of rows is the shell's own, in
/// `vivianne_ui_base::shortcuts`.
fn layout(v: &mut Values) {
    let saved = vivianne_ui_base::layout_prefs::get();
    v.sidebar_side = match saved.sidebar_side {
        vivianne_ui_base::layout_prefs::Side::Left => "left",
        vivianne_ui_base::layout_prefs::Side::Right => "right",
    }
    .into();
    v.shortcuts = vivianne_ui_base::shortcuts::table(&saved)
        .into_iter()
        .map(|row| Shortcut {
            id: row.id.into(),
            label: row.label.into(),
            group: row.group.into(),
            default_keys: row.default.into(),
            keys: row.keys,
        })
        .collect();
}

fn components(v: &mut Values) {
    let comp = |id: &str, name: &str, size: &str, desc: &str, installed: bool| ComponentEntry {
        id: id.into(),
        name: name.into(),
        size: size.into(),
        desc: desc.into(),
        installed,
        running: false,
        progress: None,
        note: None,
    };
    v.components = vec![
        comp(
            "camoufox",
            "Browser engine (Camoufox)",
            "~300 MB",
            "for web browsing, previews, and search",
            false,
        ),
        comp(
            "docker",
            "Docker Desktop",
            "~500 MB",
            "for running untrusted code in a sandbox",
            false,
        ),
        comp(
            "parakeet",
            "Parakeet TDT 0.6B",
            "~628 MB",
            "Viv Instant's most accurate voice model, on-device",
            false,
        ),
    ];
}

