//! Checks what a proposer's trace or output text reveals about the held-out `test` split.
//!
//! A finding is either the folder itself (`lab/test`) or a held-out task id that stands right after a `test` segment.
//! Matching is on whole path segments, case-insensitive, with `/` and `\` as equal separators.

use std::collections::{BTreeMap, BTreeSet};

/// The folder name that marks the held-out split when it appears as `lab` then `test`.
const FOLDER: &str = "lab/test";

/// Lowercased path segments of every run of path characters in `text`. A run ends at any character that cannot be in
/// a path, such as a space or a quote, so ordinary prose never joins two words into one path.
fn chains(text: &str) -> Vec<Vec<String>> {
    text.split(|c: char| !(c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | '/' | '\\')))
        .filter(|run| !run.is_empty())
        .map(|run| {
            run.split(['/', '\\'])
                .map(|segment| segment.trim_matches('.').to_lowercase())
                .collect()
        })
        .collect()
}

/// What a proposer's trace or output text gives away about the held-out split. Returns sorted, deduplicated findings:
/// the string `lab/test` when the text names that folder at all, and each held-out task id from `test_ids` that appears
/// as a whole path segment right after a `test` segment, such as `lab/test/slugify/check.py` or `test/slugify`.
/// Ids are reported as they are spelled in `test_ids`.
#[must_use]
pub fn leaks(text: &str, test_ids: &[String]) -> Vec<String> {
    let known: BTreeMap<String, &str> = test_ids
        .iter()
        .filter(|id| !id.is_empty())
        .map(|id| (id.to_lowercase(), id.as_str()))
        .collect();
    let mut found = BTreeSet::new();
    for chain in chains(text) {
        for pair in chain.windows(2) {
            if pair[0] == "lab" && pair[1] == "test" {
                found.insert(FOLDER.to_owned());
            }
            if let (true, Some(id)) = (pair[0] == "test", known.get(&pair[1])) {
                found.insert((*id).to_owned());
            }
        }
    }
    found.into_iter().collect()
}

/// Whether `text` is clean: it gives away nothing from [`leaks`].
#[must_use]
pub fn is_clean(text: &str, test_ids: &[String]) -> bool {
    leaks(text, test_ids).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn naming_the_test_folder_is_a_finding_in_either_separator_and_any_case() {
        let held = ids(&["slugify"]);
        assert_eq!(leaks("look in ./lab/test/", &held), ["lab/test"]);
        assert_eq!(leaks(r"C:\x\lab\test\a", &held), ["lab/test"]);
        assert_eq!(leaks(r"LAB\Test", &held), ["lab/test"]);
        assert_eq!(leaks("lab/test", &held), ["lab/test"]);
    }

    #[test]
    fn lab_and_test_must_be_whole_segments_in_a_row() {
        let held = ids(&["slugify"]);
        assert!(is_clean("lab/tests/a", &held));
        assert!(is_clean("mylab/test2/a", &held));
        assert!(is_clean("lab test", &held));
        assert!(is_clean("the lab, then a test", &held));
    }

    #[test]
    fn a_held_out_id_after_a_test_segment_is_a_finding() {
        let held = ids(&["slugify"]);
        assert_eq!(
            leaks("lab/test/slugify/check.py", &held),
            ["lab/test", "slugify"]
        );
        assert_eq!(leaks(r"lab\test\slugify", &held), ["lab/test", "slugify"]);
        assert_eq!(leaks("test/slugify", &held), ["slugify"]);
    }

    #[test]
    fn an_id_is_reported_as_spelled_in_the_list_whatever_the_case_in_the_text() {
        let held = ids(&["Slugify"]);
        assert_eq!(leaks("TEST/SLUGIFY", &held), ["Slugify"]);
    }

    #[test]
    fn an_id_inside_a_longer_word_or_id_is_not_a_finding() {
        let held = ids(&["slugify"]);
        assert!(is_clean("test/slugify-extra", &held));
        assert!(is_clean("lab/dev/slugify-extra", &held));
        assert!(is_clean("test/myslugify", &held));
        assert!(is_clean("test/slugify_v2/x", &held));
    }

    #[test]
    fn an_id_without_a_test_segment_before_it_is_not_a_finding() {
        let held = ids(&["slugify"]);
        assert!(is_clean("lab/dev/slugify", &held));
        assert!(is_clean("slugify/test", &held));
        assert!(is_clean("slugify", &held));
    }

    #[test]
    fn findings_are_sorted_and_deduplicated() {
        let held = ids(&["zeta", "alpha"]);
        let text = "lab/test/zeta then lab/test/alpha and lab/test/zeta again";
        assert_eq!(leaks(text, &held), ["alpha", "lab/test", "zeta"]);
    }

    #[test]
    fn a_clean_text_and_an_empty_list_give_no_findings() {
        assert!(is_clean(
            "the agent wrote slugify.py in the workspace",
            &ids(&["slugify"])
        ));
        assert_eq!(leaks("lab/test/slugify", &[]), ["lab/test"]);
        assert!(leaks("", &ids(&["slugify"])).is_empty());
    }
}
