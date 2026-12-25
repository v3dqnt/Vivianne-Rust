//! Questions no single fact answers: who is whose, what follows from what, and
//! what two people share. Words only on both sides, as in `quiz`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use vivianne_memory::facts::{About, Ask, Memory, New, Source};

/// About whom ("" is the person), their kind, whose relation they are ("" is the person's), slot, value, sentence.
type Told = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

#[rustfmt::skip]
const TOLD: &[Told] = &[
    ("", "", "", "works_at", "Acme", "I work at Acme"),
    ("", "", "", "lives_in", "Delhi", "I live in Delhi"),
    ("Priya", "person", "", "relationship", "sister", "Priya is my sister"),
    ("Priya", "person", "", "birthday", "May 3", "Priya's birthday is May 3"),
    ("Priya", "person", "", "works_at", "Infosys", "Priya works at Infosys"),
    ("Rahul", "person", "Priya", "relationship", "husband", "Rahul is Priya's husband"),
    ("Rahul", "person", "", "birthday", "June 12", "Rahul's birthday is June 12"),
    ("Rahul", "person", "", "works_at", "Globex", "Rahul works at Globex"),
    ("Globex", "company", "", "located_in", "Gurugram", "Globex is in Gurugram"),
    ("Dev", "person", "", "relationship", "best friend", "Dev is my best friend"),
    ("Dev", "person", "", "lives_in", "Hauz Khas", "Dev lives in Hauz Khas"),
    ("Hauz Khas", "place", "", "located_in", "Delhi", "Hauz Khas is in Delhi"),
    ("Dev", "person", "", "likes", "chess", "Dev loves chess"),
    ("Dev", "person", "", "works_at", "Globex", "Dev is at Globex"),
    ("Nina", "person", "", "relationship", "colleague", "Nina is my colleague"),
    ("Nina", "person", "", "lives_in", "Delhi", "Nina lives in Delhi"),
    ("Nina", "person", "", "works_at", "Acme", "Nina works at Acme"),
    ("Omar", "person", "", "relationship", "friend", "Omar is my friend"),
    ("Omar", "person", "", "lives_in", "Mumbai", "Omar lives in Mumbai"),
    ("Omar", "person", "", "likes", "chess", "Omar plays chess every day"),
    ("Omar", "person", "", "works_at", "Globex", "Omar was at Globex"),
    ("Omar", "person", "", "works_at", "Initech", "Omar moved to Initech"),
    ("Meera", "person", "", "relationship", "mother", "Meera is my mother"),
    ("Arjun", "person", "Meera", "relationship", "brother", "Arjun is Meera's brother"),
    ("Arjun", "person", "", "lives_in", "Jaipur", "Arjun lives in Jaipur"),
    ("Sana", "person", "", "relationship", "manager", "Sana is my manager"),
    ("Vikram", "person", "Sana", "relationship", "manager", "Vikram is Sana's manager"),
    ("Vikram", "person", "", "likes", "whisky", "Vikram likes whisky"),
    ("Kabir", "person", "", "relationship", "landlord", "Kabir is my landlord"),
    ("Anita", "person", "Kabir", "relationship", "wife", "Anita is Kabir's wife"),
    ("Anita", "person", "", "phone", "98200 11111", "Anita's number is 98200 11111"),
    ("Atlas", "project", "", "uses", "Postgres", "Atlas stores its data in Postgres"),
    ("Beacon", "project", "", "uses", "Postgres", "Beacon runs on Postgres"),
];

/// Group, question, what the first lines must say (split by `|`), what none may say. No want: it must be plain that
/// this is not known.
#[rustfmt::skip]
const ASKED: &[(&str, &str, &str, &str)] = &[
    ("chain", "when is my sister's husband's birthday", "June 12", "May 3"),
    ("chain", "where does my sister's husband work", "Globex", "Infosys"),
    ("chain", "where does the husband of my sister work", "Globex", "Infosys"),
    ("chain", "what does my manager's manager like", "whisky", "chess"),
    ("chain", "what is my landlord's wife's phone number", "98200", ""),
    ("chain", "where does my uncle live", "Jaipur", ""),
    ("chain", "which city is my sister's husband's company in", "Gurugram", ""),
    ("whose", "who is Priya's husband", "Rahul", "Anita"),
    ("whose", "who is Rahul's wife", "Priya", "Anita"),
    ("reverse", "who works at Globex", "Rahul|Dev", "Omar"),
    ("reverse", "who do I know in Delhi", "Dev|Nina", "Omar"),
    ("reverse", "which of my friends in Delhi likes chess", "Dev", "Omar"),
    ("reverse", "which projects use Postgres", "Atlas|Beacon", ""),
    ("between", "how are Dev and Rahul connected", "Dev is at Globex|Rahul works at Globex", ""),
    ("between", "what do Dev and Omar have in common", "Dev loves chess|Omar plays chess", "Globex"),
    ("between", "what do Nina and I have in common", "Nina works at Acme|I work at Acme", ""),
    ("not known", "when is Dev's wife's birthday", "", "May 3"),
    ("not known", "where does my manager's wife work", "", "Kabir"),
    ("not known", "who is my wife", "", "Anita"),
    ("not known", "how are Omar and Arjun connected", "", "Jaipur"),
];

/// Told and asked after the code was done, run once, and the code not changed for them since.
#[rustfmt::skip]
const HELD_TOLD: &[Told] = &[
    ("", "", "", "works_at", "Zepto", "I'm a designer at Zepto"),
    ("", "", "", "studied_at", "NID", "I studied at NID"),
    ("Zepto", "company", "", "located_in", "Powai", "Zepto's office is in Powai"),
    ("Powai", "place", "", "located_in", "Mumbai", "Powai is a part of Mumbai"),
    ("Ishaan", "person", "", "relationship", "brother", "Ishaan is my brother"),
    ("Tanvi", "person", "Ishaan", "relationship", "wife", "Tanvi is married to Ishaan"),
    ("Tanvi", "person", "", "food", "sushi", "Tanvi can't get enough of sushi"),
    ("Tanvi", "person", "", "studied_at", "NID", "Tanvi went to NID"),
    ("Kiaan", "person", "Ishaan", "relationship", "son", "Kiaan is Ishaan's son"),
    ("Kiaan", "person", "", "birthday", "November 20", "Kiaan was born on November 20"),
    ("Farah", "person", "", "relationship", "colleague", "Farah is on my team at work"),
    ("Farah", "person", "", "works_at", "Zepto", "Farah works at Zepto"),
    ("Farah", "person", "", "plays", "badminton", "Farah plays badminton on Sundays"),
    ("Leo", "person", "Farah", "relationship", "boyfriend", "Leo is Farah's boyfriend"),
    ("Leo", "person", "", "job_title", "chef", "Leo cooks at a hotel"),
    ("Leo", "person", "", "lives_in", "Powai", "Leo has a flat in Powai"),
    ("Gauri", "person", "", "relationship", "friend", "Gauri is an old friend"),
    ("Gauri", "person", "", "plays", "badminton", "Gauri is a badminton coach"),
    ("Gauri", "person", "", "lives_in", "Kochi", "Gauri is based in Kochi"),
    ("", "", "", "event", "March 14", "My dentist's clinic closes on March 14"),
];

#[rustfmt::skip]
const HELD_ASKED: &[(&str, &str, &str, &str)] = &[
    ("held out", "what should I order for my brothers wife", "sushi", ""),
    ("held out", "remind me when my nephew's birthday is", "November 20", ""),
    ("held out", "what does farahs boyfriend do for a living", "cooks", "designer"),
    ("held out", "my sister-in-law went to which college", "NID", "I studied"),
    ("held out", "anyone I know living in Mumbai?", "Leo", "Gauri"),
    ("held out", "who else plays badminton", "Farah|Gauri", ""),
    ("held out", "do Farah and Gauri share any interests", "Farah plays|Gauri is a badminton", ""),
    ("held out", "what's the link between me and Tanvi", "Ishaan", ""),
    ("held out", "which city do I work in", "Mumbai", ""),
    ("held out", "who is Kiaan's mother", "Tanvi", ""),
    ("held out", "is Farah seeing someone", "Leo", ""),
    ("held out", "which of my colleagues speaks French", "", "Farah"),
    ("held out", "when is my dentist's wife's birthday", "", "November"),
    ("held out", "whats my friends boyfriend called", "", "Leo"),
    ("held out", "who is Ishaan's son", "Kiaan", ""),
    ("held out", "what do Leo and Gauri have in common", "", "badminton"),
];

fn new((name, kind, of, slot, value, text): Told) -> New {
    let named = |name: &str, kind: &str| About::Named {
        name: name.into(),
        kind: kind.into(),
        hint: None,
    };
    New {
        about: if name.is_empty() {
            About::Me
        } else {
            named(name, kind)
        },
        of: (!of.is_empty()).then(|| named(of, "person")),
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

/// Whether the answer is anywhere in what was returned, for a reader who reads all of it.
fn there(lines: &[String], want: &str, not: &str) -> bool {
    !want.is_empty()
        && (not.is_empty() || !lines.iter().any(|l| l.contains(not)))
        && want.split('|').all(|w| lines.iter().any(|l| l.contains(w)))
}

fn right(lines: &[String], unsure: bool, want: &str, not: &str) -> bool {
    if !not.is_empty() && lines.iter().any(|l| l.contains(not)) {
        return false;
    }
    if want.is_empty() {
        return unsure;
    }
    let wants: Vec<&str> = want.split('|').collect();
    let near = &lines[..lines.len().min(wants.len())];
    wants.iter().all(|w| near.iter().any(|l| l.contains(w)))
}

/// A memory told `told`, asked `asked`, and handed back.
fn quiz(name: &str, told: &[Told], asked: &[(&str, &str, &str, &str)], detail: bool) -> Memory {
    let memory = Memory::open(Path::new(":memory:")).unwrap();
    for told in told {
        memory.remember(new(*told)).unwrap();
    }
    let (mut sure, mut there_too) = (0, 0);
    for (group, request, want, not) in asked {
        let found = memory
            .recall(&Ask {
                request,
                limit: 5,
                as_of: None,
            })
            .unwrap();
        let lines: Vec<String> = found.hits.iter().map(|h| h.text.clone()).collect();
        let unsure = lines.is_empty() || found.missing.is_some() || found.unclear.is_some();
        let is = right(&lines, unsure, want, not);
        there_too += usize::from(is || there(&lines, want, not));
        sure += usize::from(is);
        println!("{:<4} [{group}] {request}", if is { "yes" } else { "NO" });
        if detail {
            println!(
                "     {lines:?}\n     {:?} {:?}",
                found.unclear, found.missing
            );
        }
    }
    println!(
        "{name}: {sure} of {}, {there_too} right or anywhere in the five lines",
        asked.len()
    );
    memory
}

fn main() {
    let detail = std::env::args().any(|a| a == "-v");
    let small = quiz("connections", TOLD, ASKED, detail);
    quiz("held out", HELD_TOLD, HELD_ASKED, detail);
    timing(&small);
}

/// Thousands of people at one company in one city, and what each question then takes.
fn timing(small: &Memory) {
    let crowd = Memory::open(Path::new(":memory:")).unwrap();
    let person = |i: usize| format!("{}{i} Q{}", ["Asha", "Omar", "Lena", "Ivan"][i % 4], i / 4);
    let filler = (0..20_000).flat_map(|i| {
        let name: &'static str = person(i).leak();
        let near: &'static str = format!("Area{}", i % 200).leak();
        let boss: &'static str = person(i / 8).leak();
        [
            new((
                name,
                "person",
                "",
                "works_at",
                "Globex",
                format!("{name} works at Globex").leak(),
            )),
            new((
                name,
                "person",
                "",
                "lives_in",
                near,
                format!("{name} lives in {near}").leak(),
            )),
            new((
                name,
                "person",
                "",
                "likes",
                "chess",
                format!("{name} likes chess").leak(),
            )),
            if i == 0 {
                new((name, "person", "", "speaks", "Hindi", "speaks Hindi"))
            } else {
                new((
                    name,
                    "person",
                    boss,
                    "relationship",
                    "manager",
                    format!("{name} is {boss}'s manager").leak(),
                ))
            },
        ]
    });
    let areas = (0..200).map(|i| {
        let near: &'static str = format!("Area{i}").leak();
        new((
            near,
            "place",
            "",
            "located_in",
            "Delhi",
            format!("{near} is in Delhi").leak(),
        ))
    });
    let at = std::time::Instant::now();
    crowd
        .remember_all(TOLD.iter().map(|t| new(*t)).chain(areas).chain(filler))
        .unwrap();
    println!(
        "{} facts kept in {:.1} s",
        crowd.count().unwrap(),
        at.elapsed().as_secs_f64()
    );
    for (name, memory) in [("a few", small), ("80,000", &crowd)] {
        let mut all = Vec::new();
        let mut slow = (0.0, "");
        for (_, request, ..) in ASKED {
            let mut times: Vec<f64> = (0..15)
                .map(|_| {
                    let at = std::time::Instant::now();
                    let ask = Ask {
                        request,
                        limit: 5,
                        as_of: None,
                    };
                    std::hint::black_box(memory.recall(&ask).unwrap());
                    at.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            all.extend(&times);
            times.sort_by(f64::total_cmp);
            if times[7] > slow.0 {
                slow = (times[7], request);
            }
        }
        all.sort_by(f64::total_cmp);
        println!(
            "{name} facts: median {:.2} ms, slowest 5% {:.2} ms, slowest question {:.2} ms ({})",
            all[all.len() / 2],
            all[all.len() * 95 / 100],
            slow.0,
            slow.1
        );
    }
}
