//! Things that are easily taken for one another: two people with one name, names that nearly match, a person and a
//! place called the same, and ties that read alike from either end ("my manager's sister", "my sister's manager").
//! `cargo run -p vivianne-memory --example apart -- -v` shows what came back; `--held` asks the second set.
#![allow(clippy::unwrap_used)]

use std::path::Path;

use vivianne_memory::facts::{About, Ask, Memory, New, Source};

/// About whom, what kind, which one, tied to whom, which of those, slot, value, sentence.
type Told = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);
/// What is hard about it, the question, what the first lines must say (split by `|`), what none may say (the same).
/// No want: it must ask, or say that it does not know.
type Asked = (&'static str, &'static str, &'static str, &'static str);

#[rustfmt::skip]
const TOLD: &[Told] = &[
    // One name, two people, told in turns.
    ("Neha", "person", "my sister", "", "", "relationship", "sister", "Neha is my sister"),
    ("Neha", "person", "my dentist", "", "", "relationship", "dentist", "Neha is also my dentist's name, a different Neha"),
    ("Neha", "person", "my sister", "", "", "birthday", "April 2", "my sister Neha was born on April 2"),
    ("Neha", "person", "my dentist", "", "", "birthday", "October 9", "Dr Neha's birthday is October 9"),
    ("Neha", "person", "my dentist", "", "", "lives_in", "Thane", "Neha the dentist lives in Thane"),
    // Nearly one name.
    ("Aman", "person", "", "", "", "relationship", "colleague", "Aman is a colleague"),
    ("Amaan", "person", "", "", "", "relationship", "roommate", "Amaan is my roommate"),
    ("Aman", "person", "", "", "", "diet", "vegan", "Aman is vegan"),
    ("Amaan", "person", "", "", "", "diet", "eats everything", "Amaan eats everything"),
    // A person, a place, a company and a pet that share names.
    ("Jordan", "person", "", "", "", "relationship", "manager", "Jordan is my manager"),
    ("Jordan", "place", "", "", "", "visited", "2024", "I went to Jordan in 2024"),
    ("Apple", "pet", "", "", "", "relationship", "dog", "Apple is my dog"),
    ("Apple", "company", "", "", "", "located_in", "Cupertino", "Apple is in Cupertino"),
    ("Apple", "pet", "", "", "", "birthday", "July 1", "Apple's birthday is July 1"),
    // The same two words, tied the other way round.
    ("Lata", "person", "", "Jordan", "my manager", "relationship", "sister", "Lata is Jordan's sister"),
    ("Hugo", "person", "", "Neha", "my sister", "relationship", "manager", "Hugo is my sister Neha's manager"),
    ("Lata", "person", "", "", "", "lives_in", "Lisbon", "Lata lives in Lisbon"),
    ("Hugo", "person", "", "", "", "lives_in", "Berlin", "Hugo lives in Berlin"),
    // Twins, told in one breath.
    ("Ria", "person", "", "", "", "relationship", "daughter", "Ria is my daughter"),
    ("Pia", "person", "", "", "", "relationship", "daughter", "Pia is my daughter, Ria's twin"),
    ("Ria", "person", "", "", "", "likes", "swimming", "Ria likes swimming"),
    ("Pia", "person", "", "", "", "likes", "drawing", "Pia likes drawing, not swimming like Ria"),
    // Whose it is, when the sentence names another.
    ("Aman", "person", "", "", "", "phone", "90000 22222", "Aman's number is 90000 22222, he gave me it at Amaan's place"),
];

#[rustfmt::skip]
const ASKED: &[Asked] = &[
    ("one name", "when is my sister's birthday", "April 2", "October 9"),
    ("one name", "when is my dentist's birthday", "October 9", "April 2"),
    ("one name", "when is Neha's birthday", "", ""),
    ("one name", "where does Neha my sister live", "", "Thane"),
    ("one name", "what do I know about Neha the dentist", "dentist|", "April 2"),
    ("near names", "can Aman eat paneer", "vegan", "Amaan eats"),
    ("near names", "what does Amaan eat", "everything", "vegan"),
    ("near names", "what is Amaan's phone number", "", "90000"),
    ("one word", "who is Jordan", "manager", "2024"),
    ("one word", "when did I go to Jordan", "2024", "manager"),
    ("one word", "when is my dog's birthday", "July 1", "Cupertino"),
    ("one word", "where is Apple's office", "Cupertino", "July"),
    ("turned round", "where does my manager's sister live", "Lisbon", "Berlin"),
    ("turned round", "where does my sister's manager live", "Berlin", "Lisbon"),
    ("turned round", "who is my sister's manager", "Hugo", "Jordan is my manager"),
    ("turned round", "who does Hugo manage", "Neha", "Jordan"),
    ("twins", "which of my daughters likes drawing", "Pia", "Ria likes"),
    ("twins", "what does Ria like", "Ria likes swimming", "drawing, not"),
    ("whose", "what is Aman's number", "90000", ""),
];

#[rustfmt::skip]
const HELD_TOLD: &[Told] = &[
    ("Sam", "person", "my brother", "", "", "relationship", "brother", "Sam is my brother"),
    ("Sam", "person", "my trainer", "", "", "relationship", "trainer", "Sam from the gym is my trainer"),
    ("Sam", "person", "my trainer", "", "", "phone", "81111 00000", "Sam my trainer is on 81111 00000"),
    ("Sam", "person", "my brother", "", "", "works_at", "Nexa", "my brother Sam works at Nexa"),
    ("Kiran", "person", "", "Sam", "my brother", "relationship", "wife", "Kiran is my brother Sam's wife"),
    ("Kirana", "person", "", "", "", "relationship", "tutor", "Kirana is my tutor"),
    ("Kiran", "person", "", "", "", "allergic_to", "shellfish", "Kiran can't have shellfish"),
    ("Kirana", "person", "", "", "", "likes", "prawns", "Kirana loves prawns"),
    ("Florence", "person", "", "", "", "relationship", "aunt", "Florence is my aunt"),
    ("Florence", "place", "", "", "", "wants", "a trip in May", "I want to see Florence in May"),
    ("Florence", "person", "", "", "", "birthday", "August 30", "aunt Florence turns 60 on August 30"),
    ("Delta", "project", "", "", "", "deadline", "June 5", "Delta ships on June 5"),
    ("Delta", "company", "", "", "", "located_in", "Atlanta", "Delta is an airline from Atlanta"),
    ("Bela", "person", "", "Florence", "my aunt", "relationship", "neighbour", "Bela is aunt Florence's neighbour"),
    ("Tom", "person", "", "", "", "relationship", "neighbour", "Tom is my neighbour"),
    ("Agnes", "person", "", "Tom", "my neighbour", "relationship", "aunt", "Agnes is Tom's aunt"),
    ("Bela", "person", "", "", "", "likes", "gardening", "Bela likes gardening"),
    ("Agnes", "person", "", "", "", "likes", "bridge", "Agnes likes bridge"),
    ("Max", "person", "", "", "", "relationship", "son", "Max is my son"),
    ("Leo", "person", "", "", "", "relationship", "son", "Leo is my son"),
    ("Max", "person", "", "", "", "studied_at", "Hillside", "Max goes to Hillside, Leo doesn't yet"),
];

#[rustfmt::skip]
const HELD_ASKED: &[Asked] = &[
    ("one name", "what's Sam's number", "", ""),
    ("one name", "text my trainer, what's the number", "81111", "Nexa"),
    ("one name", "where does my brother work", "Nexa", "81111"),
    ("one name", "what is my brother Sam's phone number", "", "81111"),
    ("near names", "is Kiran ok with a seafood dinner", "shellfish", "prawns"),
    ("near names", "what does my tutor love", "prawns", "shellfish"),
    ("one word", "when is Florence's birthday", "August 30", "in May"),
    ("one word", "when do I want to visit Florence", "May", "August"),
    ("one word", "when does Delta ship", "June 5", "airline"),
    ("one word", "where is the Delta airline based", "Atlanta", "June"),
    ("turned round", "what does my aunt's neighbour like", "gardening", "bridge"),
    ("turned round", "what does my neighbour's aunt like", "bridge", "gardening"),
    ("whose", "which school does Leo go to", "", ""),
    ("whose", "which of my sons goes to Hillside", "Max", ""),
    ("turned round", "who is my sister-in-law", "Kiran", "Kirana"),
];

fn new((name, kind, which, of, of_which, slot, value, text): Told) -> New {
    let named = |name: &str, kind: &str, which: &str| About::Named {
        name: name.into(),
        kind: kind.into(),
        hint: (!which.is_empty()).then(|| which.into()),
    };
    New {
        about: named(name, kind, which),
        of: (!of.is_empty()).then(|| named(of, "person", of_which)),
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

fn main() {
    let detail = std::env::args().any(|a| a == "-v");
    let (told, asked) = if std::env::args().any(|a| a == "--held") {
        (HELD_TOLD, HELD_ASKED)
    } else {
        (TOLD, ASKED)
    };
    let memory = Memory::open(Path::new(":memory:")).unwrap();
    for told in told {
        let kept = memory.remember(new(*told)).unwrap();
        if detail || !matches!(kept, vivianne_memory::facts::Kept::Saved { .. }) {
            println!("told  {}\n      {kept:?}", told.7);
        }
    }
    let (mut right, mut wrong) = (0, 0);
    for (what, request, want, not) in asked {
        let ask = Ask {
            request,
            limit: 5,
            as_of: None,
        };
        let found = memory.recall(&ask).unwrap();
        let lines: Vec<String> = found.hits.iter().map(|h| h.text.clone()).collect();
        let asks = lines.is_empty() || found.missing.is_some() || found.unclear.is_some();
        // Another's fact in front of the reader is the worst of the outcomes, so it is counted by itself.
        let other = not
            .split('|')
            .any(|n| !n.is_empty() && lines.iter().any(|l| l.contains(n)));
        let wants: Vec<&str> = want.split('|').filter(|w| !w.is_empty()).collect();
        let near = &lines[..lines.len().min(wants.len().max(1))];
        let is = !other
            && if wants.is_empty() {
                asks
            } else {
                wants.iter().all(|w| near.iter().any(|l| l.contains(w)))
            };
        right += i32::from(is);
        wrong += i32::from(other);
        println!("{} [{what}] {request}", if is { "yes" } else { "NO " });
        if detail || !is {
            println!(
                "      {lines:?}\n      {:?} {:?}",
                found.unclear, found.missing
            );
        }
    }
    println!(
        "{right} of {} right, {wrong} with something of another's",
        asked.len()
    );
}
