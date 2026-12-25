//! The ways people really ask, and requests that only look like questions about someone.

use super::links::{mine, tell, tie};
use super::*;

#[test]
fn a_step_not_known_never_lets_someone_else_answer() {
    let m = memory();
    tell(
        &m,
        [
            mine("Priya", "sister"),
            of(
                "Priya",
                None,
                "birthday",
                "May 3",
                "Priya's birthday is May 3",
            ),
            me("birthday", "January 1", "My birthday is January 1"),
            me("rule", "metric", "Always use metric units"),
        ],
    );
    for request in [
        "remind me of my sister's husband's birthday",
        "I need my sisters husbands birthday",
        "remind me of my wife's birthday",
    ] {
        assert_eq!(texts(&m, request), Vec::<String>::new(), "{request}");
    }
    // The rest of a request still finds what it needs.
    assert_eq!(
        texts(&m, "write to my manager in metric units"),
        ["Always use metric units"]
    );
}

#[test]
fn someone_never_named_is_still_remembered() {
    let m = memory();
    tell(
        &m,
        [me("event", "August 9", "My wife's birthday is August 9")],
    );
    let found_ = found(&m, "when is my wife's birthday");
    assert_eq!(found_.hits[0].text, "My wife's birthday is August 9");
    assert_eq!(found_.missing, None);
}

#[test]
fn a_report_is_not_a_person() {
    let m = memory();
    tell(&m, [me("deadline", "Friday", "My report is due on Friday")]);
    for request in [
        "when is my report due",
        "what is the deadline for my report",
    ] {
        assert_eq!(
            texts(&m, request),
            ["My report is due on Friday"],
            "{request}"
        );
    }
    let empty = memory();
    for request in [
        "when is my report due",
        "what does my client use",
        "what is my parent",
    ] {
        assert_eq!(found(&empty, request).missing, None, "{request}");
    }
}

#[test]
fn a_mother_is_nobodys_father() {
    let m = memory();
    tell(
        &m,
        [
            mine("Meera", "mother"),
            tie("Priya", "Meera", "daughter"),
            tie("Arjun", "Meera", "brother"),
            tie("Meera", "Sunita", "sister"),
            of("Sunita", None, "lives_in", "Goa", "Sunita lives in Goa"),
        ],
    );
    assert!(texts(&m, "who is Priya's father").is_empty());
    assert!(texts(&m, "who is Arjun's brother").is_empty());
    assert!(
        found(&m, "who is Priya's mother").hits[0]
            .text
            .contains("Meera")
    );
    // Sunita may be an aunt or an uncle: an answer, and not a sure one.
    assert_eq!(
        found(&m, "where does my aunt live").hits[0].source,
        Source::Inferred
    );
}

#[test]
fn a_condition_nobody_meets_is_met_by_nobody() {
    let m = memory();
    tell(
        &m,
        [
            mine("Dev", "friend"),
            of("Dev", None, "lives_in", "Delhi", "Dev lives in Delhi"),
            of("Atlas", None, "note", "", "Meera runs Atlas"),
        ],
    );
    assert!(texts(&m, "which of my friends in Delhi plays tennis").is_empty());
    assert_eq!(
        texts(&m, "which of my friends lives in Delhi right now")[0],
        "Dev lives in Delhi"
    );
    assert_eq!(texts(&m, "who runs Atlas"), ["Meera runs Atlas"]);
}

#[test]
fn sharing_and_links_are_not_questions_about_two_people() {
    let m = memory();
    tell(
        &m,
        [
            me("address", "4 Park Lane", "My address is 4 Park Lane"),
            of(
                "Dev",
                None,
                "email",
                "dev@example.com",
                "Dev's email is dev@example.com",
            ),
            of(
                "Priya",
                None,
                "email",
                "priya@example.com",
                "Priya's email is priya@example.com",
            ),
        ],
    );
    assert!(texts(&m, "share my address with Dev").contains(&"My address is 4 Park Lane".into()));
    assert_eq!(texts(&m, "send the link to Dev and Priya").len(), 2);
    assert_eq!(
        texts(&m, "send each of Dev and Priya the related files").len(),
        2
    );
}

#[test]
fn apostrophes_are_often_left_out() {
    let m = memory();
    tell(
        &m,
        [
            mine("Priya", "sister"),
            of(
                "Priya",
                None,
                "birthday",
                "May 3",
                "Priya's birthday is May 3",
            ),
            tie("Rahul", "Priya", "husband"),
            of(
                "Rahul",
                None,
                "birthday",
                "June 12",
                "Rahul's birthday is June 12",
            ),
        ],
    );
    for request in [
        "when is my sisters husbands birthday",
        "whens my sisters husbands birthday",
        "priyas husbands birthday?",
        "tell me the birthday of my sister's husband",
        "My sister\u{2019}s husband\u{2019}s birthday, please",
    ] {
        assert_eq!(
            texts(&m, request)[0],
            "Rahul's birthday is June 12",
            "{request}"
        );
    }
}

#[test]
fn two_friends_are_told_apart_by_name() {
    let m = memory();
    tell(
        &m,
        [
            mine("Dev", "best friend"),
            mine("Omar", "friend"),
            of("Omar", None, "likes", "tea", "Omar likes tea"),
        ],
    );
    assert_eq!(
        found(&m, "what does my friend like").unclear.as_deref(),
        Some("Which one: Dev, or Omar?")
    );
}
