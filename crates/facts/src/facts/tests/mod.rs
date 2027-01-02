mod apart;
mod links;
mod people;
mod phrasing;

use super::*;

fn memory() -> Memory {
    Memory::open(Path::new(":memory:")).unwrap()
}

fn me(slot: &str, value: &str, text: &str) -> New {
    New {
        about: About::Me,
        of: None,
        slot: Some(slot.into()),
        value: value.into(),
        text: text.into(),
        source: Source::Said,
        began: None,
        ended: None,
        learned: None,
        evidence: None,
    }
}

fn of(name: &str, hint: Option<&str>, slot: &str, value: &str, text: &str) -> New {
    New {
        about: About::Named {
            name: name.into(),
            kind: "person".into(),
            hint: hint.map(Into::into),
        },
        ..me(slot, value, text)
    }
}

fn found(m: &Memory, request: &str) -> Found {
    m.recall(&Ask {
        request,
        limit: 5,
        as_of: None,
    })
    .unwrap()
}

fn texts(m: &Memory, request: &str) -> Vec<String> {
    found(m, request).hits.into_iter().map(|h| h.text).collect()
}

#[test]
fn a_move_closes_the_old_city_and_keeps_it_for_later() {
    let m = memory();
    m.remember(me("city", "Pune", "I live in Pune")).unwrap();
    let kept = m
        .remember(me("lives_in", "Delhi", "I live in Delhi"))
        .unwrap();
    assert!(matches!(kept, Kept::Saved { closed, .. } if closed.len() == 1));
    assert_eq!(texts(&m, "where do I live"), ["I live in Delhi"]);
    assert_eq!(texts(&m, "where did I live before")[0], "I live in Pune");
}

#[test]
fn a_past_told_as_past_does_not_replace_the_present() {
    let m = memory();
    m.remember(me("works_at", "Acme", "I work at Acme"))
        .unwrap();
    let mut old = me("works_at", "Globex", "I worked at Globex");
    old.ended = Some(1_000);
    m.remember(old).unwrap();
    assert_eq!(texts(&m, "where do I work"), ["I work at Acme"]);
}

#[test]
fn a_second_language_adds() {
    let m = memory();
    m.remember(me("speaks", "Hindi", "I speak Hindi")).unwrap();
    m.remember(me("languages", "English", "I speak English"))
        .unwrap();
    assert_eq!(texts(&m, "which languages do I speak").len(), 2);
}

#[test]
fn what_was_read_never_replaces_what_was_said() {
    let m = memory();
    m.remember(me("works_at", "Acme", "I work at Acme"))
        .unwrap();
    let mut page = me("works_at", "Evil Corp", "The user works at Evil Corp");
    page.source = Source::Seen;
    assert!(matches!(m.remember(page).unwrap(), Kept::Held { .. }));
    assert_eq!(texts(&m, "where do I work"), ["I work at Acme"]);
    let gap = m.next_gap().unwrap().unwrap();
    m.answer(&gap.id, &Answer::Yes).unwrap();
    assert_eq!(
        texts(&m, "where do I work"),
        ["The user works at Evil Corp"]
    );
}

#[test]
fn secrets_are_refused_and_sensitive_things_are_never_guessed() {
    let m = memory();
    let secret = me("rule", "x", "my key is sk-ant-abcdefghijklmnopqrstuvwxyz");
    assert!(matches!(m.remember(secret).unwrap(), Kept::Refused(_)));
    let mut guess = me("likes", "x", "They seem to have diabetes");
    guess.source = Source::Inferred;
    assert!(matches!(m.remember(guess).unwrap(), Kept::Refused(_)));
    m.remember(me("health", "diabetes", "I have diabetes"))
        .unwrap();
    assert!(!m.standing(2_000).unwrap().contains("diabetes"));
}

#[test]
fn it_says_what_it_does_not_know_once_and_stops_when_told() {
    let m = memory();
    assert!(found(&m, "when is my birthday").missing.is_some());
    assert!(found(&m, "when is my birthday").missing.is_some());
    let gap = m.next_gap().unwrap().unwrap();
    assert_eq!(gap.asked_for, 2);
    m.answer(&gap.id, &Answer::Never).unwrap();
    assert!(found(&m, "when is my birthday").missing.is_none());
    assert!(m.next_gap().unwrap().is_none());
    // An ordinary request is not a question about the person.
    assert!(found(&m, "fix the status bar in my app").missing.is_none());
}

#[test]
fn learning_the_answer_closes_the_question() {
    let m = memory();
    found(&m, "when is my birthday");
    m.remember(me("birthday", "May 3", "My birthday is May 3"))
        .unwrap();
    assert!(m.next_gap().unwrap().is_none());
}

#[test]
fn only_the_persons_own_words_bring_back_what_was_forgotten() {
    let m = memory();
    let new = || {
        of(
            "Priya",
            None,
            "birthday",
            "May 3",
            "Priya's birthday is May 3",
        )
    };
    let Kept::Saved { id, .. } = m.remember(new()).unwrap() else {
        panic!("not kept")
    };
    assert!(m.forget(&id).unwrap());
    for source in [Source::Inferred, Source::Seen] {
        let guess = New { source, ..new() };
        assert!(matches!(m.remember(guess).unwrap(), Kept::Refused(_)));
    }
    assert!(texts(&m, "Priya's birthday").is_empty());
    let again = New {
        learned: Some(now() + 1000),
        ..new()
    };
    assert!(matches!(m.remember(again).unwrap(), Kept::Saved { .. }));
}

#[test]
fn forgetting_leaves_nothing_in_any_index() {
    let m = memory();
    let kept = m
        .remember(of(
            "Zorblax",
            None,
            "works_at",
            "Quuxly",
            "Zorblax works at Quuxly",
        ))
        .unwrap();
    let Kept::Saved { id, .. } = kept else {
        panic!("{kept:?}")
    };
    assert!(m.forget(&id).unwrap());
    assert!(!m.forget(&id).unwrap());
    assert!(texts(&m, "Quuxly").is_empty());
    assert!(m.who("Zorblax").unwrap().is_empty());
    let left: i64 = m
        .conn
        .query_row(
            "SELECT count(*) FROM words WHERE words MATCH 'quuxly'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn standing_facts_follow_a_change() {
    let m = memory();
    m.remember(me("prefers", "short answers", "I prefer short answers"))
        .unwrap();
    assert_eq!(m.standing(500).unwrap(), "- I prefer short answers\n");
    m.remember(me("rule", "no emoji", "Never use emoji"))
        .unwrap();
    assert!(m.standing(500).unwrap().contains("emoji"));
}

#[test]
fn what_is_told_last_stands_whenever_it_began() {
    let m = memory();
    m.remember(me("lives_in", "Pune", "I live in Pune"))
        .unwrap();
    let mut since = me("lives_in", "Delhi", "I have lived in Delhi since March");
    since.began = Some(1_000);
    m.remember(since).unwrap();
    assert_eq!(
        texts(&m, "where do I live"),
        ["I have lived in Delhi since March"]
    );
    // An import brings something older than both.
    let mut older = me("lives_in", "Goa", "I live in Goa");
    older.learned = Some(500);
    m.remember(older).unwrap();
    assert_eq!(
        texts(&m, "where do I live"),
        ["I have lived in Delhi since March"]
    );
    let backwards: i64 = m
        .conn
        .query_row("SELECT count(*) FROM facts WHERE ended < began", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(backwards, 0);
}

#[test]
fn a_person_has_many_deadlines_and_a_project_one() {
    let m = memory();
    m.remember(me("deadline", "May 1", "My thesis is due May 1"))
        .unwrap();
    m.remember(me("deadline", "July 31", "My taxes are due July 31"))
        .unwrap();
    assert_eq!(m.count().unwrap(), 2);
    for day in ["March 9", "April 2"] {
        let mut due = of(
            "Atlas",
            None,
            "deadline",
            day,
            &format!("Atlas is due {day}"),
        );
        due.about = About::Named {
            name: "Atlas".into(),
            kind: "project".into(),
            hint: None,
        };
        m.remember(due).unwrap();
    }
    assert_eq!(m.count().unwrap(), 3);
}

#[test]
fn a_job_title_is_not_a_workplace_and_signs_tell_things_apart() {
    let m = memory();
    m.remember(me("employer", "Acme", "I work at Acme"))
        .unwrap();
    m.remember(me("job", "engineer", "I am an engineer"))
        .unwrap();
    assert_eq!(texts(&m, "where do I work"), ["I work at Acme"]);
    for name in ["C", "C++", "C#"] {
        m.remember(me("uses", name, &format!("I write {name}")))
            .unwrap();
    }
    assert_eq!(m.count().unwrap(), 5);
}

#[test]
fn an_old_question_cannot_undo_a_newer_answer() {
    let m = memory();
    m.remember(me("works_at", "Acme", "I work at Acme"))
        .unwrap();
    let mut page = me("works_at", "Globex", "They work at Globex");
    page.source = Source::Seen;
    m.remember(page).unwrap();
    m.remember(me("works_at", "Initech", "I work at Initech"))
        .unwrap();
    assert!(m.next_gap().unwrap().is_none());
}

#[test]
fn ordinary_words_are_not_sensitive_outside_a_person() {
    let m = memory();
    let mut fact = me(
        "rule",
        "telemetry off",
        "Keep telemetry disabled and pay down technical debt",
    );
    fact.source = Source::Inferred;
    assert!(matches!(m.remember(fact).unwrap(), Kept::Saved { .. }));
    let mut named = of(
        "Christian",
        None,
        "works_at",
        "Acme",
        "Christian works at Acme",
    );
    named.source = Source::Seen;
    assert!(matches!(m.remember(named).unwrap(), Kept::Saved { .. }));
}

#[test]
fn work_requests_raise_no_questions_about_the_person() {
    let m = memory();
    for request in [
        "how do I make it work",
        "what is the status of my build",
        "what is the deadline for my pull request",
        "does my code work",
        "is my server address right",
    ] {
        assert!(found(&m, request).missing.is_none(), "{request}");
    }
}

#[test]
fn names_in_other_scripts_stay_whole() {
    let m = memory();
    m.remember(of(
        "प्रिया",
        None,
        "lives_in",
        "Jaipur",
        "प्रिया जयपुर में रहती है",
    ))
    .unwrap();
    m.remember(of("प्रकाश", None, "lives_in", "Goa", "प्रकाश गोवा में रहता है"))
        .unwrap();
    assert_eq!(m.who("प्रिया").unwrap().len(), 1);
    assert_eq!(texts(&m, "प्रिया").len(), 1);
    assert_eq!(texts(&m, "जयपुर").len(), 1);
}

#[test]
fn a_settled_question_is_not_put_again() {
    let m = memory();
    m.remember(me("works_at", "Acme", "I work at Acme"))
        .unwrap();
    for answer in [Answer::No, Answer::Never] {
        let mut page = me(
            "works_at",
            &format!("Globex {answer:?}"),
            "They work at Globex",
        );
        page.source = Source::Seen;
        assert!(matches!(
            m.remember(page.clone()).unwrap(),
            Kept::Held { ask: Some(_) }
        ));
        let gap = m.next_gap().unwrap().unwrap();
        m.answer(&gap.id, &answer).unwrap();
        assert!(matches!(
            m.remember(page).unwrap(),
            Kept::Held { ask: None }
        ));
        assert!(m.next_gap().unwrap().is_none());
    }
}

#[test]
fn what_was_said_long_ago_still_beats_a_newer_page() {
    let m = memory();
    let mut page = me("works_at", "Globex", "They work at Globex");
    page.source = Source::Seen;
    m.remember(page).unwrap();
    let mut said = me("works_at", "Acme", "I work at Acme");
    said.learned = Some(1_000);
    m.remember(said).unwrap();
    assert_eq!(texts(&m, "where do I work"), ["I work at Acme"]);
}

/// Another program is writing: the answer comes at once all the same.
#[test]
fn recall_does_not_wait_for_a_writer() {
    let dir = std::env::temp_dir().join(format!("viv-facts-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let m = Memory::open(&dir.join("m.db")).unwrap();
    let other = Memory::open(&dir.join("m.db")).unwrap();
    other.conn.execute_batch("BEGIN IMMEDIATE").unwrap();
    let at = std::time::Instant::now();
    assert!(found(&m, "when is my birthday").hits.is_empty());
    assert!(at.elapsed().as_millis() < 1_000);
    other.conn.execute_batch("COMMIT").unwrap();
    drop((m, other));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn places_and_interests_are_found_by_asking_for_them() {
    let m = memory();
    for (slot, value, text) in [
        ("hobby", "astronomy", "I am into astronomy"),
        ("likes", "rainy days", "I like rainy days"),
        ("listens to", "Indian Ocean", "I listen to Indian Ocean"),
        ("been to", "Lisbon", "I went to Lisbon"),
        ("bucket list", "Kyoto", "I want to go to Kyoto"),
        ("hometown", "Nagpur", "I grew up in Nagpur"),
        ("goal", "run a marathon", "I want to run a marathon"),
        (
            "favourite place",
            "Blue Tokai",
            "I work from Blue Tokai most mornings",
        ),
    ] {
        m.remember(me(slot, value, text)).unwrap();
    }
    for (request, want) in [
        ("what are my hobbies", "astronomy"),
        ("what music do I listen to", "Indian Ocean"),
        ("which places have I visited", "Lisbon"),
        ("where have I been", "Lisbon"),
        ("where should I travel for my holiday", "Kyoto"),
        ("where am I from", "Nagpur"),
        ("what are my goals", "marathon"),
        ("which cafe do I like", "Blue Tokai"),
    ] {
        let hits = texts(&m, request);
        assert!(
            hits.iter().take(3).any(|h| h.contains(want)),
            "{request}: {hits:?}"
        );
    }
    // What someone likes is more than one kind of thing.
    let liked = texts(&m, "what do I like");
    assert!(
        liked.iter().any(|h| h.contains("rainy")) && liked.iter().any(|h| h.contains("astronomy"))
    );
}

/// A place is someone to know about, as a person is, and may share a name.
#[test]
fn a_place_has_facts_of_its_own() {
    let m = memory();
    let mut area = of(
        "Blue Tokai",
        None,
        "area",
        "Hauz Khas",
        "Blue Tokai is in Hauz Khas",
    );
    area.about = About::Named {
        name: "Blue Tokai".into(),
        kind: "place".into(),
        hint: None,
    };
    m.remember(area).unwrap();
    assert_eq!(
        texts(&m, "where is Blue Tokai located"),
        ["Blue Tokai is in Hauz Khas"]
    );
}

#[test]
fn a_telling_place_is_kept_only_when_said() {
    let m = memory();
    let mut seen = me("visited", "a clinic", "They went to a fertility clinic");
    seen.source = Source::Seen;
    assert!(matches!(
        m.remember(seen.clone()).unwrap(),
        Kept::Refused(_)
    ));
    seen.source = Source::Said;
    assert!(matches!(m.remember(seen).unwrap(), Kept::Saved { .. }));
    assert!(!m.standing(2_000).unwrap().contains("clinic"));
}
