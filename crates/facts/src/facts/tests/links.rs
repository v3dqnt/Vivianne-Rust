//! What follows from several facts, and what must not.

use super::*;

fn about(name: &str, kind: &str) -> About {
    About::Named {
        name: name.into(),
        kind: kind.into(),
        hint: None,
    }
}

/// "`name` is `whose`'s `is`".
pub(super) fn tie(name: &str, whose: &str, is: &str) -> New {
    New {
        of: Some(about(whose, "person")),
        ..of(
            name,
            None,
            "relationship",
            is,
            &format!("{name} is {whose}'s {is}"),
        )
    }
}

pub(super) fn mine(name: &str, is: &str) -> New {
    of(
        name,
        None,
        "relationship",
        is,
        &format!("{name} is my {is}"),
    )
}

pub(super) fn tell(m: &Memory, facts: impl IntoIterator<Item = New>) -> Vec<String> {
    facts
        .into_iter()
        .map(|f| match m.remember(f.clone()).unwrap() {
            Kept::Saved { id, .. } => id,
            other => panic!("{f:?}: {other:?}"),
        })
        .collect()
}

fn sister_and_husband() -> (Memory, Vec<String>) {
    let m = memory();
    let ids = tell(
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
    (m, ids)
}

const HIS: &str = "when is my sister's husband's birthday";

#[test]
fn a_chain_is_followed_and_shows_its_steps() {
    let (m, _) = sister_and_husband();
    let hit = found(&m, HIS).hits.remove(0);
    assert_eq!(hit.text, "Rahul's birthday is June 12");
    assert_eq!(hit.via, ["Priya is my sister", "Rahul is Priya's husband"]);
    assert_eq!(hit.about, "Rahul (Priya's husband)");
}

#[test]
fn a_forgotten_or_ended_tie_takes_what_followed_with_it() {
    let (m, ids) = sister_and_husband();
    assert!(m.forget(&ids[2]).unwrap());
    let after = found(&m, HIS);
    assert!(after.hits.is_empty(), "{after:?}");
    assert_eq!(after.missing.as_deref(), Some("Who is Priya's husband?"));

    let (m, ids) = sister_and_husband();
    let then = when::wall(now()) + 1_000;
    m.change(|c| store::close(c, &ids[2], then, "")).unwrap();
    assert!(found(&m, HIS).hits.is_empty());
    // It was so before.
    let before = m
        .recall(&Ask {
            request: HIS,
            limit: 5,
            as_of: Some(then - 1),
        })
        .unwrap();
    assert_eq!(before.hits[0].text, "Rahul's birthday is June 12");
}

/// The worst answer is a sure one about the wrong person.
#[test]
fn a_missing_step_is_asked_for_and_nobody_else_answers() {
    let (m, _) = sister_and_husband();
    for (request, ask) in [
        (
            "when is my sister's daughter's birthday",
            "Who is Priya's daughter?",
        ),
        ("when is my brother's birthday", "Who is your brother?"),
        ("who is my wife", "Who is your wife?"),
        ("when is the mother of Rahul born", "Who is Rahul's mother?"),
        (
            "where is my sister's company's address",
            "What is Priya's workplace?",
        ),
    ] {
        let found = found(&m, request);
        assert!(found.hits.is_empty(), "{request}: {found:?}");
        assert_eq!(found.missing.as_deref(), Some(ask), "{request}");
    }
    // Told, it is no longer a question.
    tell(&m, [tie("Tara", "Priya", "daughter")]);
    while let Some(gap) = m.next_gap().unwrap() {
        assert_ne!(gap.question, "Who is Priya's daughter?");
        m.answer(&gap.id, &Answer::Never).unwrap();
    }
    assert_eq!(found(&m, "who is my wife").missing, None);
}

#[test]
fn someone_elses_tie_is_not_the_persons() {
    let (m, _) = sister_and_husband();
    assert_eq!(found(&m, "who is my husband").hits, []);
    // Both are friends, of two people.
    tell(&m, [mine("Omar", "friend"), tie("Omar", "Priya", "friend")]);
    assert_eq!(
        texts(&m, "who is Priya's friend")[0],
        "Omar is Priya's friend"
    );
}

#[test]
fn ties_read_from_the_other_end_and_add_up() {
    let m = memory();
    tell(
        &m,
        [
            mine("Meera", "mother"),
            tie("Arjun", "Meera", "brother"),
            of("Arjun", None, "lives_in", "Jaipur", "Arjun lives in Jaipur"),
            mine("Priya", "sister"),
            tie("Rahul", "Priya", "husband"),
            tie("Sana", "Rahul", "manager"),
        ],
    );
    assert_eq!(
        texts(&m, "where does my uncle live")[0],
        "Arjun lives in Jaipur"
    );
    let brother = found(&m, "who is my brother-in-law").hits.remove(0);
    assert_eq!(brother.about, "Rahul (Priya's husband)");
    assert_eq!(found(&m, "who is Rahul's wife").hits[0].via.len(), 0);
    assert!(texts(&m, "who is Sana's report")[0].contains("Rahul"));
    // An aunt is a parent's sister, and only a brother is known.
    assert!(found(&m, "where does my aunt live").hits.is_empty());
}

#[test]
fn a_tie_is_learned_in_passing() {
    let m = memory();
    tell(&m, [mine("Priya", "sister")]);
    tell(
        &m,
        [of(
            "Rahul",
            Some("my sister's husband"),
            "likes",
            "cricket",
            "Rahul likes cricket",
        )],
    );
    assert_eq!(
        texts(&m, "what does my sister's husband like")[0],
        "Rahul likes cricket"
    );
}

#[test]
fn which_one_is_asked_at_either_end() {
    let m = memory();
    tell(&m, [mine("Priya", "sister")]);
    let mut other = mine("Priya", "manager");
    other.about = About::Named {
        name: "Priya".into(),
        kind: "person".into(),
        hint: Some("my manager".into()),
    };
    m.remember(other).unwrap();
    while let Some(gap) = m.next_gap().unwrap() {
        m.answer(&gap.id, &Answer::No).unwrap();
    }
    let held = m.remember(tie("Rahul", "Priya", "husband")).unwrap();
    assert!(matches!(held, Kept::Held { ask: Some(_) }), "{held:?}");
    let sister = m
        .who("Priya")
        .unwrap()
        .into_iter()
        .find(|(_, is)| is.contains("sister"))
        .unwrap();
    let gap = m.next_gap().unwrap().unwrap();
    m.answer(&gap.id, &Answer::This(sister.0)).unwrap();
    assert_eq!(
        found(&m, "who is my sister's husband").hits[0].about,
        "Rahul (Priya's husband)"
    );
    assert!(found(&m, "who is my manager's husband").hits.is_empty());
}

#[test]
fn what_a_page_says_of_a_tie_does_not_stand_beside_the_persons_word() {
    let (m, _) = sister_and_husband();
    let mut planted = tie("Mallory", "Priya", "husband");
    planted.source = Source::Seen;
    m.remember(planted).unwrap();
    let hits = found(&m, "who is my sister's husband").hits;
    assert!(hits[0].about.starts_with("Rahul"));
    // An answer is only as sure as its least sure step.
    let mut seen = tie("Zoya", "Rahul", "sister");
    seen.source = Source::Seen;
    m.remember(seen).unwrap();
    tell(
        &m,
        [of("Zoya", None, "lives_in", "Goa", "Zoya lives in Goa")],
    );
    let hit = found(&m, "where does Rahul's sister live").hits.remove(0);
    assert_eq!(
        (hit.text.as_str(), hit.source),
        ("Zoya lives in Goa", Source::Seen)
    );
}

#[test]
fn places_hold_places_and_people_are_found_by_several_things() {
    let m = memory();
    let mut area = of(
        "Hauz Khas",
        None,
        "located_in",
        "Delhi",
        "Hauz Khas is in Delhi",
    );
    area.about = about("Hauz Khas", "place");
    tell(
        &m,
        [
            area,
            me("lives_in", "Delhi", "I live in Delhi"),
            mine("Dev", "best friend"),
            of(
                "Dev",
                None,
                "lives_in",
                "Hauz Khas",
                "Dev lives in Hauz Khas",
            ),
            of("Dev", None, "likes", "chess", "Dev loves chess"),
            mine("Omar", "friend"),
            of("Omar", None, "lives_in", "Mumbai", "Omar lives in Mumbai"),
            of("Omar", None, "likes", "chess", "Omar loves chess"),
            of(
                "Zed",
                None,
                "wants_to_visit",
                "Delhi",
                "Zed wants to see Delhi",
            ),
        ],
    );
    let hits = found(&m, "who do I know in Delhi").hits;
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].via, ["Hauz Khas is in Delhi"]);
    let hits = texts(&m, "which of my friends in Delhi loves chess");
    assert!(
        hits.iter().all(|h| h.contains("Dev")) && !hits.is_empty(),
        "{hits:?}"
    );
    assert_eq!(texts(&m, "do I live in Delhi")[0], "I live in Delhi");
}

#[test]
fn a_person_and_a_city_may_share_a_name() {
    let m = memory();
    tell(
        &m,
        [
            me("visited", "Paris", "I went to Paris"),
            mine("Paris", "cousin"),
            of(
                "Paris",
                None,
                "birthday",
                "July 1",
                "Paris was born on July 1",
            ),
        ],
    );
    assert_eq!(
        texts(&m, "when is Paris's birthday")[0],
        "Paris was born on July 1"
    );
    assert_eq!(m.who("Paris").unwrap().len(), 2);
}

#[test]
fn two_are_connected_by_what_they_share_and_never_through_the_person() {
    let m = memory();
    tell(
        &m,
        [
            mine("Dev", "friend"),
            mine("Omar", "friend"),
            of("Dev", None, "works_at", "Globex", "Dev works at Globex"),
            of("Rahul", None, "works_at", "Globex", "Rahul works at Globex"),
            of("Dev", None, "dislikes", "coffee", "Dev hates coffee"),
            of("Omar", None, "likes", "coffee", "Omar loves coffee"),
        ],
    );
    let found_ = found(&m, "how are Dev and Rahul connected");
    assert_eq!(
        found_.ways,
        [["Dev works at Globex", "Rahul works at Globex"]]
    );
    let none = found(&m, "what do Dev and Omar have in common");
    assert!(none.hits.is_empty(), "{none:?}");
    let ids = tell(
        &m,
        [of("Nina", None, "works_at", "Globex", "Nina is at Globex")],
    );
    assert_eq!(m.beside(&ids[0]).unwrap().len(), 2);
}

#[test]
fn what_is_private_connects_nobody() {
    let m = memory();
    for name in ["Dev", "Omar"] {
        m.remember(of(
            name,
            None,
            "visited",
            "Lakeside Clinic",
            &format!("{name} goes to Lakeside Clinic"),
        ))
        .unwrap();
        m.remember(of(
            name,
            None,
            "health",
            "asthma",
            &format!("{name} has asthma"),
        ))
        .unwrap();
    }
    assert!(found(&m, "how are Dev and Omar connected").hits.is_empty());
}

#[test]
fn joining_two_moves_the_ties_that_point_at_them() {
    let m = memory();
    tell(&m, [mine("Priya", "sister")]);
    tell(
        &m,
        [of(
            "Priya Sharma",
            None,
            "likes",
            "tea",
            "Priya Sharma likes tea",
        )],
    );
    let mut rahul = tie("Rahul", "Priya Sharma", "husband");
    rahul.text = "Rahul is Priya Sharma's husband".into();
    tell(&m, [rahul]);
    let gap = m.next_gap().unwrap().unwrap();
    m.answer(&gap.id, &Answer::Yes).unwrap();
    assert!(
        found(&m, "who is my sister's husband").hits[0]
            .about
            .starts_with("Rahul")
    );
}

#[test]
fn a_company_goes_when_the_last_fact_naming_it_does() {
    let m = memory();
    let ids = tell(&m, [me("works_at", "Target", "I work at Target")]);
    assert_eq!(m.who("Target").unwrap().len(), 1);
    // The word in an ordinary request raises no question.
    for request in [
        "what is the target of my build",
        "is my target right",
        "who set the target",
    ] {
        assert_eq!(found(&m, request).missing, None);
    }
    m.forget(&ids[0]).unwrap();
    assert!(m.who("Target").unwrap().is_empty());
}
