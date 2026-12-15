//! Tests for `collab.rs`.

#[test]
fn a_partners_build_scripts_and_config_wait_for_the_person_and_ordinary_files_do_not() {
    for path in [
        "build.rs",
        "crates/x/build.rs",
        ".cargo/config.toml",
        "package.json",
        "app/vite.config.ts",
        ".envrc",
        "scripts/a.sh",
        ".github/workflows/ci.yml",
        "AGENTS.md",
    ] {
        assert!(super::runs_code(path), "{path}");
    }
    for path in ["src/main.rs", "README.md", "docs/a.md", "app/src/App.tsx"] {
        assert!(!super::runs_code(path), "{path}");
    }
}
