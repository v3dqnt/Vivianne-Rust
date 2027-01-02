//! A source file's symbols with their line ranges, from its own text (no language server, no model).
//!
//! Line-based and approximate: it finds the usual declarations (functions, types, classes, headings) and where each
//! one ends, so a model can see the shape of a file in a few lines and then read exactly the range it needs. A file
//! type it does not know gives no symbols; the caller says so rather than guessing.

use std::fmt::Write as _;
use std::sync::LazyLock;

use regex::Regex;

/// How far a body is searched for its closing brace.
const MAX_BODY_LINES: usize = 3000;
/// A signature that has not opened its body within this many lines is taken to be one line.
const MAX_SIGNATURE_LINES: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub kind: &'static str,
    pub name: String,
    /// First and last line, 1-based and inclusive.
    pub start: usize,
    pub end: usize,
    /// How many symbols contain this one.
    pub depth: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Rust,
    Script,
    Python,
    Go,
    Jvm,
    Markdown,
}

fn family(path: &str) -> Option<Family> {
    let ext = path.rsplit('.').next()?.to_lowercase();
    Some(match ext.as_str() {
        "rs" => Family::Rust,
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts" => Family::Script,
        "py" | "pyi" => Family::Python,
        "go" => Family::Go,
        "java" | "kt" | "kts" | "cs" | "swift" => Family::Jvm,
        "md" | "mdx" => Family::Markdown,
        _ => return None,
    })
}

#[allow(clippy::expect_used)] // the patterns are literals, each compiled by a test
fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

static RUST: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r#"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:default\s+)?(?:const\s+|async\s+|unsafe\s+|extern\s+"[^"]*"\s+)*(fn|struct|enum|trait|impl|mod|type|union)\b\s*(?:<[^>{(]*>\s*)?([^{;(=]*)"#,
    )
});
static SCRIPT: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"^\s*(?:export\s+)?(?:default\s+)?(?:declare\s+)?(?:abstract\s+)?(?:async\s+)?(class|interface|enum|type|function\*?|namespace|const|let)\s+([A-Za-z_$][\w$]*)",
    )
});
static SCRIPT_METHOD: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"^\s{2,}(?:(?:public|private|protected|static|async|readonly|override|get|set)\s+)*([A-Za-z_$][\w$]*)\s*(?:<[^>]*>)?\s*\([^;]*\{\s*$",
    )
});
static PYTHON: LazyLock<Regex> = LazyLock::new(|| re(r"^(\s*)(?:async\s+)?(def|class)\s+(\w+)"));
static GO_FUNC: LazyLock<Regex> =
    LazyLock::new(|| re(r"^func\s+(?:\(\s*\w*\s*\*?\s*(\w+)[^)]*\)\s*)?(\w+)"));
static GO_TYPE: LazyLock<Regex> = LazyLock::new(|| re(r"^type\s+(\w+)\s+(struct|interface)"));
static JVM: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"^\s*(?:(?:public|private|protected|internal|open|abstract|sealed|data|static|final|partial|override|suspend|async)\s+)*(class|interface|enum|struct|record|object|protocol|extension|fun|func)\s+<?[\w<>, ]*>?\s*([A-Za-z_]\w*)",
    )
});
static HEADING: LazyLock<Regex> = LazyLock::new(|| re(r"^(#{1,6})\s+(.+?)\s*#*\s*$"));

const NOT_METHODS: [&str; 9] = [
    "if", "for", "while", "switch", "catch", "return", "function", "else", "with",
];

/// Where the body that starts on line `start` (0-based index) ends, 1-based; the line itself if it has none.
fn brace_end(lines: &[&str], start: usize) -> usize {
    let (mut depth, mut opened) = (0i32, false);
    for (i, line) in lines.iter().enumerate().skip(start).take(MAX_BODY_LINES) {
        let mut in_string: Option<char> = None;
        let mut prev = ' ';
        for c in line.chars() {
            match in_string {
                Some(q) => {
                    if c == q && prev != '\\' {
                        in_string = None;
                    }
                }
                None => match c {
                    '"' | '`' => in_string = Some(c),
                    '/' if prev == '/' => break,
                    '{' => {
                        depth += 1;
                        opened = true;
                    }
                    '}' => depth -= 1,
                    _ => {}
                },
            }
            prev = c;
        }
        if opened && depth <= 0 {
            return i + 1;
        }
        if !opened && (line.trim_end().ends_with(';') || i - start >= MAX_SIGNATURE_LINES) {
            return start + 1;
        }
    }
    start + 1
}

/// Where the indented block that starts on line `start` (0-based) ends, 1-based.
fn indent_end(lines: &[&str], start: usize, indent: usize) -> usize {
    let mut end = start + 1;
    for (i, line) in lines.iter().enumerate().skip(start + 1) {
        if line.trim().is_empty() {
            continue;
        }
        if line.len() - line.trim_start().len() <= indent {
            break;
        }
        end = i + 1;
    }
    end
}

fn raw(family: Family, lines: &[&str]) -> Vec<Symbol> {
    let mut out = Vec::new();
    let mut push = |kind: &'static str, name: &str, start: usize, end: usize| {
        let name = name.trim();
        if !name.is_empty() {
            out.push(Symbol {
                kind,
                name: name.to_owned(),
                start: start + 1,
                end,
                depth: 0,
            });
        }
    };
    for (i, line) in lines.iter().enumerate() {
        match family {
            Family::Rust => {
                if let Some(c) = RUST.captures(line) {
                    let kind = match &c[1] {
                        "fn" => "fn",
                        "struct" => "struct",
                        "enum" => "enum",
                        "trait" => "trait",
                        "impl" => "impl",
                        "mod" => "mod",
                        "union" => "union",
                        _ => "type",
                    };
                    let name = c[2].split(" where ").next().unwrap_or("");
                    push(kind, name, i, brace_end(lines, i));
                }
            }
            Family::Script => {
                if let Some(c) = SCRIPT.captures(line) {
                    let is_fn = line.contains("=>") || line.contains("function");
                    let kind = match &c[1] {
                        "const" | "let" if !is_fn => continue,
                        "const" | "let" | "function" | "function*" => "fn",
                        k => ["class", "interface", "enum", "type", "namespace"]
                            .into_iter()
                            .find(|x| *x == k)
                            .unwrap_or("type"),
                    };
                    push(kind, &c[2], i, brace_end(lines, i));
                } else if let Some(c) = SCRIPT_METHOD.captures(line)
                    && !NOT_METHODS.contains(&&c[1])
                {
                    push("method", &c[1], i, brace_end(lines, i));
                }
            }
            Family::Python => {
                if let Some(c) = PYTHON.captures(line) {
                    let kind = if &c[2] == "class" { "class" } else { "fn" };
                    push(kind, &c[3], i, indent_end(lines, i, c[1].len()));
                }
            }
            Family::Go => {
                if let Some(c) = GO_TYPE.captures(line) {
                    push(
                        if &c[2] == "struct" {
                            "struct"
                        } else {
                            "interface"
                        },
                        &c[1],
                        i,
                        brace_end(lines, i),
                    );
                } else if let Some(c) = GO_FUNC.captures(line) {
                    let name = c
                        .get(1)
                        .map_or_else(|| c[2].to_owned(), |r| format!("{}.{}", &r.as_str(), &c[2]));
                    push(
                        if c.get(1).is_some() { "method" } else { "fn" },
                        &name,
                        i,
                        brace_end(lines, i),
                    );
                }
            }
            Family::Jvm => {
                if let Some(c) = JVM.captures(line) {
                    let kind = match &c[1] {
                        "fun" | "func" => "fn",
                        "interface" | "protocol" => "interface",
                        "enum" => "enum",
                        "struct" | "record" => "struct",
                        "extension" => "extension",
                        _ => "class",
                    };
                    push(kind, &c[2], i, brace_end(lines, i));
                }
            }
            Family::Markdown => {
                if let Some(c) = HEADING.captures(line) {
                    let level = c[1].len();
                    let end = (i + 1..lines.len())
                        .find(|&j| {
                            HEADING
                                .captures(lines[j])
                                .is_some_and(|h| h[1].len() <= level)
                        })
                        .unwrap_or(lines.len());
                    push("heading", &c[2], i, end.max(i + 1));
                }
            }
        }
    }
    out
}

/// The symbols of `text`, which is the file at `path`, in order of appearance; empty for a type of file not known.
#[must_use]
pub fn symbols(path: &str, text: &str) -> Vec<Symbol> {
    let Some(family) = family(path) else {
        return Vec::new();
    };
    let lines: Vec<&str> = text.lines().collect();
    let mut found = raw(family, &lines);
    let mut open: Vec<usize> = Vec::new();
    for sym in &mut found {
        while open.last().is_some_and(|&end| sym.start > end) {
            open.pop();
        }
        sym.depth = open.len();
        open.push(sym.end);
    }
    found
}

/// Whether this type of file has an outline.
#[must_use]
pub fn known(path: &str) -> bool {
    family(path).is_some()
}

/// One line each: `  L10-L25 [fn] name`, indented by depth.
#[must_use]
pub fn render(path: &str, total_lines: usize, symbols: &[Symbol]) -> String {
    let mut out = format!(
        "## {path} ({total_lines} lines, {} symbols)\n",
        symbols.len()
    );
    for s in symbols {
        let span = if s.end > s.start {
            format!("L{}-L{}", s.start, s.end)
        } else {
            format!("L{}", s.start)
        };
        let _ = writeln!(
            out,
            "{}{span} [{}] {}",
            "  ".repeat(s.depth),
            s.kind,
            s.name
        );
    }
    out
}

/// The symbols called `wanted` (`name`, or `Container.name`), exact case first, then any case.
#[must_use]
pub fn find<'a>(symbols: &'a [Symbol], wanted: &str) -> Vec<&'a Symbol> {
    let (container, name) = wanted.rsplit_once('.').unwrap_or(("", wanted));
    let matching = |exact: bool| -> Vec<&'a Symbol> {
        let eq = |a: &str, b: &str| {
            if exact {
                a == b
            } else {
                a.eq_ignore_ascii_case(b)
            }
        };
        symbols
            .iter()
            .enumerate()
            .filter(|(i, s)| {
                eq(&s.name, name) && s.name != container && {
                    container.is_empty()
                        || symbols[..*i]
                            .iter()
                            .rev()
                            .find(|p| p.depth < s.depth)
                            .is_some_and(|p| eq(&p.name, container) || p.name.contains(container))
                }
            })
            .map(|(_, s)| s)
            .collect()
    };
    let exact = matching(true);
    if exact.is_empty() {
        matching(false)
    } else {
        exact
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUST_SRC: &str = "use x;\n\n/// doc\npub struct Foo {\n    a: u32,\n}\n\nimpl Foo {\n    pub fn new() -> Self {\n        Foo { a: 1 }\n    }\n\n    fn two(&self) -> u32 {\n        self.a\n    }\n}\n\npub async fn free(x: &str) -> String {\n    format!(\"{{{x}\")\n}\n";

    #[test]
    fn rust_symbols_have_ranges_and_nesting() {
        let s = symbols("src/lib.rs", RUST_SRC);
        let shown: Vec<String> = s
            .iter()
            .map(|x| format!("{}:{}-{}:{}", x.kind, x.start, x.end, x.depth))
            .collect();
        assert_eq!(
            shown,
            [
                "struct:4-6:0",
                "impl:8-16:0",
                "fn:9-11:1",
                "fn:13-15:1",
                "fn:18-20:0"
            ],
            "{s:?}"
        );
        assert_eq!(s[1].name, "Foo");
        let text = render("src/lib.rs", 20, &s);
        assert!(text.contains("  L9-L11 [fn] new"), "{text}");
    }

    #[test]
    fn a_symbol_is_found_by_name_or_container() {
        let s = symbols("src/lib.rs", RUST_SRC);
        assert_eq!(find(&s, "two")[0].start, 13);
        assert_eq!(find(&s, "Foo.new")[0].start, 9);
        assert_eq!(find(&s, "FREE")[0].start, 18);
        assert!(find(&s, "Bar.new").is_empty());
    }

    #[test]
    fn python_goes_by_indent_and_markdown_by_heading() {
        let py = "import os\n\nclass A:\n    def f(self):\n        return 1\n\n    def g(self):\n        pass\n\ndef top():\n    pass\n";
        let s = symbols("a.py", py);
        let shown: Vec<String> = s
            .iter()
            .map(|x| format!("{}:{}-{}", x.name, x.start, x.end))
            .collect();
        assert_eq!(shown, ["A:3-8", "f:4-5", "g:7-8", "top:10-11"]);
        let md = "# One\ntext\n## Two\nmore\n# Three\n";
        let s = symbols("r.md", md);
        assert_eq!((s[0].end, s[1].end, s[2].start), (4, 4, 5));
    }

    #[test]
    fn typescript_and_go_and_unknown_types() {
        let ts = "export class A {\n  run(x: number) {\n    return x;\n  }\n}\nexport const f = (a) => {\n  return a;\n};\nconst plain = 3;\n";
        let s = symbols("a.ts", ts);
        let shown: Vec<String> = s
            .iter()
            .map(|x| format!("{}:{}-{}", x.name, x.start, x.end))
            .collect();
        assert_eq!(shown, ["A:1-5", "run:2-4", "f:6-8"]);
        let go =
            "package p\n\ntype T struct {\n\tA int\n}\n\nfunc (t *T) M() int {\n\treturn 1\n}\n";
        let s = symbols("a.go", go);
        assert_eq!(s[0].name, "T");
        assert_eq!(s[1].name, "T.M");
        assert!(symbols("a.bin", "x").is_empty() && !known("a.bin"));
    }
}
