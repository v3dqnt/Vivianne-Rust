//! Tests for `difficulty.rs`.

use super::*;

#[test]
fn small_asks_are_easy() {
    assert_eq!(rules("rename the variable foo to bar"), Difficulty::Easy);
    assert_eq!(rules("what is in package.json?"), Difficulty::Easy);
    assert_eq!(rules(""), Difficulty::Easy);
}

#[test]
fn demanding_work_is_hard() {
    let t = "Investigate why the checkout total is wrong across the codebase, find the root cause of the race condition, \
             then redesign the cart sync so it can't happen again, and plan the migration. Add tests for each path.";
    assert_eq!(rules(t), Difficulty::Hard);
}

#[test]
fn ordinary_tasks_are_in_the_middle() {
    assert_eq!(rules("Add a retry to the upload function and write a test for it, keeping the existing logging style."), Difficulty::Medium);
}

#[test]
fn small_talk_is_easy_without_asking_a_model() {
    for t in [
        "hi",
        "Hello!",
        "hey there",
        "thanks",
        "thank you",
        "ok",
        "how are you",
        "good morning",
    ] {
        assert!(is_small_talk(t), "{t}");
        assert_eq!(rules(t), Difficulty::Easy, "{t}");
    }
    assert!(!is_small_talk("create a website"));
    assert!(!is_small_talk("hi, can you fix the login bug"));
}

#[test]
fn building_something_is_never_trivial() {
    assert!(rules("create a website") >= Difficulty::Medium);
    assert!(rules("build me an app") >= Difficulty::Medium);
    assert_eq!(
        rules("build a full-stack web app with auth, a database and tests"),
        Difficulty::Hard
    );
    assert_eq!(
        rules("make a script that backs up my notes folder"),
        Difficulty::Medium
    );
}

#[test]
fn laya_that_calls_a_build_easy_is_not_believed() {
    let a = serde_json::json!({
        "difficulty": { "choice": "easy", "probabilities": { "easy": 0.62, "medium": 0.28, "hard": 0.10 } },
        "build": { "noul": 0.8 },
        "talk": { "noul": 0.02 }
    });
    assert_eq!(from_laya(&a), Some(Difficulty::Medium));
}

#[test]
fn laya_small_talk_is_easy_whatever_the_choice() {
    let a = serde_json::json!({
        "difficulty": { "choice": "medium", "probabilities": { "easy": 0.2, "medium": 0.5, "hard": 0.3 } },
        "build": { "noul": 0.05 },
        "talk": { "noul": 0.9 }
    });
    assert_eq!(from_laya(&a), Some(Difficulty::Easy));
}

#[test]
fn a_narrow_win_is_not_used() {
    let a = serde_json::json!({
        "difficulty": { "choice": "medium", "probabilities": { "easy": 0.4, "medium": 0.5, "hard": 0.1 } },
        "build": { "noul": 0.1 }, "talk": { "noul": 0.1 }
    });
    assert_eq!(from_laya(&a), None);
}

#[test]
fn levels_order_from_easy_to_hard() {
    assert!(Difficulty::Easy < Difficulty::Medium && Difficulty::Medium < Difficulty::Hard);
}

#[test]
fn laya_is_used_only_when_it_is_sure() {
    let sure = serde_json::json!({ "difficulty": { "choice": "hard", "probabilities": { "easy": 0.1, "medium": 0.2, "hard": 0.7 } }, "build": { "noul": 0.9 } });
    assert_eq!(from_laya(&sure), Some(Difficulty::Hard));
    let unsure = serde_json::json!({ "difficulty": { "choice": "medium", "probabilities": { "easy": 0.33, "medium": 0.34, "hard": 0.33 } } });
    assert_eq!(from_laya(&unsure), None);
    assert_eq!(from_laya(&serde_json::json!({})), None);
}

#[test]
fn words_are_matched_whole() {
    // "decide" holds "ci", "happy" holds "app": neither is a scope word or a big thing.
    assert_eq!(
        rules("can you decide which colour is nicer"),
        Difficulty::Easy
    );
    assert!(has(&words_of("optimise the loop"), "optimi*"));
    assert!(!has(&words_of("I'm happy"), "app"));
}

#[test]
fn a_year_is_not_a_list_item() {
    assert_eq!(
        list_items("2026 was a good year\n1. first\n2) second\n- third"),
        3
    );
}

#[test]
fn files_code_and_errors_raise_the_level() {
    assert_eq!(files_named("change src/main.rs, lib.rs and Cargo.toml"), 3);
    let traced = "fix this crash\n```\nError: boom\n    at foo (a.js:1)\n```";
    assert!(rules(traced) >= Difficulty::Medium);
    let spread =
        "update the header in src/a.tsx, src/b.tsx, src/c.tsx and src/d.tsx to use the new logo";
    assert!(rules(spread) >= Difficulty::Medium);
}

#[test]
fn a_short_question_is_easy() {
    assert_eq!(rules("where is the config loaded?"), Difficulty::Easy);
    assert_eq!(rules("which port does the server use?"), Difficulty::Easy);
}

#[test]
fn a_condition_is_met_by_any_of_its_phrases_as_whole_words() {
    let when = "debugging, a stack trace or fix a crash";
    assert_eq!(phrases(when), ["debugging", "a stack trace", "fix a crash"]);
    assert!(meets("Can you help with debugging the login?", when));
    assert!(meets("here's a stack trace from prod", when));
    assert!(!meets("the debugger window is too small", when));
    assert!(!meets("", when));
}

#[test]
fn critical_work_thinks_hard_and_trying_things_thinks_little() {
    use crate::inference::routing::Effort;
    assert_eq!(
        effort(
            "fix the payment webhook before the release",
            Difficulty::Medium
        ),
        Effort::High
    );
    assert_eq!(
        effort("quick prototype of a landing page", Difficulty::Hard),
        Effort::Low
    );
    assert_eq!(
        effort("add a settings toggle", Difficulty::Medium),
        Effort::Medium
    );
    assert_eq!(effort("thanks!", Difficulty::Easy), Effort::Off);
}
