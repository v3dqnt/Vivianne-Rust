//! Pull requests on the Timeline. A merge commit whose subject names a pull request is one group; the commits are what
//! the merge brought in. Nothing here asks the network: the number is in the subject.

use std::collections::{HashMap, HashSet};

use vivianne_tools::git::Commit;
use vivianne_tools::git::commits::pr_number;

/// One pull request, by the places of its commits in the commit list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub number: u64,
    /// The merge commit: the row of the group, and the last of it when opened.
    pub head: usize,
    /// The pull request's other commits that the window holds, newest first.
    pub members: Vec<usize>,
    /// How many of the pull request's commits the window does not hold.
    pub hidden: usize,
}

/// The groups by their merge commit's place, and the commits that sit inside one.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub groups: HashMap<usize, Group>,
    pub inside: HashSet<usize>,
}

/// Which commits are grouped. `branches` is each merge's commits by hash. A commit belongs to the newest group that
/// names it, never to two, and a merge of another pull request is never taken into a group.
pub fn plan(commits: &[Commit], branches: &HashMap<String, Vec<String>>) -> Plan {
    let place: HashMap<&str, usize> = commits
        .iter()
        .enumerate()
        .map(|(i, c)| (c.hash.as_str(), i))
        .collect();
    let heads: Vec<(usize, u64)> = commits
        .iter()
        .enumerate()
        .filter(|(_, c)| c.merge)
        .filter_map(|(i, c)| Some((i, pr_number(&c.message)?)))
        .collect();
    let is_head = |i: usize| heads.iter().any(|(h, _)| *h == i);
    let mut plan = Plan::default();
    for &(head, number) in &heads {
        let branch = branches
            .get(&commits[head].hash)
            .map_or(&[][..], Vec::as_slice);
        let found: Vec<usize> = branch
            .iter()
            .filter_map(|hash| place.get(hash.as_str()).copied())
            .collect();
        let mut members: Vec<usize> = found
            .iter()
            .copied()
            .filter(|&i| i != head && !is_head(i) && !plan.inside.contains(&i))
            .collect();
        members.sort_unstable();
        plan.inside.extend(members.iter().copied());
        plan.groups.insert(
            head,
            Group {
                number,
                head,
                members,
                hidden: branch.len() - found.len(),
            },
        );
    }
    plan
}

/// What a merge commit's subject says the pull request is: the branch it came from, else the subject itself.
pub fn title(subject: &str) -> &str {
    subject
        .strip_prefix("Merge pull request #")
        .and_then(|rest| rest.split_once(" from "))
        .map_or(subject, |(_, branch)| branch.trim())
}

/// A group is open when it holds the newest commit, unless it was opened or closed by hand.
pub fn open_by_default(group: &Group) -> bool {
    group.head == 0 || group.members.first() == Some(&0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(hash: &str, message: &str, merge: bool) -> Commit {
        Commit {
            hash: hash.to_owned(),
            author: "a".to_owned(),
            date: String::new(),
            merge,
            message: message.to_owned(),
        }
    }

    fn branches(list: &[(&str, &[&str])]) -> HashMap<String, Vec<String>> {
        list.iter()
            .map(|(h, b)| ((*h).to_owned(), b.iter().map(|s| (*s).to_owned()).collect()))
            .collect()
    }

    #[test]
    fn a_merge_takes_its_branch_commits_out_of_the_loose_list() {
        let commits = [
            commit("m", "Merge pull request #7 from o/side", true),
            commit("x", "main work", false),
            commit("s2", "two", false),
            commit("s1", "one", false),
            commit("r", "Squashed (#5)", false),
        ];
        let found = plan(&commits, &branches(&[("m", &["s2", "s1"])]));
        let group = &found.groups[&0];
        assert_eq!((group.number, group.head, group.hidden), (7, 0, 0));
        assert_eq!(group.members, [2, 3]);
        assert_eq!(found.inside, HashSet::from([2, 3]));
        // A squash commit is no group; it stays a loose commit with its badge.
        assert_eq!(found.groups.len(), 1);
    }

    #[test]
    fn commits_outside_the_window_are_counted_and_nothing_is_listed_twice() {
        let commits = [
            commit("m2", "Merge pull request #9 from o/b", true),
            commit("a", "a", false),
            commit("m1", "Merge pull request #8 from o/a", true),
            commit("b", "b", false),
        ];
        // Pull request 9 names a commit that is also pull request 8's, another merge, and two not shown.
        let found = plan(
            &commits,
            &branches(&[("m2", &["a", "b", "m1", "gone", "gone2"]), ("m1", &["b"])]),
        );
        // The newest group takes what it names; the older one is left with nothing it could take.
        assert_eq!(found.groups[&0].members, [1, 3]);
        assert_eq!(found.groups[&0].hidden, 2);
        assert!(found.groups[&2].members.is_empty());
        assert_eq!(found.inside, HashSet::from([1, 3]));
        // A merge with no branch read yet is a group of its own.
        let lone = plan(&commits, &HashMap::new());
        assert_eq!(lone.groups.len(), 2);
        assert!(lone.inside.is_empty());
    }

    #[test]
    fn a_merge_that_names_no_pull_request_is_not_a_group() {
        let commits = [commit("m", "Merge branch 'x' into main", true)];
        assert!(
            plan(&commits, &branches(&[("m", &["x"])]))
                .groups
                .is_empty()
        );
    }

    #[test]
    fn the_title_is_the_branch_and_a_group_is_open_with_the_newest_commit() {
        assert_eq!(title("Merge pull request #7 from owner/side"), "owner/side");
        assert_eq!(title("Merge pull request #7"), "Merge pull request #7");
        assert_eq!(title("Merge branch 'x'"), "Merge branch 'x'");
        let group = |head, members: Vec<usize>| Group {
            number: 1,
            head,
            members,
            hidden: 0,
        };
        assert!(open_by_default(&group(0, vec![1])));
        assert!(open_by_default(&group(3, vec![0])));
        assert!(!open_by_default(&group(2, vec![3, 4])));
    }
}
