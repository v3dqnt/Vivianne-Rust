//! Tests for `utils.rs`.

use super::ThinkTagParser;

#[test]
fn plain_text_with_no_tags_passes_through_as_non_thinking() {
    let mut p = ThinkTagParser::default();
    let out = p.feed("just a normal answer");
    assert_eq!(out, vec![(false, "just a normal answer".to_string())]);
}

#[test]
fn a_full_tag_pair_in_one_chunk_is_classified_correctly() {
    let mut p = ThinkTagParser::default();
    let out = p.feed("before<think>reasoning here</think>after");
    assert_eq!(
        out,
        vec![
            (false, "before".to_string()),
            (true, "reasoning here".to_string()),
            (false, "after".to_string()),
        ]
    );
}

#[test]
fn a_tag_split_across_two_chunks_is_still_detected() {
    let mut p = ThinkTagParser::default();
    let mut out = p.feed("before<th");
    out.extend(p.feed("ink>reasoning</think>after"));
    assert_eq!(
        out,
        vec![
            (false, "before".to_string()),
            (true, "reasoning".to_string()),
            (false, "after".to_string()),
        ]
    );
}

#[test]
fn thinking_content_itself_split_across_many_chunks_stays_classified_as_thinking() {
    let mut p = ThinkTagParser::default();
    let mut out = p.feed("<think>step one, ");
    out.extend(p.feed("step two, "));
    out.extend(p.feed("step three</think>final answer"));
    assert_eq!(out[0], (true, "step one, ".to_string()));
    assert_eq!(out[1], (true, "step two, ".to_string()));
    assert_eq!(out[2], (true, "step three".to_string()));
    assert_eq!(out[3], (false, "final answer".to_string()));
}

#[test]
fn a_lone_angle_bracket_that_never_becomes_a_tag_is_not_dropped() {
    // "a < b" is ordinary text, not a truncated tag — must not be
    // silently swallowed by the partial-match buffer.
    let mut p = ThinkTagParser::default();
    let mut out = p.feed("a < b and that's all");
    out.extend(p.feed("")); // flush: nothing more arrives
    let joined: String = out.into_iter().map(|(_, s)| s).collect();
    assert_eq!(joined, "a < b and that's all");
}

#[test]
fn multibyte_utf8_straddling_a_chunk_boundary_does_not_panic_or_corrupt() {
    // "café" — 'é' is 2 bytes in UTF-8; split the chunk right through it.
    let mut p = ThinkTagParser::default();
    let mut out = p.feed("<think>caf");
    out.extend(p.feed("é reasoning</think>done"));
    let thinking: String = out.iter().filter(|(t, _)| *t).map(|(_, s)| s.clone()).collect();
    assert_eq!(thinking, "café reasoning");
}

#[test]
fn unclosed_thinking_block_keeps_everything_classified_as_thinking() {
    // Stream ends mid-thought (e.g. truncated) — no </think> ever
    // arrives. Nothing should be misclassified as a normal answer.
    let mut p = ThinkTagParser::default();
    let out = p.feed("<think>never finishes");
    assert_eq!(out, vec![(true, "never finishes".to_string())]);
}
