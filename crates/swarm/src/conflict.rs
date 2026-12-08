//! Two agents on the same ground: seeing it coming, and settling a real git conflict. Nothing here merges anything. A
//! proposed fix waits for a person; an agent cannot approve its own (R4.1, and the proposal's section 8.2).

use crate::claims::{Claim, Scope, glob_match, overlap};

/// What a teammate's agent holds or has changed since the commit this agent started from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerWork {
    pub member: String,
    pub agent: String,
    pub claims: Vec<Claim>,
    pub touched: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum How {
    /// A lease covers it now.
    Held,
    /// They changed it, and have not said they hold it.
    Touched,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Meeting {
    pub path: String,
    pub with_member: String,
    pub with_agent: String,
    pub how: How,
}

/// The paths of `mine` that someone else holds or has touched. Sorted, and each path once per teammate.
#[must_use]
pub fn predict(mine: &[String], peers: &[PeerWork], now: u64) -> Vec<Meeting> {
    let mut found = Vec::new();
    for peer in peers {
        for path in mine {
            let asked = Scope {
                areas: Vec::new(),
                paths: vec![path.clone()],
            };
            let how = if peer
                .claims
                .iter()
                .any(|c| c.live(now) && overlap(&c.scope, &asked))
            {
                Some(How::Held)
            } else if peer
                .touched
                .iter()
                .any(|t| t == path || glob_match(path, t))
            {
                Some(How::Touched)
            } else {
                None
            };
            if let Some(how) = how {
                found.push(Meeting {
                    path: path.clone(),
                    with_member: peer.member.clone(),
                    with_agent: peer.agent.clone(),
                    how,
                });
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// Who is acting on a proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Actor {
    Person(String),
    Agent(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Proposed,
    Approved {
        by: String,
    },
    Refused {
        by: String,
    },
    Applied,
    /// Main moved after it was written; it must be made again.
    Stale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    AgentsCannotApprove,
    WrongState,
    Stale,
}

/// A fix an agent wrote for a conflict, on a scratch branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub id: String,
    pub branch: String,
    pub paths: Vec<String>,
    pub summary: String,
    pub proposed_by: String,
    /// The commit of main it was written against.
    pub base: String,
    pub state: State,
}

impl Proposal {
    #[must_use]
    pub fn new(
        id: &str,
        branch: &str,
        paths: Vec<String>,
        summary: &str,
        proposed_by: &str,
        base: &str,
    ) -> Self {
        Self {
            id: id.into(),
            branch: branch.into(),
            paths,
            summary: summary.into(),
            proposed_by: proposed_by.into(),
            base: base.into(),
            state: State::Proposed,
        }
    }

    /// Marks it stale when main is no longer where the fix was written. Returns whether it changed.
    pub fn check_base(&mut self, main_now: &str) -> bool {
        let live = matches!(self.state, State::Proposed | State::Approved { .. });
        if live && !self.base.starts_with(main_now) && !main_now.starts_with(&self.base) {
            self.state = State::Stale;
            return true;
        }
        false
    }

    /// A person says yes. An agent never can, and a stale or finished proposal cannot be approved.
    ///
    /// # Errors
    /// The actor is an agent, or the proposal is not waiting.
    pub fn approve(&mut self, actor: &Actor) -> Result<(), Refusal> {
        let Actor::Person(name) = actor else {
            return Err(Refusal::AgentsCannotApprove);
        };
        match self.state {
            State::Proposed => {
                self.state = State::Approved { by: name.clone() };
                Ok(())
            }
            State::Stale => Err(Refusal::Stale),
            _ => Err(Refusal::WrongState),
        }
    }

    /// # Errors
    /// The actor is an agent, or the proposal is not waiting.
    pub fn refuse(&mut self, actor: &Actor) -> Result<(), Refusal> {
        let Actor::Person(name) = actor else {
            return Err(Refusal::AgentsCannotApprove);
        };
        if self.state == State::Proposed {
            self.state = State::Refused { by: name.clone() };
            Ok(())
        } else {
            Err(Refusal::WrongState)
        }
    }

    /// Applying is allowed only after a person approved, and only once.
    ///
    /// # Errors
    /// It was not approved, or main moved since.
    pub fn apply(&mut self, main_now: &str) -> Result<(), Refusal> {
        if self.check_base(main_now) {
            return Err(Refusal::Stale);
        }
        if matches!(self.state, State::Approved { .. }) {
            self.state = State::Applied;
            Ok(())
        } else {
            Err(Refusal::WrongState)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claims::{Decision, Request, decide};

    fn held_by_bob(path: &str) -> PeerWork {
        let request = Request {
            id: "c".into(),
            member: "bob".into(),
            agent: "bob-agent".into(),
            scope: Scope {
                areas: vec![],
                paths: vec![path.into()],
            },
            intent: String::new(),
            seconds: 600,
        };
        let Decision::Granted(claim) = decide(&request, &[], 0) else {
            unreachable!("granted")
        };
        PeerWork {
            member: "bob".into(),
            agent: "bob-agent".into(),
            claims: vec![claim],
            touched: vec!["src/db.rs".into()],
        }
    }

    #[test]
    fn a_path_someone_holds_or_changed_is_reported_once() {
        let mine = vec![
            "src/auth/mod.rs".to_owned(),
            "src/db.rs".to_owned(),
            "README.md".to_owned(),
        ];
        let seen = predict(&mine, &[held_by_bob("src/auth")], 1);
        assert_eq!(seen.len(), 2);
        assert_eq!(
            (seen[0].path.as_str(), seen[0].how),
            ("src/auth/mod.rs", How::Held)
        );
        assert_eq!(
            (seen[1].path.as_str(), seen[1].how),
            ("src/db.rs", How::Touched)
        );
        assert!(
            predict(&mine, &[held_by_bob("src/auth")], 700_000)
                .iter()
                .all(|m| m.how == How::Touched)
        );
        assert!(predict(&mine, &[], 1).is_empty());
    }

    #[test]
    fn an_agent_cannot_approve_its_own_fix_and_a_person_can() {
        let mut fix = Proposal::new(
            "p1",
            "viv/fix-1",
            vec!["a.rs".into()],
            "keep both",
            "ann-agent",
            "abc1234",
        );
        assert_eq!(
            fix.approve(&Actor::Agent("ann-agent".into())),
            Err(Refusal::AgentsCannotApprove)
        );
        assert_eq!(fix.apply("abc1234"), Err(Refusal::WrongState));
        assert_eq!(fix.approve(&Actor::Person("ann".into())), Ok(()));
        assert_eq!(fix.apply("abc1234"), Ok(()));
        assert_eq!(fix.apply("abc1234"), Err(Refusal::WrongState));
        assert_eq!(
            fix.approve(&Actor::Person("ann".into())),
            Err(Refusal::WrongState)
        );
    }

    #[test]
    fn a_fix_written_before_main_moved_must_be_made_again() {
        let mut fix = Proposal::new("p1", "viv/fix-1", vec![], "x", "a", "abc1234");
        assert_eq!(fix.approve(&Actor::Person("ann".into())), Ok(()));
        assert_eq!(fix.apply("ffff999"), Err(Refusal::Stale));
        assert_eq!(fix.state, State::Stale);
        assert_eq!(
            fix.approve(&Actor::Person("ann".into())),
            Err(Refusal::Stale)
        );
    }

    #[test]
    fn a_refused_fix_stays_refused() {
        let mut fix = Proposal::new("p1", "b", vec![], "x", "a", "abc1234");
        assert_eq!(
            fix.refuse(&Actor::Agent("a".into())),
            Err(Refusal::AgentsCannotApprove)
        );
        assert_eq!(fix.refuse(&Actor::Person("ann".into())), Ok(()));
        assert_eq!(
            fix.approve(&Actor::Person("ann".into())),
            Err(Refusal::WrongState)
        );
    }
}
