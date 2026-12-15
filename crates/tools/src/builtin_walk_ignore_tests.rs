//! Tests for `builtin.rs`.

use super::*;

fn files_under(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    walk_files(root, usize::MAX, |p| {
        found.push(p.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
        true
    });
    found.sort();
    found
}

#[test]
fn a_search_skips_what_the_repositorys_gitignore_names_wherever_it_starts() {
    let dir = std::env::temp_dir().join(format!("viv-walk-{}", uuid::Uuid::new_v4().simple()));
    for sub in [".git", "out", "src"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    std::fs::write(dir.join(".gitignore"), "*.log\nout/\n").unwrap();
    for file in ["a.rs", "x.log", "out/b.rs", "src/c.rs", "src/d.log"] {
        std::fs::write(dir.join(file), "needle").unwrap();
    }
    let all = files_under(&dir);
    assert!(all.contains(&"a.rs".to_owned()) && all.contains(&"src/c.rs".to_owned()), "{all:?}");
    assert!(!all.iter().any(|f| f.ends_with(".log") || f.starts_with("out/")), "{all:?}");
    // Starting in a folder below the repository's top still honours the top's .gitignore.
    assert_eq!(files_under(&dir.join("src")), ["c.rs"]);
    // A folder that is ignored but searched on purpose is searched.
    assert_eq!(files_under(&dir.join("out")), ["b.rs"]);
    let _ = std::fs::remove_dir_all(&dir);
}
