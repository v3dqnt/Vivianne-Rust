//! Whose fact it is.

use super::*;

/// A sister and a manager, both Priya, told apart.
fn two_priyas() -> Memory {
    let m = memory();
    m.remember(of(
        "Priya",
        None,
        "relationship",
        "sister",
        "Priya is my sister",
    ))
    .unwrap();
    let kept = m
        .remember(of(
            "Priya",
            None,
            "relationship",
            "manager",
            "Priya is my manager",
        ))
        .unwrap();
    let Kept::Saved { closed, ask, .. } = kept else {
        panic!("{kept:?}")
    };
    assert!(closed.is_empty());
    assert!(ask.unwrap().contains("another Priya"));
    m
}

#[test]
fn a_second_role_asks_and_erases_nothing() {
    let m = two_priyas();
    let gap = m.next_gap().unwrap().unwrap();
    assert!(m.answer(&gap.id, &Answer::No).unwrap().is_some());
    assert_eq!(m.count().unwrap(), 2);
    assert_eq!(m.who("priya").unwrap().len(), 2);
    assert!(m.next_gap().unwrap().is_none());
}

#[test]
fn one_person_in_two_roles_is_joined_when_the_person_says_so() {
    let m = two_priyas();
    let gap = m.next_gap().unwrap().unwrap();
    m.answer(&gap.id, &Answer::Yes).unwrap();
    assert_eq!((m.who("Priya").unwrap().len(), m.count().unwrap()), (1, 2));
}

#[test]
fn a_fact_about_a_shared_name_waits_until_it_is_known_whose_it_is() {
    let m = two_priyas();
    let gap = m.next_gap().unwrap().unwrap();
    m.answer(&gap.id, &Answer::No).unwrap();
    let birthday = |hint| {
        of(
            "Priya",
            hint,
            "birthday",
            "May 3",
            "Priya's birthday is May 3",
        )
    };
    assert!(matches!(
        m.remember(birthday(None)).unwrap(),
        Kept::Held { .. }
    ));
    assert_eq!(m.count().unwrap(), 2);

    let gap = m.next_gap().unwrap().unwrap();
    assert!(gap.question.contains("your sister") && gap.question.contains("your manager"));
    let sister = m
        .who("Priya")
        .unwrap()
        .into_iter()
        .find(|(_, known)| known.contains("sister"))
        .unwrap()
        .0;
    m.answer(&gap.id, &Answer::This(sister)).unwrap();
    assert!(matches!(
        m.remember(birthday(Some("my sister"))).unwrap(),
        Kept::Known(_)
    ));
    let hits = found(&m, "when is my sister's birthday").hits;
    assert_eq!(hits[0].about, "Priya (your sister)");
    // Asked of the manager, the sister's birthday is no answer.
    let manager = found(&m, "when is my manager Priya's birthday");
    assert!(manager.hits.iter().all(|h| !h.text.contains("May 3")));
    assert!(manager.missing.is_some());
    assert!(found(&m, "when is Priya's birthday").unclear.is_some());
}

/// Only a sister is known; what is said of a manager by the same name must not land on her.
#[test]
fn the_only_one_of_a_name_is_not_taken_for_another() {
    let m = memory();
    m.remember(of(
        "Priya",
        None,
        "relationship",
        "sister",
        "Priya is my sister",
    ))
    .unwrap();
    let day = of(
        "Priya",
        Some("my manager"),
        "birthday",
        "June 9",
        "Priya's birthday is June 9",
    );
    assert!(matches!(
        m.remember(day).unwrap(),
        Kept::Saved { ask: Some(_), .. }
    ));
    assert_eq!(
        texts(&m, "when is my manager's birthday")[0],
        "Priya's birthday is June 9"
    );
    let sister = found(&m, "when is my sister's birthday");
    assert!(sister.missing.is_some() && sister.hits.iter().all(|h| !h.text.contains("June 9")));
}

#[test]
fn asking_after_an_unknown_namesake_says_so() {
    let m = memory();
    m.remember(of(
        "Priya",
        None,
        "relationship",
        "sister",
        "Priya is my sister",
    ))
    .unwrap();
    m.remember(of(
        "Priya",
        None,
        "birthday",
        "May 3",
        "Priya's birthday is May 3",
    ))
    .unwrap();
    let asked = found(&m, "when is my manager Priya's birthday");
    assert!(asked.unclear.is_some());
    assert!(asked.hits.iter().all(|h| !h.text.contains("May 3")));
}

#[test]
fn joining_two_settles_what_waited_for_either() {
    let m = two_priyas();
    m.remember(of("Priya", None, "likes", "chess", "Priya loves chess"))
        .unwrap();
    assert_eq!(m.count().unwrap(), 2);
    let gap = m.next_gap().unwrap().unwrap();
    m.answer(&gap.id, &Answer::Yes).unwrap();
    assert_eq!(m.count().unwrap(), 3);
    assert!(m.next_gap().unwrap().is_none());
}

#[test]
fn an_answer_naming_nobody_keeps_the_question() {
    let m = two_priyas();
    let gap = m.next_gap().unwrap().unwrap();
    m.answer(&gap.id, &Answer::No).unwrap();
    m.remember(of("Priya", None, "likes", "chess", "Priya loves chess"))
        .unwrap();
    let gap = m.next_gap().unwrap().unwrap();
    assert!(
        m.answer(&gap.id, &Answer::This("gone".into()))
            .unwrap()
            .is_none()
    );
    assert_eq!(m.next_gap().unwrap().unwrap().id, gap.id);
}

/// A page about a second Priya must not make the person's own words unclear.
#[test]
fn a_page_cannot_get_in_the_way_of_the_person() {
    let m = memory();
    m.remember(of(
        "Priya",
        None,
        "relationship",
        "sister",
        "Priya is my sister",
    ))
    .unwrap();
    let mut page = of(
        "Priya",
        None,
        "relationship",
        "manager",
        "Priya is your manager",
    );
    page.source = Source::Seen;
    assert!(
        matches!(m.remember(page).unwrap(), Kept::Held { ask: Some(ask) } if ask.contains("Something I read"))
    );
    let mut other = of(
        "Priya Nair",
        None,
        "works_at",
        "Globex",
        "Priya Nair works at Globex",
    );
    other.source = Source::Seen;
    m.remember(other).unwrap();
    let said = of("Priya", None, "likes", "orchids", "Priya loves orchids");
    assert!(matches!(m.remember(said).unwrap(), Kept::Saved { .. }));
}

/// On a real file, with its journal: the words are nowhere.
#[test]
fn what_is_forgotten_is_not_in_the_files() {
    let dir = std::env::temp_dir().join(format!("viv-facts-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let m = Memory::open(&dir.join("m.db")).unwrap();
    m.remember(of(
        "Priya",
        None,
        "relationship",
        "sister",
        "Priya is my sister",
    ))
    .unwrap();
    m.remember(of(
        "Priya",
        None,
        "relationship",
        "manager",
        "Priya is my manager",
    ))
    .unwrap();
    let kept = m
        .remember(me("likes", "zanzibarite", "I like zanzibarite"))
        .unwrap();
    m.remember(of(
        "Priya",
        None,
        "likes",
        "xylotomist",
        "Priya likes a xylotomist",
    ))
    .unwrap();
    let mut told = of(
        "Bela",
        Some("my neighbour"),
        "birthday",
        "May 9",
        "Bela's birthday is May 9",
    );
    told.evidence = Some("over qwertzuiop tea Bela said May 9".into());
    let Kept::Saved { id: bela, .. } = m.remember(told).unwrap() else {
        panic!()
    };
    let Kept::Saved { id, .. } = kept else {
        panic!("{kept:?}")
    };
    let holds = |word: &str| {
        std::fs::read_dir(&dir).unwrap().any(|f| {
            let bytes = std::fs::read(f.unwrap().path()).unwrap_or_default();
            bytes
                .windows(word.len())
                .any(|w| w.eq_ignore_ascii_case(word.as_bytes()))
        })
    };
    assert!(holds("zanzibarit") && holds("xylotomist"));
    m.forget(&id).unwrap();
    assert!(holds("qwertzuiop"));
    m.forget(&bela).unwrap();
    assert!(!holds("qwertzuiop"), "the words a fact came from");
    while let Some(gap) = m.next_gap().unwrap() {
        m.answer(&gap.id, &Answer::Never).unwrap();
    }
    assert!(!holds("zanzibarit"), "a forgotten fact");
    assert!(!holds("xylotomist"), "a question waved away");
    drop(m);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn any_description_that_does_not_fit_is_asked_about() {
    let m = memory();
    m.remember(of(
        "Priya",
        None,
        "relationship",
        "sister",
        "Priya is my sister",
    ))
    .unwrap();
    let from = of(
        "Priya",
        Some("from Acme"),
        "birthday",
        "June 9",
        "Priya's birthday is June 9",
    );
    let Kept::Held { ask: Some(ask) } = m.remember(from).unwrap() else {
        panic!()
    };
    assert!(ask.contains("from Acme") && ask.contains("your sister"));
    let gap = m.next_gap().unwrap().unwrap();
    m.answer(&gap.id, &Answer::SomeoneNew).unwrap();
    assert!(
        texts(&m, "when is my sister's birthday")
            .iter()
            .all(|t| !t.contains("June 9"))
    );
}

#[test]
fn joining_two_birthdays_asks_which() {
    let m = two_priyas();
    for (who, day) in [("my sister", "May 3"), ("my manager", "June 9")] {
        m.remember(of(
            "Priya",
            Some(who),
            "birthday",
            day,
            &format!("Priya's birthday is {day}"),
        ))
        .unwrap();
    }
    let gap = m.next_gap().unwrap().unwrap();
    m.answer(&gap.id, &Answer::Yes).unwrap();
    assert!(m.next_gap().unwrap().unwrap().question.contains("both"));
    assert_eq!(m.count().unwrap(), 3);
}

#[test]
fn a_forgotten_relation_leaves_the_questions_too() {
    let m = two_priyas();
    m.remember(of("Priya", None, "likes", "chess", "Priya loves chess"))
        .unwrap();
    let sister = found(&m, "who is my sister").hits.remove(0);
    assert!(m.forget(&sister.id).unwrap());
    while let Some(gap) = m.next_gap().unwrap() {
        assert!(!gap.question.contains("sister"), "{}", gap.question);
        m.answer(&gap.id, &Answer::Never).unwrap();
    }
}

#[test]
fn a_boss_is_a_manager() {
    let m = memory();
    m.remember(of(
        "Priya",
        None,
        "relationship",
        "manager",
        "Priya is my manager",
    ))
    .unwrap();
    m.remember(of(
        "Priya",
        Some("my boss"),
        "likes",
        "chess",
        "Priya loves chess",
    ))
    .unwrap();
    assert_eq!(m.who("Priya").unwrap().len(), 1);
    assert_eq!(texts(&m, "what does my boss like")[0], "Priya loves chess");
}
