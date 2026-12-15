//! Tests for `evolve.rs`.

use super::*;

#[test]
fn gate_routes_by_similarity_and_loosens_with_density() {
    assert_eq!(route(None, 0.8), Route::Add);
    assert_eq!(route(Some(("a", 0.97)), 0.8), Route::Noop("a".into()));
    assert_eq!(route(Some(("a", 0.5)), 0.8), Route::Add);
    assert_eq!(route(Some(("a", 0.85)), 0.8), Route::Review);
    assert!((add_threshold(0) - 0.80).abs() < 1e-6);
    assert!(add_threshold(500) < add_threshold(50));
    assert!(add_threshold(100_000) >= ADD_SIM_FLOOR);
}

#[test]
fn profile_changes_by_delta_and_keeps_the_rest() {
    let bullets = profile_bullets("# Profile\n- Uses pnpm\n- Prefers dark mode\n* Works in Rust");
    assert_eq!(
        bullets,
        vec!["Uses pnpm", "Prefers dark mode", "Works in Rust"]
    );
    let ops: Vec<serde_json::Value> = serde_json::from_str(
        r#"[{"op":"edit","n":2,"text":"Prefers light mode"},{"op":"remove","n":1},{"op":"add","text":"Writes papers in LaTeX"},{"op":"remove","n":99}]"#,
    )
    .unwrap();
    let out = apply_profile_delta(&bullets, &ops);
    assert_eq!(
        out,
        vec![
            "Prefers light mode",
            "Works in Rust",
            "Writes papers in LaTeX"
        ]
    );
}

#[test]
fn user_statements_outrank_inferences() {
    assert!(user_stated("fact") && user_stated("instruction"));
    assert!(!user_stated("persona") && !user_stated("auto"));
}
