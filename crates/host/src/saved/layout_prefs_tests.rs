//! The sidebar's side, saved in its own small file. Every test uses a file of its own under the temporary folder, so
//! none of them reads or writes the real `~/.viv`.

use super::*;

/// Saves a side as the Settings page does: what was saved stays, only the side changes.
fn set_side_at(path: &std::path::Path, side: Side) -> Result<(), String> {
    let mut layout = read_at(path);
    layout.sidebar_side = side;
    write_at(path, &layout)
}

fn temp_file(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("viv-layout-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temporary folder");
    let path = dir.join("viv-layout.json");
    let _ = std::fs::remove_file(&path);
    path
}

#[test]
fn nothing_saved_puts_the_sidebar_on_the_left() {
    let path = temp_file("nothing");
    assert_eq!(read_at(&path).sidebar_side, Side::Left);
}

#[test]
fn a_chosen_side_is_saved_and_read_back() {
    let path = temp_file("chosen");
    set_side_at(&path, Side::Right).expect("saved");
    assert_eq!(read_at(&path).sidebar_side, Side::Right);
    set_side_at(&path, Side::Left).expect("saved");
    assert_eq!(read_at(&path).sidebar_side, Side::Left);
}

#[test]
fn a_side_this_build_cannot_read_falls_back_alone() {
    let path = temp_file("unreadable");
    std::fs::write(
        &path,
        r#"{"sidebar_side":"top","shortcuts":{"chat.new":"Mod+Shift+M"}}"#,
    )
    .expect("written");
    let layout = read_at(&path);
    assert_eq!(layout.sidebar_side, Side::Left);
    assert_eq!(
        layout.shortcuts.get("chat.new").map(String::as_str),
        Some("Mod+Shift+M"),
        "the other saved value is kept"
    );
}

#[test]
fn a_broken_file_is_the_same_as_an_empty_one() {
    let path = temp_file("broken");
    std::fs::write(&path, "not json").expect("written");
    assert_eq!(read_at(&path), Layout::default());
}

#[test]
fn choosing_the_side_keeps_the_saved_shortcuts() {
    let path = temp_file("keeps");
    std::fs::write(&path, r#"{"shortcuts":{"chat.new":"Mod+Shift+M"}}"#).expect("written");
    set_side_at(&path, Side::Right).expect("saved");
    let layout = read_at(&path);
    assert_eq!(layout.sidebar_side, Side::Right);
    assert_eq!(
        layout.shortcuts.get("chat.new").map(String::as_str),
        Some("Mod+Shift+M")
    );
}

#[test]
fn the_sidebar_comes_first_in_the_window_only_on_the_left() {
    assert!(Side::Left.sidebar_first());
    assert!(!Side::Right.sidebar_first());
}

#[test]
fn a_side_is_read_from_its_saved_word() {
    assert_eq!(Side::parse("left"), Some(Side::Left));
    assert_eq!(Side::parse("right"), Some(Side::Right));
    assert_eq!(Side::parse("Right"), None);
}
