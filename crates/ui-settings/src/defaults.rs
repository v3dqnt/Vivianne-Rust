//! What Settings starts from: the app's own defaults and catalogs (shortcuts, limits, optional
//! components, coding agents, starter models). Nothing here pretends to be the user's data; what
//! the user has (keys, memory, skills...) is read from where it is kept, and is empty until then.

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
    v.limits = vivianne_ui_base::settings::reliability::limits_in(&serde_json::Value::Null);
}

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

