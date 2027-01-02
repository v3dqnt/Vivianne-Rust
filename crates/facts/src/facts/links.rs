//! What follows from several facts: who is whose, what lies in what, and how two of them are connected. Every step is
//! a fact, and every answer comes with the facts it went through. Nothing is written down, so a tie that ends or is
//! forgotten takes with it all that followed. The person is never a stop on the way: everyone is connected through
//! them.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, params};

use super::slots::SHARED;
use super::store::{self, ME, Sql};
use super::{Fact, Source, people, ties};

/// The facts an answer went through, first to last.
pub(super) type Proof = Vec<Fact>;

/// Which facts count: what is true now.
pub(super) const NOW: &str = " AND f.ended IS NULL";

/// How far one place is looked for inside another.
const DEEP: usize = 4;
/// No more places than this are looked through.
const WIDE: usize = 300;
/// With more than this many facts pointing at it, something says little about how two of them are connected.
// ponytail: a hub is not walked through backwards; two people at one large company are still found, from both ends.
const HUB: usize = 40;

/// Whoever is the `label` of `whose`: said so, said the other way round ("Rahul is Priya's husband" makes Priya his
/// wife), or made of two ties (a mother's brother is an uncle).
pub(super) fn tied_to(
    conn: &Connection,
    whose: i64,
    label: &str,
    when: &str,
) -> Sql<Vec<(i64, Proof)>> {
    let label = people::relation(label);
    let direct = one_tie(conn, whose, &label, when)?;
    if !direct.is_empty() {
        return Ok(direct);
    }
    let mut found: Vec<(i64, Proof)> = Vec::new();
    for path in ties::made(&label) {
        let mut at = vec![(whose, Proof::new())];
        for (i, tie) in path.iter().enumerate() {
            let mut next = Vec::new();
            for (id, proof) in &at {
                // The person is a stop only at an end.
                if i > 0 && *id == ME {
                    continue;
                }
                for (to, step) in one_tie(conn, *id, tie, when)? {
                    if to != whose {
                        next.push((to, [&proof[..], &step[..]].concat()));
                    }
                }
            }
            at = next;
        }
        for (id, proof) in at {
            if !found.iter().any(|(known, _)| *known == id) {
                found.push((id, proof));
            }
        }
    }
    Ok(found)
}

fn one_tie(conn: &Connection, whose: i64, label: &str, when: &str) -> Sql<Vec<(i64, Proof)>> {
    let mut found: Vec<(i64, Fact)> = Vec::new();
    for word in ties::covers(label) {
        let said = store::facts(
            conn,
            &format!(
                "facts f WHERE f.object = ?1 AND f.slot = 'relationship' AND f.value = ?2{when}"
            ),
            params![whose, word],
        )?;
        found.extend(said.into_iter().map(|f| (f.subject, f)));
    }
    let mut other: Vec<(i64, Fact)> = Vec::new();
    for word in ties::back(label) {
        let said = store::facts(
            conn,
            &format!(
                "facts f WHERE f.subject = ?1 AND f.slot = 'relationship' AND f.value = ?2 AND f.object IS NOT NULL{when}"
            ),
            params![whose, word],
        )?;
        for mut fact in said {
            let Some(id) = fact.object else { continue };
            match fits(conn, id, label)? {
                Some(true) => {}
                // Nothing says whether it is a brother or a sister, so it is likely, not known.
                None => fact.source = Source::Inferred,
                Some(false) => continue,
            }
            other.push((id, fact));
        }
    }
    // What a page says of someone does not stand beside what the person says.
    if found.iter().any(|(_, f)| f.source == Source::Said) {
        found.retain(|(_, f)| f.source == Source::Said);
    }
    found.append(&mut other);
    let mut seen = HashSet::new();
    found.retain(|(id, _)| *id != whose && seen.insert(*id));
    Ok(found.into_iter().map(|(id, f)| (id, vec![f])).collect())
}

/// Whether what is known of `id` agrees with being a `label`. `None` when nothing tells.
fn fits(conn: &Connection, id: i64, label: &str) -> Sql<Option<bool>> {
    let (same, otherwise) = ties::agrees(label);
    if same.is_empty() {
        return Ok(Some(true));
    }
    let is: Vec<String> = conn
        .prepare_cached(
            "SELECT value FROM facts WHERE subject = ?1 AND slot = 'relationship' AND ended IS NULL LIMIT 50",
        )?
        .query_map([id], |r| r.get(0))?
        .collect::<Sql<_>>()?;
    let any = |words: &[&str]| is.iter().any(|v| words.contains(&v.as_str()));
    Ok(match (any(otherwise), any(same)) {
        (true, _) => Some(false),
        (_, true) => Some(true),
        _ => None,
    })
}

/// `place`, and all that lies in it: Hauz Khas in Delhi, a company in Hauz Khas.
pub(super) fn within(conn: &Connection, place: i64, when: &str) -> Sql<Vec<(i64, Proof)>> {
    let mut all = vec![(place, Proof::new())];
    let mut from = 0;
    for _ in 0..DEEP {
        let to = all.len();
        for i in from..to {
            let inside = store::facts(
                conn,
                &format!(
                    "facts f WHERE f.object = ?1 AND f.slot = 'located_in' AND f.private = 0{when} LIMIT ?2"
                ),
                params![all[i].0, WIDE],
            )?;
            for fact in inside {
                if all.len() < WIDE && !all.iter().any(|(id, _)| *id == fact.subject) {
                    let mut proof = vec![fact];
                    let id = proof[0].subject;
                    proof.extend(all[i].1.iter().cloned());
                    all.push((id, proof));
                }
            }
        }
        from = to;
    }
    Ok(all)
}

/// Something two people can both have: someone or something known, or a value they share, like a taste.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Node {
    Of(i64),
    Value(String),
}

/// Everything one fact away from `id`.
fn near(conn: &Connection, id: i64, start: bool, when: &str) -> Sql<Vec<(Node, Fact)>> {
    let mut found = Vec::new();
    let from = store::facts(
        conn,
        &format!(
            "facts f WHERE f.subject = ?1 AND f.private = 0 AND (f.object IS NOT NULL OR f.slot IN ({SHARED})){when} LIMIT 200"
        ),
        [id],
    )?;
    for fact in from {
        let node = match (fact.object, fact.slot.as_deref()) {
            (Some(to), _) => Node::Of(to),
            // To dislike what another likes is no common ground.
            (None, Some("dislikes")) => Node::Value(format!("not {}", fact.value)),
            _ => Node::Value(fact.value.clone()),
        };
        found.push((node, fact));
    }
    let most = if start { 200 } else { HUB };
    let to = store::facts(
        conn,
        &format!("facts f WHERE f.object = ?1 AND f.private = 0{when} LIMIT ?2"),
        params![id, most + 1],
    )?;
    if start || to.len() <= most {
        found.extend(to.into_iter().map(|f| (Node::Of(f.subject), f)));
    }
    Ok(found)
}

/// Everything within two facts of `id`, by the shortest way.
fn reach(conn: &Connection, id: i64, other: i64, when: &str) -> Sql<HashMap<Node, Proof>> {
    let mut all = HashMap::from([(Node::Of(id), Proof::new())]);
    let mut edge = Vec::new();
    for (node, fact) in near(conn, id, true, when)? {
        if (node != Node::Of(ME) || other == ME) && !all.contains_key(&node) {
            if let Node::Of(next) = node
                && next != other
            {
                edge.push((next, fact.clone()));
            }
            all.insert(node, vec![fact]);
        }
    }
    for (next, first) in edge.into_iter().take(WIDE) {
        for (node, fact) in near(conn, next, false, when)? {
            if node != Node::Of(ME) || other == ME {
                all.entry(node).or_insert_with(|| vec![first.clone(), fact]);
            }
        }
    }
    Ok(all)
}

/// How `a` and `b` are connected, closest first and what fewest share before what many do. With `common`, only what
/// both have, not what they are to each other. At most three ways.
pub(super) fn between(
    conn: &Connection,
    a: i64,
    b: i64,
    common: bool,
    when: &str,
) -> Sql<Vec<Proof>> {
    let from = reach(conn, a, b, when)?;
    let to = reach(conn, b, a, when)?;
    let mut ways: Vec<(usize, i64, Proof)> = Vec::new();
    let mut seen = HashSet::new();
    for (node, first) in &from {
        let Some(last) = to.get(node) else { continue };
        if common {
            let end = matches!(node, Node::Of(id) if *id == a || *id == b);
            if end || first.len() + last.len() > 3 {
                continue;
            }
            if let Node::Of(id) = node
                && people::is_person(conn, *id)?
            {
                continue;
            }
        }
        let way: Proof = first.iter().chain(last.iter().rev()).cloned().collect();
        let mut rows: Vec<i64> = way.iter().map(|f| f.row).collect();
        rows.sort_unstable();
        let whole = rows.windows(2).all(|w| w[0] != w[1]);
        if whole && !way.is_empty() && seen.insert(rows) {
            ways.push((way.len(), shared_by(conn, node, when)?, way));
        }
    }
    ways.sort_by_key(|(len, by, way)| (*len, *by, way[0].row));
    if let Some(short) = ways.first().map(|w| w.0) {
        ways.retain(|w| w.0 <= short + 1);
    }
    ways.truncate(3);
    Ok(ways.into_iter().map(|(_, _, way)| way).collect())
}

/// How many facts meet at a node, counted no further than matters.
fn shared_by(conn: &Connection, node: &Node, when: &str) -> Sql<i64> {
    match node {
        Node::Of(id) => conn
            .prepare_cached(&format!(
                "SELECT count(*) FROM (SELECT 1 FROM facts f WHERE f.object = ?1{when} LIMIT 1000)"
            ))?
            .query_row([id], |r| r.get(0)),
        Node::Value(value) => conn
            .prepare_cached(&format!(
                "SELECT count(*) FROM (SELECT 1 FROM facts f WHERE f.slot IN ({SHARED}) AND f.value = ?1{when} LIMIT 1000)"
            ))?
            .query_row([value], |r| r.get(0)),
    }
}

/// Others who meet a fact at its far end: whoever else works there, or likes that. Nothing when many do.
pub(super) fn beside(conn: &Connection, fact: &Fact) -> Sql<Vec<Fact>> {
    let slot = fact.slot.as_deref().unwrap_or_default();
    let few = 5;
    let found = match fact.object {
        Some(_) if slot == "relationship" => return Ok(Vec::new()),
        Some(object) => store::facts(
            conn,
            &format!(
                "facts f WHERE f.object = ?1 AND f.subject <> ?2 AND f.private = 0{NOW} LIMIT ?3"
            ),
            params![object, fact.subject, few + 1],
        )?,
        None if !fact.private && SHARED.contains(&format!("'{slot}'")) => store::facts(
            conn,
            &format!(
                "facts f WHERE f.slot IN ({SHARED}) AND f.value = ?1 AND f.subject <> ?2 AND f.private = 0{NOW}
                   AND (f.slot = 'dislikes') = ?3 LIMIT ?4"
            ),
            params![fact.value, fact.subject, slot == "dislikes", few + 1],
        )?,
        None => return Ok(Vec::new()),
    };
    Ok(if found.len() > few { Vec::new() } else { found })
}
