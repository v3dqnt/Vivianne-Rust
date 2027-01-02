//! What can be known about someone or something. A fixed list, so every model files the same fact in the same place:
//! `employer`, `job` and `works_at` are one slot. What fits none of them is kept as plain text.

/// How many values a slot holds, and what a second one means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holds {
    /// One at a time, and it changes: the new value closes the old one.
    One,
    /// One for a thing, many for the person: a project has one deadline, a person has several.
    OnePerThing,
    /// One, for good: a second value means one of them is wrong.
    Fixed,
    /// As many as there are.
    Many,
    /// Who someone is. A second value may mean a second person.
    Identity,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Slot {
    pub name: &'static str,
    pub holds: Holds,
    /// How a question or gap names it: "Priya's birthday".
    pub says: &'static str,
    /// Other names models give it.
    also: &'static [&'static str],
    /// Words in a question that ask for it (already stemmed by hand).
    cues: &'static [&'static str],
    /// Never guessed and never asked about: kept only when the person says it, and marked private.
    pub sensitive: bool,
}

const fn slot(
    name: &'static str,
    holds: Holds,
    says: &'static str,
    also: &'static [&'static str],
    cues: &'static [&'static str],
) -> Slot {
    Slot {
        name,
        holds,
        says,
        also,
        cues,
        sensitive: false,
    }
}

const fn sensitive(name: &'static str, also: &'static [&'static str]) -> Slot {
    Slot {
        name,
        holds: Holds::Many,
        says: name,
        also,
        cues: also,
        sensitive: true,
    }
}

use super::people::COMMON;
use Holds::{Fixed, Identity, Many, One, OnePerThing};

/// "What does she like" asks for more than what was filed under `likes`: see the other slots with these words.
const LIKING: &[&str] = &[
    "like",
    "likes",
    "favourite",
    "favorite",
    "enjoy",
    "enjoys",
    "love",
    "loves",
];

#[rustfmt::skip]
static SLOTS: &[Slot] = &[
    slot("relationship", Identity, "relationship to you", &["relation", "who"], &["who"]),
    slot("works_at", One, "workplace", &["employer", "company", "workplace"], &["work", "works", "working", "worked", "employer", "company"]),
    slot("job_title", Many, "job title", &["title", "occupation", "profession", "job", "role"], &["title", "occupation", "profession", "job"]),
    slot("lives_in", One, "home city", &["home_city", "city", "location", "residence", "home"], &["live", "lives", "living", "lived", "city", "home", "based"]),
    slot("address", Many, "address", &["home_address", "street"], &["address"]),
    slot("birthday", Fixed, "birthday", &["date_of_birth", "dob", "born", "birth_date"], &["birthday", "born"]),
    slot("full_name", Many, "full name", &["surname", "last_name", "legal_name"], &["surname"]),
    slot("phone", Many, "phone number", &["mobile", "phone_number"], &["phone", "mobile", "number"]),
    slot("email", Many, "email address", &["email_address", "mail"], &["email"]),
    slot("time_zone", One, "time zone", &["timezone", "tz"], &["timezone"]),
    slot("diet", Many, "diet", &["dietary", "food_restriction"], &["diet", "eat", "eats", "vegetarian", "vegan"]),
    slot("likes", Many, "likes", &["favourite", "favorite", "enjoys", "loves"], LIKING),
    slot("interested_in", Many, "interests", &["interest", "interests", "hobby", "hobbies", "passion", "into", "follows"], &["interest", "interests", "interested", "hobby", "hobbies", "passion", "passions", "like", "likes", "enjoy", "enjoys", "into"]),
    slot("music", Many, "music", &["listens_to", "favourite_music", "favorite_music", "artist", "band"], &["music", "song", "songs", "artist", "artists", "band", "bands", "listen", "listens"]),
    slot("watches", Many, "films and shows", &["film", "movie", "show", "favourite_film", "favorite_movie"], &["film", "films", "movie", "movies", "tv", "watches"]),
    slot("reads", Many, "books", &["book", "author", "favourite_book", "favorite_book"], &["book", "books", "author", "authors", "reads"]),
    slot("food", Many, "food", &["dish", "cuisine", "favourite_food", "favorite_food", "drink"], &["food", "foods", "dish", "dishes", "cuisine", "drink", "eat", "eats"]),
    slot("plays", Many, "sports, games and instruments", &["sport", "game", "instrument"], &["sport", "sports", "game", "games", "instrument", "plays"]),
    slot("favourite_place", Many, "favourite places", &["favorite_place", "goes_to", "hangout", "regular_at", "favourite_restaurant", "favorite_restaurant"], &["place", "places", "spot", "spots", "restaurant", "restaurants", "cafe", "hangout"]),
    slot("visited", Many, "places visited", &["been_to", "travelled_to", "traveled_to", "trip", "trip_to"], &["visited", "travelled", "traveled", "trip", "trips", "places"]),
    slot("wants_to_visit", Many, "places to go", &["bucket_list", "dream_destination", "wants_to_go", "plans_to_visit"], &["visit", "travel", "destination", "destinations", "holiday", "vacation", "places"]),
    slot("grew_up_in", Many, "hometown", &["hometown", "from", "origin", "birthplace", "native_place"], &["hometown", "grew", "childhood", "birthplace"]),
    slot("located_in", Many, "location", &["area", "located_at", "neighbourhood", "neighborhood"], &["located", "area", "office", "headquarters", "hq"]),
    slot("studied_at", Many, "school", &["school", "college", "university", "studies_at"], &["school", "college", "university", "studied", "study"]),
    slot("learning", Many, "studies", &["studying", "wants_to_learn"], &["learning", "learn", "studying"]),
    slot("goal", Many, "goals", &["goals", "ambition", "dream", "aims_to"], &["goal", "goals", "ambition", "ambitions", "dream", "dreams"]),
    slot("routine", Many, "routine", &["habit", "habits", "schedule"], &["routine", "routines", "habit", "habits"]),
    slot("event", Many, "events", &["anniversary", "appointment", "plan"], &["event", "events", "anniversary", "appointment", "appointments"]),
    slot("dislikes", Many, "dislikes", &["hates", "avoids"], &["dislike", "dislikes", "hate", "hates", "avoid"]),
    slot("prefers", Many, "preferences", &["preference", "wants"], &["prefer", "prefers", "preference"]),
    slot("speaks", Many, "languages", &["language", "languages"], &["speak", "speaks", "language", "languages"]),
    slot("has", Many, "things", &["owns", "pet"], &["own", "owns", "pet"]),
    slot("deadline", OnePerThing, "deadline", &["due", "due_date"], &["deadline", "due"]),
    slot("status", OnePerThing, "status", &["state", "progress"], &["status"]),
    slot("uses", Many, "tools", &["tool", "stack", "built_with"], &["use", "uses", "stack"]),
    slot("decided", Many, "decisions", &["decision"], &["decide", "decided", "decision"]),
    slot("built", Many, "features", &["feature", "made", "shipped", "added"], &["built", "build", "made", "feature", "features", "shipped"]),
    slot("depends_on", Many, "dependencies", &["dependency", "needs", "relies_on"], &["depend", "depends", "dependency", "dependencies", "relies"]),
    slot("because", Many, "reasons", &["reason", "why", "decided_because"], &["why", "reason", "reasons", "because"]),
    slot("problem", Many, "problems", &["bug", "issue", "broke"], &["problem", "problems", "bug", "bugs", "broke", "broken", "issue", "issues"]),
    slot("fixed_by", Many, "fixes", &["fix", "solution", "solved_by"], &["fix", "fixed", "fixes", "solved", "solution"]),
    slot("came_from", Many, "origins", &["based_on", "ported_from", "forked_from"], &["ported", "forked", "based"]),
    slot("part_of", Many, "whole", &["belongs_to", "component_of"], &["belongs", "component"]),
    slot("rule", Many, "rules", &["convention", "instruction"], &["rule", "convention"]),
    sensitive("health", &["condition", "illness", "medication", "diagnosis", "allergy"]),
    sensitive("religion", &["faith"]),
    sensitive("politics", &["party", "votes_for"]),
    sensitive("sexuality", &["orientation"]),
    sensitive("money", &["salary", "income", "debt", "net_worth"]),
];

impl Slot {
    /// Whether not having it is worth a question. "What do I like" never has a whole answer; "where do I work" does.
    pub(super) fn worth_asking(&self) -> bool {
        matches!(
            self.name,
            "works_at"
                | "job_title"
                | "lives_in"
                | "address"
                | "birthday"
                | "full_name"
                | "phone"
                | "email"
                | "time_zone"
        )
    }

    /// What its value is the name of, when that is something to know more about: where someone works is a company with
    /// a place of its own.
    pub(super) fn leads_to(&self) -> Option<&'static str> {
        match self.name {
            "works_at" => Some("company"),
            "studied_at" => Some("school"),
            "lives_in" | "grew_up_in" | "located_in" | "visited" | "wants_to_visit"
            | "favourite_place" => Some("place"),
            "part_of" | "came_from" => Some("project"),
            "depends_on" => Some("thing"),
            _ => None,
        }
    }

    /// Whether it tells of work on a program, not of someone's life.
    #[must_use]
    pub fn of_code(&self) -> bool {
        matches!(
            self.name,
            "built"
                | "depends_on"
                | "because"
                | "problem"
                | "fixed_by"
                | "came_from"
                | "part_of"
                | "decided"
                | "rule"
        )
    }

    pub(super) fn cue(&self, word: &str) -> bool {
        self.cues.contains(&word)
    }
}

/// Where two people have something in common when their values are the same.
pub(super) const SHARED: &str = "'likes', 'interested_in', 'music', 'watches', 'reads', 'food', 'plays', 'uses', 'learning', 'speaks', 'dislikes', 'goal'";

/// The slot a model meant by `name`.
#[must_use]
pub fn find(name: &str) -> Option<&'static Slot> {
    let name = name.trim().to_lowercase().replace([' ', '-'], "_");
    SLOTS
        .iter()
        .find(|s| s.name == name || s.also.contains(&name.as_str()))
}

/// "Where am I from" and "where have I been" ask by words too common to be cues.
fn where_to(words: &[String]) -> Option<&'static str> {
    if words.first()? != "where" {
        return None;
    }
    match words.last()?.as_str() {
        "from" => Some("grew_up_in"),
        "been" => Some("visited"),
        _ => None,
    }
}

/// "What is her number", but not "my flight number" or "the number of retries".
fn someones(words: &[String], at: usize) -> bool {
    let before = at.checked_sub(1).map(|i| words[i].as_str());
    before.is_none_or(|w| COMMON.contains(&w) || w == "what's")
        && words.get(at + 1).is_none_or(|w| w != "of")
}

/// The slots a question asks for. `words` are lower-case.
pub(super) fn asked(words: &[String]) -> Vec<&'static Slot> {
    SLOTS
        .iter()
        .filter(|s| {
            words.iter().enumerate().any(|(at, w)| {
                s.cues.contains(&w.as_str()) && (w != "number" || someones(words, at))
            }) || where_to(words) == Some(s.name)
        })
        .collect()
}

/// Words that make a guess about a person a sensitive one, whatever slot it was filed under.
// ponytail: a word list, English only. It guards guesses, not what the person says; a System One question would catch
// the rest.
const TOUCHY: &[&str] = &[
    "cancer",
    "diabetes",
    "diabetic",
    "depression",
    "depressed",
    "anxiety",
    "pregnant",
    "pregnancy",
    "hiv",
    "autistic",
    "adhd",
    "therapy",
    "therapist",
    "medication",
    "disability",
    "hindu",
    "muslim",
    "christian",
    "jewish",
    "sikh",
    "buddhist",
    "atheist",
    "gay",
    "lesbian",
    "bisexual",
    "transgender",
    "queer",
    "salary",
    "bankrupt",
    "caste",
    // Places that tell the same things: who was seen going there.
    "clinic",
    "hospital",
    "mosque",
    "church",
    "temple",
    "synagogue",
    "gurdwara",
    "rehab",
];

/// Whether `text`, about a person called `name`, touches on something sensitive. A name is no belief: Christian.
pub(super) fn touchy(text: &str, name: &str) -> bool {
    let name = super::people::words(name);
    super::people::words(text)
        .iter()
        .any(|w| TOUCHY.contains(&w.as_str()) && !name.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn different_names_for_one_thing_are_one_slot() {
        assert_eq!(find("Employer"), find("works at"));
        assert_eq!(find("date-of-birth").unwrap().name, "birthday");
        assert!(find("shoe size").is_none());
    }

    #[test]
    fn places_and_interests_have_their_own() {
        for (name, slot) in [
            ("hobby", "interested_in"),
            ("been to", "visited"),
            ("bucket list", "wants_to_visit"),
            ("hometown", "grew_up_in"),
            ("favorite restaurant", "favourite_place"),
            ("college", "studied_at"),
        ] {
            assert_eq!(find(name).unwrap().name, slot);
        }
    }

    #[test]
    fn no_name_belongs_to_two_slots() {
        let mut names: Vec<_> = SLOTS
            .iter()
            .flat_map(|s| s.also.iter().chain([&s.name]))
            .collect();
        let all = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all);
    }
}
