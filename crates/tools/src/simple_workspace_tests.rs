//! Tests for `simple.rs`.

use super::*;

fn ws() -> Workspace {
    Workspace::new(&std::env::temp_dir().join("viv-ws"))
}

#[test]
fn relative_paths_stay_inside() {
    assert!(ws().resolve("src/a.rs").unwrap().ends_with("src/a.rs"));
    assert!(ws().resolve("./x/../y").unwrap().ends_with("y"));
}

#[test]
fn parent_escapes_are_refused() {
    assert!(ws().resolve("../secret").is_err());
    assert!(ws().resolve("a/../../secret").is_err());
}

#[test]
fn absolute_paths_outside_are_refused() {
    let outside = std::env::temp_dir().join("elsewhere");
    assert!(ws().resolve(outside.to_str().unwrap()).is_err());
}

#[test]
fn display_is_relative_with_forward_slashes() {
    let w = ws();
    assert_eq!(w.display(&w.root().join("src").join("a.rs")), "src/a.rs");
    assert_eq!(w.display(w.root()), ".");
}
