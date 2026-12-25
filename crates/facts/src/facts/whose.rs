//! Whose a fact is, and for a tie between two people, whose at both ends. Decides, or says what has to be asked.

use rusqlite::Connection;

use super::people::{self, norm};
use super::slots::{Holds, Slot};
use super::store::{self, ME, Sql};
use super::{About, Kept, New, Source, gaps, keep, links};

/// The ends of a fact, once they are known.
pub(super) struct Ends {
    pub(super) subject: i64,
    /// For who someone is, whose.
    pub(super) to: Option<i64>,
    pub(super) ask: Option<String>,
}

enum Who {
    Is(i64),
    /// Kept as someone new, who may be someone known.
    Perhaps {
        id: i64,
        ask: String,
    },
    Unclear(Option<String>),
    Refused(&'static str),
}

/// Who someone is to someone: the `is` of `to`.
struct Tied {
    is: String,
    to: i64,
}

/// "my sister" and "my sister's husband" say who someone is. "from Acme" does not.
fn tied(conn: &Connection, hint: &str) -> Sql<Option<Tied>> {
    let hint = hint.trim().replace('\u{2019}', "'");
    if let Some((owner, is)) = hint.rsplit_once("'s ") {
        let is = people::relation(is);
        let to = meant(conn, owner)?.filter(|_| (1..=3).contains(&is.split(' ').count()));
        return Ok(to.map(|to| Tied { is, to }));
    }
    let is = people::relation(&hint);
    Ok(is
        .strip_prefix("my ")
        .or_else(|| is.strip_prefix("your "))
        .filter(|is| is.split(' ').count() <= 3)
        .map(|is| Tied {
            is: is.to_owned(),
            to: ME,
        }))
}

/// The one person "Priya" or "my sister" can mean.
fn meant(conn: &Connection, text: &str) -> Sql<Option<i64>> {
    let ids: Vec<i64> = match tied(conn, text)? {
        Some(t) => links::tied_to(conn, t.to, &t.is, links::NOW)?
            .into_iter()
            .map(|(id, _)| id)
            .collect(),
        None => people::people(conn, people::called(conn, &norm(text))?, true)?,
    };
    Ok(match ids[..] {
        [id] => Some(id),
        _ => None,
    })
}

/// Both ends of `new`, or what became of it when they are not clear.
pub(super) fn ends(conn: &Connection, new: &New, slot: Option<&Slot>) -> Sql<Result<Ends, Kept>> {
    let identity = slot.is_some_and(|s| s.holds == Holds::Identity);
    let mut asks = None;
    let to = match (&new.of, identity) {
        (_, false) => None,
        (None, true) => Some(ME),
        (Some(of), true) => match pick(conn, new, of, None, true)? {
            Who::Is(id) => Some(id),
            Who::Perhaps { id, ask } => {
                asks = Some(ask);
                Some(id)
            }
            Who::Unclear(ask) => return Ok(Err(Kept::Held { ask })),
            Who::Refused(why) => return Ok(Err(Kept::Refused(why))),
        },
    };
    let tie = to.map(|to| Tied {
        is: people::relation(&new.value),
        to,
    });
    let undone = match pick(conn, new, &new.about, tie, false)? {
        Who::Is(id) if Some(id) == to && id != ME => {
            Kept::Refused("Nobody is that to themselves: say who the two are.")
        }
        Who::Is(id) => {
            introduced(conn, new, id)?;
            return Ok(Ok(Ends {
                subject: id,
                to: to.filter(|to| *to != id),
                ask: asks,
            }));
        }
        Who::Perhaps { id, ask } => {
            introduced(conn, new, id)?;
            return Ok(Ok(Ends {
                subject: id,
                to,
                ask: Some(ask),
            }));
        }
        Who::Unclear(ask) => Kept::Held { ask },
        Who::Refused(why) => Kept::Refused(why),
    };
    if let Some(to) = to {
        store::let_go(conn, to)?;
    }
    Ok(Err(undone))
}

/// Keeps who someone is when it was said in passing: "my manager Priya's birthday is May 3".
pub(super) fn introduced(conn: &Connection, new: &New, id: i64) -> Sql<()> {
    let About::Named {
        name,
        hint: Some(hint),
        ..
    } = &new.about
    else {
        return Ok(());
    };
    let identity = new
        .slot
        .as_deref()
        .and_then(super::slots::find)
        .is_some_and(|s| s.holds == Holds::Identity);
    if new.source != Source::Said || identity {
        return Ok(());
    }
    let Some(Tied { is, to }) = tied(conn, hint)? else {
        return Ok(());
    };
    if to == id || someone(conn, id, to)? {
        return Ok(());
    }
    let (whose, of) = if to == ME {
        ("my".to_owned(), None)
    } else {
        (
            format!("{}'s", people::name(conn, to)?),
            Some(About::Known(people::uid(conn, to)?)),
        )
    };
    let told = New {
        about: About::Known(people::uid(conn, id)?),
        of,
        slot: Some("relationship".into()),
        text: format!("{} is {whose} {is}", name.trim()),
        value: is,
        source: new.source,
        began: None,
        ended: None,
        learned: new.learned,
        // Its source words belong to the fact they came with, and go when that is forgotten.
        evidence: None,
    };
    keep(conn, &told)?;
    Ok(())
}

/// Those known by a name who are of the kind meant.
fn known(conn: &Connection, name: &str, kind: &str) -> Sql<Vec<i64>> {
    let all = people::called(conn, name)?;
    if kind.is_empty() {
        let persons = people::people(conn, all.clone(), true)?;
        return Ok(if persons.is_empty() { all } else { persons });
    }
    let (mut same, mut nobody) = (Vec::new(), Vec::new());
    for id in all {
        if people::one_sort(kind, &people::kind(conn, id)?) {
            same.push(id);
        } else if people::is_person(conn, id)? && !someone(conn, id, ME)? {
            nobody.push(id);
        }
    }
    // One of whom only the name was known, taken for a person, may turn out to be the dog.
    let loose = same.is_empty() && ["pet", "thing"].contains(&kind);
    Ok(if loose { nobody } else { same })
}

/// Who `about` is, which is an end of `new`; `tie` is who it says they are.
fn pick(conn: &Connection, new: &New, about: &About, tie: Option<Tied>, far: bool) -> Sql<Who> {
    let (name, kind, hint) = match about {
        About::Me => return Ok(Who::Is(ME)),
        About::Known(uid) => {
            return Ok(people::from_uid(conn, uid)?.map_or(
                Who::Refused("Nobody by that id is known any more."),
                Who::Is,
            ));
        }
        About::Named { name, kind, hint } => (name.trim(), kind, hint.as_deref()),
    };
    let full = norm(name);
    if full.is_empty() {
        return Ok(Who::Refused("Say who or what it is about."));
    }
    let mut known = known(conn, &full, kind)?;
    let kind = if kind.is_empty() {
        "person"
    } else {
        kind.as_str()
    };
    let tie = match (tie, hint) {
        (None, Some(hint)) => tied(conn, hint)?,
        (tie, _) => tie,
    };
    if let Some(tie) = &tie {
        for id in &known {
            if is(conn, *id, tie)? {
                return Ok(Who::Is(*id));
            }
        }
    }
    // Described, and none of them is that.
    let mut strange = false;
    let mut fitting = false;
    if let Some(hint) = hint.filter(|_| tie.as_ref().is_none_or(|t| t.to == ME)) {
        let fits = people::described(conn, &known, hint)?;
        if fits.is_empty() {
            strange = !people::telling(hint).is_empty();
        } else {
            known = fits;
            fitting = true;
        }
    }
    if known.len() > 1 && new.source == Source::Said {
        let spoken = people::spoken_of(conn, &known)?;
        if !spoken.is_empty() {
            known = spoken;
        }
    }
    match known[..] {
        [] => {
            // "Priya Sharma", when a plain "Priya" is known: maybe her, so it is asked, not assumed.
            let first = full.split(' ').next().unwrap_or_default();
            let mut plain = Vec::new();
            if kind == "person" && first != full {
                for id in people::people(conn, people::called(conn, first)?, true)? {
                    if norm(&people::name(conn, id)?) == first {
                        plain.push(id);
                    }
                }
            }
            match plain[..] {
                [other] => {
                    let ask = format!(
                        "Is {name} the same person as {}?",
                        people::known_as(conn, other)?
                    );
                    perhaps(conn, new, (name, kind), other, ask, far)
                }
                _ => Ok(Who::Is(people::add(conn, name, kind)?)),
            }
        }
        [id] => match tie {
            Some(tie) if someone(conn, id, tie.to)? => {
                let whose = if tie.to == ME {
                    "your".to_owned()
                } else {
                    format!("{}'s", people::name(conn, tie.to)?)
                };
                let ask = format!(
                    "Is {} also {whose} {}, or is that another {name}?",
                    people::known_as(conn, id)?,
                    tie.is
                );
                perhaps(conn, new, (name, kind), id, ask, far)
            }
            None if strange && people::apart(conn, id)?.is_some() => {
                let ask = format!(
                    "Is this {name} ({}) {}, or another {name}?",
                    hint.unwrap_or_default().trim(),
                    people::known_as(conn, id)?
                );
                let asked = gaps::who(conn, &full, new, far, &ask)?;
                Ok(Who::Unclear(asked.then_some(ask)))
            }
            None if !fitting && gaps::doubted(conn, &full, new.source)? => {
                let ask = format!(
                    "Is this {name} {}, or another {name}?",
                    people::known_as(conn, id)?
                );
                let asked = gaps::who(conn, &full, new, far, &ask)?;
                Ok(Who::Unclear(asked.then_some(ask)))
            }
            _ => Ok(Who::Is(id)),
        },
        _ => {
            let ask = which(conn, name, &known)?;
            let asked = gaps::who(conn, &full, new, far, &ask)?;
            Ok(Who::Unclear(asked.then_some(ask)))
        }
    }
}

/// It may be `known`, or someone new. What the person says is kept as someone new until they answer; what was only
/// read waits, so a page cannot fill memory with people.
fn perhaps(
    conn: &Connection,
    new: &New,
    (name, kind): (&str, &str),
    known: i64,
    ask: String,
    far: bool,
) -> Sql<Who> {
    if new.source != Source::Said {
        let from = if new.source == Source::Seen {
            "Something I read says"
        } else {
            "I took it that"
        };
        let ask = format!("{from} \"{}\". {ask}", new.text.trim());
        let asked = gaps::who(conn, &norm(name), new, far, &ask)?;
        return Ok(Who::Unclear(asked.then_some(ask)));
    }
    let id = people::add(conn, name, kind)?;
    gaps::same(conn, known, id, &ask)?;
    Ok(Who::Perhaps { id, ask })
}

fn is(conn: &Connection, id: i64, tie: &Tied) -> Sql<bool> {
    conn.prepare_cached(
        "SELECT EXISTS (SELECT 1 FROM facts WHERE subject = ?1 AND slot = 'relationship' AND object = ?2 AND value = ?3
           AND ended IS NULL)",
    )?
    .query_row(rusqlite::params![id, tie.to, tie.is], |r| r.get(0))
}

/// Whether it is already known who `id` is to `to`.
pub(super) fn someone(conn: &Connection, id: i64, to: i64) -> Sql<bool> {
    conn.prepare_cached(
        "SELECT EXISTS (SELECT 1 FROM facts WHERE subject = ?1 AND slot = 'relationship' AND object = ?2
           AND ended IS NULL)",
    )?
    .query_row([id, to], |r| r.get(0))
}

/// "Which Priya: your sister, or your manager?"
pub(super) fn which(conn: &Connection, name: &str, ids: &[i64]) -> Sql<String> {
    let mut ids = ids.to_vec();
    ids.sort_unstable();
    let mut names = Vec::new();
    for id in ids.iter().take(4) {
        names.push(people::name(conn, *id)?);
    }
    // Two friends are told apart by their names.
    if names.iter().skip(1).any(|n| norm(n) != norm(&names[0])) {
        return Ok(format!("Which one: {}?", names.join(", or ")));
    }
    let mut apart = Vec::new();
    for id in ids.iter().take(4) {
        apart.push(match people::apart(conn, *id)? {
            Some(apart) => apart,
            None => match people::kind(conn, *id)?.as_str() {
                kind @ ("company" | "school" | "place" | "project" | "pet") => {
                    format!("the {kind}")
                }
                _ => people::name(conn, *id)?,
            },
        });
    }
    if ids.len() > 4 {
        apart.push("someone else".to_owned());
    }
    Ok(format!("Which {name}: {}?", apart.join(", or ")))
}
