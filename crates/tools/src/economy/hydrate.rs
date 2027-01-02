//! The source lines a failure names, so the model does not read the file to see them.
//!
//! Finds `file:line` in what a command printed (rustc, tsc, Python, and the common `file:line:col:` form), and returns
//! a few lines around each of the first sites inside the project. Files that look private are never shown.

use std::fmt::Write as _;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use super::budget::clip;

/// How many sites are shown at most.
pub const MAX_SITES: usize = 3;
/// Lines shown each side of a site.
pub const RADIUS: usize = 2;
const MAX_FILE_BYTES: u64 = 512 * 1024;
const MAX_LINE_CHARS: usize = 160;
/// With less room than this the block is not worth adding.
const MIN_ROOM: usize = 140;

static PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"-->\s+(\S+?):(\d+):\d+",
        r#"File "([^"]+)", line (\d+)"#,
        r"([^\s()]+)\((\d+),\d+\)\s*:",
        r"(?:^|[\s(])((?:[A-Za-z]:)?[\w./\\-]+\.[A-Za-z0-9]{1,6}):(\d+)(?::\d+)?",
    ]
    .iter()
    .filter_map(|p| Regex::new(p).ok())
    .collect()
});

/// `(path, line)` for each place `text` names, in the order it names them, each once.
#[must_use]
pub fn sites(text: &str) -> Vec<(String, usize)> {
    let mut found: Vec<(usize, String, usize)> = Vec::new();
    for pattern in PATTERNS.iter() {
        for caps in pattern.captures_iter(text) {
            let (Some(whole), Some(path), Some(line)) = (caps.get(0), caps.get(1), caps.get(2))
            else {
                continue;
            };
            let Ok(line) = line.as_str().parse::<usize>() else {
                continue;
            };
            found.push((whole.start(), path.as_str().to_owned(), line));
        }
    }
    found.sort_by_key(|(at, _, _)| *at);
    let mut seen = Vec::new();
    for (_, path, line) in found {
        if !seen.contains(&(path.clone(), line)) {
            seen.push((path, line));
        }
    }
    seen
}

fn private(name: &str) -> bool {
    let low = name.to_lowercase();
    low.starts_with(".env")
        || matches!(
            std::path::Path::new(&low)
                .extension()
                .and_then(|e| e.to_str()),
            Some("pem" | "key")
        )
        || low.starts_with("id_rsa")
        || low.starts_with("id_ed25519")
        || low.contains("secret")
        || low.contains("credential")
}

/// The source around the first [`MAX_SITES`] sites `text` names inside `root`, in at most `budget` bytes; `None` when
/// there is nothing to show or too little room.
#[must_use]
pub fn block(root: &Path, text: &str, budget: usize) -> Option<String> {
    if budget < MIN_ROOM {
        return None;
    }
    let root = std::fs::canonicalize(root).ok()?;
    let mut out = String::new();
    let mut shown = 0;
    for (path, line) in sites(text) {
        if shown == MAX_SITES {
            break;
        }
        let given = Path::new(&path);
        let joined = if given.is_absolute() {
            given.to_path_buf()
        } else {
            root.join(given)
        };
        let Ok(real) = std::fs::canonicalize(&joined) else {
            continue;
        };
        if !real.starts_with(&root)
            || real
                .file_name()
                .and_then(|n| n.to_str())
                .is_none_or(private)
        {
            continue;
        }
        let Ok(meta) = std::fs::metadata(&real) else {
            continue;
        };
        if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(&real) else {
            continue;
        };
        let lines: Vec<&str> = source.lines().collect();
        if line == 0 || line > lines.len() {
            continue;
        }
        let from = line.saturating_sub(RADIUS).max(1);
        let to = (line + RADIUS).min(lines.len());
        let mut piece = format!("{path}:{line}\n");
        for n in from..=to {
            let mark = if n == line { '>' } else { ' ' };
            let _ = writeln!(
                piece,
                "{mark}{n:>5} | {}",
                clip(lines[n - 1], MAX_LINE_CHARS)
            );
        }
        if out.len() + piece.len() + 40 > budget {
            break;
        }
        out.push_str(&piece);
        shown += 1;
    }
    (shown > 0).then(|| format!("source at the failing lines:\n{}", out.trim_end()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_places_each_tool_names() {
        let text = "error[E0308]: x\n --> src/a.rs:12:5\nsrc/b.ts(7,3): error TS2322\n  File \"c/d.py\", line 40, in f\nlib/e.go:9:2: undefined";
        let found = sites(text);
        assert_eq!(
            found,
            vec![
                ("src/a.rs".to_owned(), 12),
                ("src/b.ts".to_owned(), 7),
                ("c/d.py".to_owned(), 40),
                ("lib/e.go".to_owned(), 9),
            ]
        );
    }

    #[test]
    fn shows_source_inside_the_project_only_and_never_private_files() {
        let dir = std::env::temp_dir().join(format!("viv-hydrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("src/a.rs"),
            "one\ntwo\nthree\nfour\nfive\nsix\nseven\n",
        )
        .unwrap();
        std::fs::write(dir.join(".env"), "KEY=abc\nKEY2=def\n").unwrap();
        let outside =
            std::env::temp_dir().join(format!("viv-hydrate-out-{}.txt", std::process::id()));
        std::fs::write(&outside, "secret\nsecret\n").unwrap();
        let text = format!(
            "--> src/a.rs:4:1\n--> .env:1:1\n--> ../{}:1:1\n--> {}:1:1",
            outside.file_name().unwrap().to_string_lossy(),
            outside.display()
        );
        let out = block(&dir, &text, 2000).unwrap();
        assert!(
            out.contains(">    4 | four") && out.contains("    2 | two"),
            "{out}"
        );
        assert!(!out.contains("KEY") && !out.contains("secret"), "{out}");
        assert!(block(&dir, &text, 50).is_none());
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_file(&outside);
    }
}
