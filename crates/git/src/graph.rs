//! The lanes of the commit graph. A page of commits is laid out from where the last one ended, so reading more adds
//! rows and never moves the ones above.
//!
//! The layout is ported from `GitHalo`'s `ui/graph.rs` (Apache-2.0, see `NOTICE`), changed: it keeps its state between
//! pages, and what lies past the lanes that are drawn is left out.

use serde::Serialize;

/// How many colours the lanes go round.
pub const COLOURS: u8 = 8;

/// The lanes that are drawn. A wider history folds what is past the last into it.
pub const DRAWN: usize = 12;

/// A lane and its colour.
pub type Line = (usize, u8);

/// What one commit's row draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cell {
    /// The commit's lane.
    pub node: usize,
    pub colour: u8,
    /// A line comes into the commit from above.
    pub joined: bool,
    /// Lanes that pass by.
    pub through: Vec<Line>,
    /// Where the lines to its parents go.
    pub parents: Vec<Line>,
}

#[derive(Debug, Clone, Default)]
pub struct Lanes {
    /// The commit each lane waits for, and the lane's colour.
    waiting: Vec<Option<(String, u8)>>,
    next: u8,
}

impl Lanes {
    fn colour(&mut self) -> u8 {
        let colour = self.next;
        self.next = (self.next + 1) % COLOURS;
        colour
    }

    fn free(&mut self) -> usize {
        self.waiting
            .iter()
            .position(Option::is_none)
            .unwrap_or_else(|| {
                self.waiting.push(None);
                self.waiting.len() - 1
            })
    }

    fn find(&self, oid: &str) -> Option<Line> {
        self.waiting.iter().enumerate().find_map(|(lane, held)| {
            held.as_ref()
                .filter(|(waits, _)| waits == oid)
                .map(|(_, colour)| (lane, *colour))
        })
    }

    /// Lays out the next commit down.
    pub fn place(&mut self, oid: &str, parents: &[String]) -> Cell {
        let held = self.find(oid);
        let (node, colour) = held.unwrap_or_else(|| {
            let lane = self.free();
            (lane, self.colour())
        });
        self.waiting[node] = None;
        let through = self
            .waiting
            .iter()
            .enumerate()
            .filter_map(|(lane, held)| held.as_ref().map(|(_, colour)| (lane, *colour)))
            .filter(|(lane, _)| *lane < DRAWN)
            .collect();
        let mut lines: Vec<Line> = Vec::with_capacity(parents.len());
        for (at, parent) in parents.iter().enumerate() {
            let line = self.find(parent).unwrap_or_else(|| {
                let (lane, colour) = if at == 0 {
                    (node, colour)
                } else {
                    (self.free(), self.colour())
                };
                self.waiting[lane] = Some((parent.clone(), colour));
                (lane, colour)
            });
            let line = (line.0.min(DRAWN - 1), line.1);
            if !lines.contains(&line) {
                lines.push(line);
            }
        }
        while self.waiting.last().is_some_and(Option::is_none) {
            self.waiting.pop();
        }
        Cell {
            node: node.min(DRAWN - 1),
            colour,
            joined: held.is_some(),
            through,
            parents: lines,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(lanes: &mut Lanes, oid: &str, parents: &[&str]) -> Cell {
        let parents: Vec<String> = parents.iter().map(|p| (*p).to_owned()).collect();
        lanes.place(oid, &parents)
    }

    #[test]
    fn a_merge_opens_a_lane_that_closes_where_the_branch_left() {
        let mut lanes = Lanes::default();
        let merge = place(&mut lanes, "m", &["a", "b"]);
        assert_eq!((merge.node, merge.joined), (0, false));
        assert_eq!(merge.parents, [(0, 0), (1, 1)]);
        let side = place(&mut lanes, "b", &["base"]);
        assert_eq!((side.node, side.colour, side.joined), (1, 1, true));
        assert_eq!(side.through, [(0, 0)]);
        let main = place(&mut lanes, "a", &["base"]);
        // The base is already waited for in the side lane, so the line goes there.
        assert_eq!(main.parents, [(1, 1)]);
        let base = place(&mut lanes, "base", &[]);
        assert_eq!((base.node, base.joined), (1, true));
        assert!(base.parents.is_empty());
        // Everything has ended: the next history starts at the left again.
        assert_eq!(place(&mut lanes, "other", &[]).node, 0);
    }

    #[test]
    fn a_wide_history_never_draws_past_the_last_lane() {
        let mut lanes = Lanes::default();
        for at in 0..200 {
            let cell = place(&mut lanes, &format!("tip{at}"), &[&format!("p{at}")]);
            assert!(cell.node < DRAWN && cell.through.len() <= DRAWN);
            assert!(cell.parents.iter().all(|(lane, _)| *lane < DRAWN));
        }
    }
}
