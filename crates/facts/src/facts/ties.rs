//! How two people can be tied, in words: which words mean one tie, what it is from the other side, and which ties
//! are made of two others. Nothing here is stored. What follows from a tie is worked out when it is asked for, so it is
//! gone as soon as the tie is.

/// Ties that are one, seen from either side. The first `whole` words of a side cover the rest: a "sibling" may be a
/// brother.
struct Tie {
    whole: usize,
    one: &'static [&'static str],
    /// The same tie from the other end. Empty when it is the same words.
    other: &'static [&'static str],
}

const fn tie(whole: usize, one: &'static [&'static str], other: &'static [&'static str]) -> Tie {
    Tie { whole, one, other }
}

#[rustfmt::skip]
const TIES: &[Tie] = &[
    tie(2, &["partner", "spouse", "husband", "wife", "girlfriend", "boyfriend", "fiance", "fiancee"], &[]),
    tie(1, &["parent", "mother", "father"], &["child", "kid", "son", "daughter"]),
    tie(1, &["sibling", "brother", "sister"], &[]),
    tie(1, &["friend", "best friend", "close friend", "old friend"], &[]),
    tie(1, &["colleague"], &[]),
    tie(1, &["roommate"], &[]),
    tie(1, &["neighbour"], &[]),
    tie(1, &["cousin"], &[]),
    tie(1, &["co founder", "cofounder"], &[]),
    tie(1, &["manager"], &["report", "direct report", "employee", "assistant"]),
    tie(1, &["mentor"], &["mentee"]),
    tie(1, &["teacher", "tutor", "professor"], &["student"]),
    tie(1, &["doctor"], &["patient"]),
    tie(1, &["landlord"], &["tenant"]),
    tie(1, &["client", "customer"], &["supplier", "vendor", "contractor"]),
];

/// Ties made of others: an uncle is a parent's brother.
#[rustfmt::skip]
const MADE: &[(&str, &[&str])] = &[
    ("uncle", &["parent", "brother"]),
    ("aunt", &["parent", "sister"]),
    ("grandparent", &["parent", "parent"]),
    ("grandmother", &["parent", "mother"]),
    ("grandfather", &["parent", "father"]),
    ("grandson", &["child", "son"]),
    ("granddaughter", &["child", "daughter"]),
    ("nephew", &["sibling", "son"]),
    ("niece", &["sibling", "daughter"]),
    ("cousin", &["parent", "sibling", "child"]),
    ("mother in law", &["partner", "mother"]),
    ("father in law", &["partner", "father"]),
    ("brother in law", &["partner", "brother"]),
    ("brother in law", &["sibling", "husband"]),
    ("sister in law", &["partner", "sister"]),
    ("sister in law", &["sibling", "wife"]),
];

const HE: &[&str] = &[
    "husband",
    "boyfriend",
    "fiance",
    "father",
    "son",
    "brother",
    "uncle",
    "nephew",
    "grandfather",
    "grandson",
];
const SHE: &[&str] = &[
    "wife",
    "girlfriend",
    "fiancee",
    "mother",
    "daughter",
    "sister",
    "aunt",
    "niece",
    "grandmother",
    "granddaughter",
];

/// The words that say the same of someone as `label` does, and those that say otherwise: a mother is nobody's father.
/// Both empty for a word that says neither.
pub(super) fn agrees(label: &str) -> (&'static [&'static str], &'static [&'static str]) {
    if HE.contains(&label) {
        (HE, SHE)
    } else if SHE.contains(&label) {
        (SHE, HE)
    } else {
        (&[], &[])
    }
}

/// Words for a tie that more often mean a thing: "my report" is a document, "my client" a program.
pub(super) fn thing(label: &str) -> bool {
    [
        "report",
        "client",
        "customer",
        "parent",
        "child",
        "vendor",
        "supplier",
        "contractor",
        "assistant",
        "employee",
        "student",
        "partner",
    ]
    .contains(&label)
}

/// The words for the same tie that `label` covers: all of them for "sibling", itself for "brother".
pub(super) fn covers(label: &str) -> Vec<&str> {
    for tie in TIES {
        for side in [tie.one, tie.other] {
            if side.iter().take(tie.whole).any(|w| *w == label) {
                return side.to_vec();
            }
        }
    }
    vec![label]
}

/// The words someone is called by the person who calls them `label`. A best friend may not think so too.
pub(super) fn back(label: &str) -> &'static [&'static str] {
    if label.ends_with(" friend") {
        return &[];
    }
    for tie in TIES {
        if tie.one.contains(&label) {
            return if tie.other.is_empty() {
                tie.one
            } else {
                tie.other
            };
        }
        if tie.other.contains(&label) {
            return tie.one;
        }
    }
    &[]
}

/// The ways `label` is made of other ties.
pub(super) fn made(label: &str) -> impl Iterator<Item = &'static [&'static str]> {
    MADE.iter()
        .filter(move |(is, _)| *is == label)
        .map(|(_, of)| *of)
}

/// Whether `label` is a word for a tie between people.
pub(super) fn known(label: &str) -> bool {
    TIES.iter()
        .any(|t| t.one.contains(&label) || t.other.contains(&label))
        || made(label).next().is_some()
}

/// One word for the tie and all that are the same: what a question about it is filed under.
pub(super) fn kind(label: &str) -> &str {
    TIES.iter()
        .flat_map(|t| [t.one, t.other])
        .find(|side| side.contains(&label))
        .map_or(label, |side| side[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tie_reads_from_both_ends() {
        assert!(back("wife").contains(&"husband"));
        assert!(back("report").contains(&"manager"));
        assert!(back("best friend").is_empty());
        assert!(covers("sibling").contains(&"brother"));
        assert_eq!(covers("brother"), ["brother"]);
        assert!(known("uncle") && !known("build"));
        // Every tie that others are made of is itself a tie.
        for (_, of) in MADE {
            assert!(of.iter().all(|w| {
                TIES.iter()
                    .any(|t| t.one.contains(w) || t.other.contains(w))
            }));
        }
    }
}
