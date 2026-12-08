//! Claims and leases: "I am working on this", for a while. Advisory (a claim never blocks a write), and it expires by
//! itself so a crashed agent holds nothing. Pure: the clock is passed in (R1.5). The database function `claim_area`
//! applies the same rules inside one transaction, so two agents cannot both win; this module is the reference for it
//! and what a client uses to decide before it asks.

use serde::{Deserialize, Serialize};

pub const DEFAULT_LEASE_SECS: u32 = 1_800;
pub const MIN_LEASE_SECS: u32 = 60;
pub const MAX_LEASE_SECS: u32 = 14_400;
pub const MAX_OPEN_PER_MEMBER: usize = 5;

/// What a claim covers: free area names (`auth`) and repository-relative paths, which may be a folder or a pattern.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Scope {
    pub areas: Vec<String>,
    pub paths: Vec<String>,
}

impl Scope {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.areas.is_empty() && self.paths.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    pub id: String,
    pub member: String,
    pub agent: String,
    pub scope: Scope,
    pub intent: String,
    pub taken_at: u64,
    pub expires_at: u64,
    pub released_at: Option<u64>,
}

impl Claim {
    /// Held now: not released, not expired.
    #[must_use]
    pub fn live(&self, now: u64) -> bool {
        self.released_at.is_none() && self.expires_at > now
    }
}

/// `*` matches within one folder name, `**` across folders. Nothing else is special.
#[must_use]
pub fn glob_match(pattern: &str, path: &str) -> bool {
    fn go(p: &[u8], s: &[u8]) -> bool {
        match p.split_first() {
            None => s.is_empty(),
            Some((b'*', rest)) if rest.first() == Some(&b'*') => {
                let rest = &rest[1..];
                (0..=s.len()).any(|at| go(rest, &s[at..]))
            }
            Some((b'*', rest)) => (0..=s.len())
                .take_while(|at| *at == 0 || s[*at - 1] != b'/')
                .any(|at| go(rest, &s[at..])),
            Some((c, rest)) => s.first() == Some(c) && go(rest, &s[1..]),
        }
    }
    go(pattern.as_bytes(), path.as_bytes())
}

/// Whether `held` stands over `other`: the same path, a folder above it, or a pattern that matches it.
fn covers(held: &str, other: &str) -> bool {
    let folder = held.trim_end_matches('/');
    held == other
        || other
            .strip_prefix(folder)
            .is_some_and(|rest| rest.starts_with('/'))
        || glob_match(held, other)
}

/// Whether two scopes touch the same ground.
#[must_use]
pub fn overlap(a: &Scope, b: &Scope) -> bool {
    a.areas
        .iter()
        .any(|x| b.areas.iter().any(|y| x.eq_ignore_ascii_case(y)))
        || a.paths
            .iter()
            .any(|x| b.paths.iter().any(|y| covers(x, y) || covers(y, x)))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub id: String,
    pub member: String,
    pub agent: String,
    pub scope: Scope,
    pub intent: String,
    pub seconds: u32,
}

/// Who holds what a request wanted, enough to ask them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    pub claim: String,
    pub member: String,
    pub agent: String,
    pub intent: String,
    pub expires_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Taken (or extended, when the same member already held it). The claim to store.
    Granted(Claim),
    /// Someone else holds it. Ask them (`ask`), work elsewhere, or wait for the lease.
    Contended(Vec<Holder>),
    Invalid(&'static str),
    TooMany,
}

#[must_use]
pub fn lease(seconds: u32) -> u32 {
    if seconds == 0 {
        DEFAULT_LEASE_SECS
    } else {
        seconds.clamp(MIN_LEASE_SECS, MAX_LEASE_SECS)
    }
}

/// Decides one request against the claims there are.
#[must_use]
pub fn decide(request: &Request, claims: &[Claim], now: u64) -> Decision {
    if request.scope.is_empty() {
        return Decision::Invalid("a claim needs an area or a path");
    }
    let live: Vec<&Claim> = claims.iter().filter(|c| c.live(now)).collect();
    let held: Vec<Holder> = live
        .iter()
        .filter(|c| c.member != request.member && overlap(&c.scope, &request.scope))
        .map(|c| Holder {
            claim: c.id.clone(),
            member: c.member.clone(),
            agent: c.agent.clone(),
            intent: c.intent.clone(),
            expires_at: c.expires_at,
        })
        .collect();
    if !held.is_empty() {
        return Decision::Contended(held);
    }
    let mine = live.iter().filter(|c| c.member == request.member).count();
    let renews = live.iter().any(|c| c.id == request.id);
    if mine >= MAX_OPEN_PER_MEMBER && !renews {
        return Decision::TooMany;
    }
    let taken_at = live
        .iter()
        .find(|c| c.id == request.id)
        .map_or(now, |c| c.taken_at);
    Decision::Granted(Claim {
        id: request.id.clone(),
        member: request.member.clone(),
        agent: request.agent.clone(),
        scope: request.scope.clone(),
        intent: request.intent.clone(),
        taken_at,
        expires_at: now + u64::from(lease(request.seconds)) * 1_000,
        released_at: None,
    })
}

/// The ids of claims that ran out, to be tidied.
#[must_use]
pub fn expired(claims: &[Claim], now: u64) -> Vec<String> {
    claims
        .iter()
        .filter(|c| c.released_at.is_none() && c.expires_at <= now)
        .map(|c| c.id.clone())
        .collect()
}

/// Who may let go of a claim: its holder, or someone who can manage the project (`RetractMemory`'s role).
#[must_use]
pub fn may_release(claim: &Claim, member: &str, maintainer: bool) -> bool {
    claim.member == member || maintainer
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(areas: &[&str], paths: &[&str]) -> Scope {
        Scope {
            areas: areas.iter().map(|s| (*s).to_owned()).collect(),
            paths: paths.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    fn request(id: &str, member: &str, areas: &[&str], paths: &[&str]) -> Request {
        Request {
            id: id.into(),
            member: member.into(),
            agent: format!("{member}-agent"),
            scope: scope(areas, paths),
            intent: "work".into(),
            seconds: 600,
        }
    }

    fn take(r: &Request, claims: &[Claim], now: u64) -> Claim {
        match decide(r, claims, now) {
            Decision::Granted(c) => c,
            other => unreachable!("granted, got {other:?}"),
        }
    }

    #[test]
    fn globs_and_folders() {
        assert!(glob_match("src/**/*.rs", "src/a/b/c.rs"));
        assert!(glob_match("src/*.rs", "src/c.rs"));
        assert!(!glob_match("src/*.rs", "src/a/c.rs"));
        assert!(covers("src/auth", "src/auth/mod.rs"));
        assert!(covers("src/auth/", "src/auth/mod.rs"));
        assert!(!covers("src/auth", "src/authz/mod.rs"));
    }

    #[test]
    fn overlap_by_area_by_folder_and_by_pattern() {
        assert!(overlap(&scope(&["Auth"], &[]), &scope(&["auth"], &[])));
        assert!(overlap(
            &scope(&[], &["src/auth"]),
            &scope(&[], &["src/auth/mod.rs"])
        ));
        assert!(overlap(
            &scope(&[], &["src/**/*.rs"]),
            &scope(&[], &["src/x/y.rs"])
        ));
        assert!(!overlap(
            &scope(&["billing"], &["docs"]),
            &scope(&["auth"], &["src"])
        ));
    }

    #[test]
    fn the_second_agent_on_the_same_area_is_told_who_has_it() {
        let first = take(&request("c1", "ann", &["auth"], &[]), &[], 1_000);
        assert_eq!(first.expires_at, 1_000 + 600_000);
        match decide(
            &request("c2", "bob", &["auth"], &[]),
            std::slice::from_ref(&first),
            2_000,
        ) {
            Decision::Contended(holders) => assert_eq!(
                (holders[0].member.as_str(), holders[0].claim.as_str()),
                ("ann", "c1")
            ),
            other => unreachable!("contended, got {other:?}"),
        }
    }

    #[test]
    fn a_lease_that_ran_out_or_was_let_go_holds_nothing() {
        let mut held = take(&request("c1", "ann", &["auth"], &[]), &[], 0);
        let bob = request("c2", "bob", &["auth"], &[]);
        assert!(matches!(
            decide(&bob, std::slice::from_ref(&held), 599_999),
            Decision::Contended(_)
        ));
        assert!(matches!(
            decide(&bob, std::slice::from_ref(&held), 600_000),
            Decision::Granted(_)
        ));
        assert_eq!(
            expired(std::slice::from_ref(&held), 600_000),
            vec!["c1".to_owned()]
        );
        held.released_at = Some(5);
        assert!(matches!(decide(&bob, &[held], 10), Decision::Granted(_)));
    }

    #[test]
    fn the_same_member_extends_their_own_and_may_not_hold_too_many() {
        let first = take(&request("c1", "ann", &["auth"], &[]), &[], 0);
        let again = take(
            &request("c1", "ann", &["auth"], &[]),
            std::slice::from_ref(&first),
            300_000,
        );
        assert_eq!((again.taken_at, again.expires_at), (0, 300_000 + 600_000));
        let open: Vec<Claim> = (0..MAX_OPEN_PER_MEMBER)
            .map(|n| {
                take(
                    &request(&format!("k{n}"), "ann", &[&format!("a{n}")], &[]),
                    &[],
                    0,
                )
            })
            .collect();
        assert_eq!(
            decide(&request("new", "ann", &["other"], &[]), &open, 1),
            Decision::TooMany
        );
        assert!(matches!(
            decide(&request("k0", "ann", &["a0"], &[]), &open, 1),
            Decision::Granted(_)
        ));
    }

    #[test]
    fn leases_are_kept_within_bounds_and_an_empty_scope_is_refused() {
        assert_eq!(
            (lease(0), lease(1), lease(1_000_000)),
            (DEFAULT_LEASE_SECS, MIN_LEASE_SECS, MAX_LEASE_SECS)
        );
        assert!(matches!(
            decide(&request("c", "ann", &[], &[]), &[], 0),
            Decision::Invalid(_)
        ));
    }

    #[test]
    fn only_the_holder_or_a_maintainer_lets_go() {
        let c = take(&request("c1", "ann", &["auth"], &[]), &[], 0);
        assert!(
            may_release(&c, "ann", false)
                && may_release(&c, "bob", true)
                && !may_release(&c, "bob", false)
        );
    }
}
