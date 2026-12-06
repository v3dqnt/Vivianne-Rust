//! The `/` commands and `@` mentions of the message box.

use std::sync::Arc;

use vivianne_core::{Mode, Thinking};
use vivianne_host::chat::controller::Asked;
use vivianne_host::chat::demo::Demo;
use vivianne_tools::confinement::{SandboxMode, label};

use crate::{in_own_home, world};

#[test]
fn a_slash_command_does_what_its_control_does() {
    if !in_own_home() {
        return;
    }
    let w = world(Arc::new(Demo));
    let offered = w.chat.suggest("/pla", 4);
    assert_eq!(offered[0].label, "/plan");
    assert_eq!(offered[0].command.as_deref(), Some("/plan"));
    assert_eq!((offered[0].text.as_str(), offered[0].cursor), ("", 0));
    assert_eq!(w.chat.command("/plan"), None);
    assert_eq!(w.chat.controls().mode, Mode::Plan);
    assert_eq!(
        w.chat.command("/think-high"),
        Some(Asked::Thinking(Thinking::High))
    );
    assert_eq!(w.chat.command("/new"), Some(Asked::NewThread));
    assert_eq!(w.chat.command("/no-such"), None);
}

#[test]
fn full_access_by_command_is_asked_about_before_it_is_set() {
    if !in_own_home() {
        return;
    }
    let w = world(Arc::new(Demo));
    w.chat.set_sandbox(SandboxMode::ReadOnly);
    let full = format!(
        "/{}",
        label(SandboxMode::DangerFullAccess)
            .to_lowercase()
            .replace(' ', "-")
    );
    assert_eq!(w.chat.command(&full), Some(Asked::ConfirmFullAccess));
    assert_eq!(w.chat.controls().sandbox.as_deref(), Some("read-only"));
}

#[test]
fn a_mention_offers_the_projects_files_and_counts_the_cursor_as_the_interface_does() {
    if !in_own_home() {
        return;
    }
    let w = world(Arc::new(Demo));
    let folder = std::path::PathBuf::from(std::env::var_os("VIV_HOME").unwrap()).join("project");
    std::fs::write(folder.join("notes.md"), "x").unwrap();
    // Six UTF-16 units, seven bytes: the interface counts the first way.
    let offered = w.chat.suggest("\u{e9} @not", 6);
    let pick = offered
        .iter()
        .find(|s| s.label.contains("notes.md"))
        .expect("the file is offered");
    assert!(
        pick.text.starts_with("\u{e9} ") && pick.text.contains("notes.md"),
        "{}",
        pick.text
    );
    assert_eq!(pick.cursor, pick.text.encode_utf16().count());
}
