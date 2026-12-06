//! Shortcuts: how a typed chord is read, what the table holds and what is refused. The saved file is always a
//! temporary one.

use super::super::layout_prefs::{self, Layout};
use super::*;

const WINDOWS: &str = "ctrl";
const MAC: &str = "cmd";

fn temp_file(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("viv-shortcuts-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temporary folder");
    let path = dir.join("viv-layout.json");
    let _ = std::fs::remove_file(&path);
    path
}

fn keys_of(layout: &Layout, id: &str) -> String {
    table(layout)
        .into_iter()
        .find(|row| row.id == id)
        .map(|row| row.keys)
        .expect("a row with that id")
}

#[test]
fn mod_is_ctrl_on_windows_and_cmd_on_a_mac() {
    assert_eq!(
        chord("Mod+Shift+N", WINDOWS).expect("reads").keystroke(),
        "ctrl-shift-n"
    );
    assert_eq!(chord("Mod+,", MAC).expect("reads").keystroke(), "cmd-,");
}

#[test]
fn a_chord_is_read_in_any_case_and_order_and_kept_in_one_form() {
    let read = chord("shift+mod+n", WINDOWS).expect("reads");
    assert_eq!(read.canonical(), "Mod+Shift+N");
    assert_eq!(read.keystroke(), "ctrl-shift-n");
}

#[test]
fn a_function_key_needs_no_modifier() {
    assert_eq!(chord("F5", WINDOWS).expect("reads").keystroke(), "f5");
}

#[test]
fn an_empty_or_unfinished_chord_is_refused() {
    assert!(chord("", WINDOWS).is_err());
    assert!(chord("Mod+", WINDOWS).is_err());
    assert!(chord("Mod", WINDOWS).is_err());
}

#[test]
fn a_bare_letter_is_refused_so_typing_is_never_taken_over() {
    let why = chord("N", WINDOWS).expect_err("refused");
    assert!(why.contains("Start with"), "{why}");
}

#[test]
fn a_shift_only_chord_is_refused() {
    assert!(chord("Shift+N", WINDOWS).is_err());
}

#[test]
fn an_unknown_word_is_refused_and_named() {
    let why = chord("Mod+Hyper+B", WINDOWS).expect_err("refused");
    assert!(why.contains("Hyper"), "{why}");
    assert!(chord("Mod+Q2", WINDOWS).is_err());
}

#[test]
fn a_modifier_given_twice_is_refused() {
    assert!(
        chord("Mod+Ctrl+B", WINDOWS).is_err(),
        "Mod and Ctrl are both Ctrl on Windows"
    );
    assert!(chord("Ctrl+Ctrl+B", WINDOWS).is_err());
}

#[test]
fn the_keys_used_for_editing_text_are_refused() {
    let why = chord("Mod+A", WINDOWS).expect_err("refused");
    assert!(why.contains("text"), "{why}");
    assert!(chord("Mod+Left", WINDOWS).is_err());
    assert!(chord("Mod+A", MAC).is_err());
}

#[test]
fn every_default_in_the_table_reads() {
    for def in CATALOG {
        assert!(
            chord(def.default, WINDOWS).is_ok(),
            "{} default {}",
            def.id,
            def.default
        );
    }
}

#[test]
fn the_terminal_toggle_is_in_the_table_on_mod_j() {
    assert_eq!(keys_of(&Layout::default(), "terminal.toggle"), "Mod+J");
    assert_eq!(
        chord("Mod+J", WINDOWS).expect("reads").keystroke(),
        "ctrl-j"
    );
}

#[test]
fn a_saved_change_is_what_the_table_shows_and_a_reset_brings_the_default_back() {
    let path = temp_file("change");
    set_keys_at(&path, "chat.new", "Ctrl+Alt+K").expect("saved");
    assert_eq!(
        keys_of(&layout_prefs::read_at(&path), "chat.new"),
        "Ctrl+Alt+K"
    );
    reset_at(&path, "chat.new").expect("reset");
    assert_eq!(
        keys_of(&layout_prefs::read_at(&path), "chat.new"),
        "Mod+Shift+N"
    );
}

#[test]
fn a_key_already_used_by_another_row_is_refused_and_the_old_key_is_kept() {
    let path = temp_file("taken");
    let why = set_keys_at(&path, "chat.new", "Mod+B").expect_err("refused");
    assert!(why.contains("Show or hide the sidebar"), "{why}");
    assert_eq!(
        keys_of(&layout_prefs::read_at(&path), "chat.new"),
        "Mod+Shift+N"
    );
}

#[test]
fn an_invalid_chord_is_refused_and_the_file_is_not_written() {
    let path = temp_file("invalid");
    assert!(set_keys_at(&path, "chat.focus", "Mod+").is_err());
    assert!(!path.exists(), "nothing was saved");
}

#[test]
fn an_unknown_row_is_refused() {
    let path = temp_file("unknown");
    assert!(set_keys_at(&path, "no.such.row", "Mod+K").is_err());
}

#[test]
fn a_saved_key_that_clashes_by_hand_falls_back_to_that_rows_default_only() {
    let path = temp_file("clash");
    std::fs::write(&path, r#"{"shortcuts":{"chat.new":"Mod+B"}}"#).expect("written");
    let layout = layout_prefs::read_at(&path);
    assert_eq!(keys_of(&layout, "chat.new"), "Mod+Shift+N");
    assert_eq!(keys_of(&layout, "sidebar.toggle"), "Mod+B");
}
