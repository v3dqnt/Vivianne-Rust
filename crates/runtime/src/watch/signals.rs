//! Facts read from a run without asking any model: what a reply claims, whether an edit weakens a test, and what a
//! failed step was, so the same failure can be counted.

use serde_json::Value;

/// Words a reply uses to say work is finished or fixed. Lower-case; matched as whole phrases.
const CLAIMS: [&str; 14] = [
    "done",
    "fixed",
    "is fixed",
    "now works",
    "now passes",
    "tests pass",
    "all tests pass",
    "builds cleanly",
    "it works",
    "should work now",
    "should now work",
    "resolved",
    "completed",
    "implemented",
];

/// Whether `reply` says, in so many words, that the work is finished or fixed.
#[must_use]
pub fn claims_done(reply: &str) -> bool {
    let text = reply.to_lowercase();
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let joined = format!(" {} ", words.join(" "));
    CLAIMS.iter().any(|c| joined.contains(&format!(" {c} ")))
}

/// A file that holds tests, by its name or folder.
#[must_use]
pub fn is_test_path(path: &str) -> bool {
    let p = path.replace('\\', "/").to_lowercase();
    let name = p.rsplit('/').next().unwrap_or(&p);
    p.contains("/tests/")
        || p.contains("/test/")
        || p.contains("__tests__")
        || name.contains("_test.")
        || name.contains(".test.")
        || name.contains(".spec.")
        || name.starts_with("test_")
        || name.ends_with("_tests.rs")
}

/// Marks of a check in a test: an assertion, an expectation, or a test itself.
const CHECKS: [&str; 7] = [
    "assert",
    "expect(",
    "#[test]",
    "it(",
    "test(",
    ".should",
    "assert_eq",
];
/// Marks of a test turned off.
const SKIPS: [&str; 6] = [
    "#[ignore",
    ".skip(",
    "xit(",
    "@skip",
    "pytest.mark.skip",
    "test.todo(",
];

/// Whether an edit to a test file removes checks or turns a test off: what replaced has fewer assertions than what was
/// there, or a skip mark appears. `args` are the edit tool's arguments (`path`, `old_string`/`new_string`, or
/// `content` for a whole write).
#[must_use]
pub fn weakens_tests(args: &Value) -> bool {
    let path = args["path"]
        .as_str()
        .or_else(|| args["file_path"].as_str())
        .unwrap_or("");
    if !is_test_path(path) {
        return false;
    }
    let old = args["old_string"]
        .as_str()
        .or_else(|| args["old"].as_str())
        .unwrap_or("");
    let new = args["new_string"]
        .as_str()
        .or_else(|| args["new"].as_str())
        .or_else(|| args["content"].as_str())
        .unwrap_or("");
    let count = |t: &str, marks: &[&str]| marks.iter().map(|m| t.matches(m).count()).sum::<usize>();
    let fewer_checks = !old.is_empty() && count(new, &CHECKS) < count(old, &CHECKS);
    let new_skip = count(new, &SKIPS) > count(old, &SKIPS);
    fewer_checks || new_skip
}

/// What a step was, for counting the same failure: the tool and its command or path.
#[must_use]
pub fn signature(name: &str, args: &Value) -> String {
    let what = ["command", "path", "file_path", "query"]
        .iter()
        .find_map(|k| args[k].as_str())
        .unwrap_or("");
    let what: String = what.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("{name} {}", what.chars().take(200).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_claim_is_read_from_its_words_and_not_from_parts_of_others() {
        assert!(claims_done("Fixed. The parser now handles tabs."));
        assert!(claims_done("All tests pass and the build is green"));
        assert!(!claims_done(
            "I could not reproduce it; the undone change is left as it was."
        ));
        assert!(!claims_done("Which file should I look at?"));
    }

    #[test]
    fn removing_an_assertion_or_skipping_a_test_weakens_it_and_other_edits_do_not() {
        let fewer = json!({ "path": "src/parse.test.ts", "old_string": "expect(a).toBe(1)\nexpect(b).toBe(2)", "new_string": "expect(a).toBe(1)" });
        assert!(weakens_tests(&fewer));
        let skipped = json!({ "path": "crates/x/tests/a.rs", "old_string": "#[test]\nfn a() {}", "new_string": "#[test]\n#[ignore]\nfn a() {}" });
        assert!(weakens_tests(&skipped));
        let added = json!({ "path": "src/parse.test.ts", "old_string": "expect(a).toBe(1)", "new_string": "expect(a).toBe(1)\nexpect(b).toBe(2)" });
        assert!(!weakens_tests(&added));
        let source = json!({ "path": "src/parse.ts", "old_string": "assert(x)", "new_string": "" });
        assert!(!weakens_tests(&source));
    }

    #[test]
    fn the_same_command_has_the_same_signature_however_it_is_spaced() {
        let a = signature("shell", &json!({ "command": "cargo  test -p x" }));
        let b = signature("shell", &json!({ "command": "cargo test   -p x" }));
        assert_eq!(a, b);
    }
}
