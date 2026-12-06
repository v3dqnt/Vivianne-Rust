//! Which files of a moment are still not committed. A pure comparison of paths: the caller asks git for the working
//! tree's changed paths, this never does.

use std::collections::HashSet;

use super::timeline::Moment;

/// `path` with `/` between folders and no leading `./`.
fn plain(path: &str) -> String {
    let mut path = path.trim().replace('\\', "/");
    while let Some(rest) = path.strip_prefix("./") {
        path = rest.to_owned();
    }
    path
}

/// The files of `moment` (as the history names them) that are among `dirty_paths`, the paths git reports changed
/// from the last commit, in the moment's order. A dirty path ending in a separator is a folder git reports whole
/// (an untracked one), and holds every file under it.
#[must_use]
pub fn uncommitted(moment: &Moment, dirty_paths: &[String]) -> Vec<String> {
    let (folders, files): (Vec<String>, Vec<String>) = dirty_paths
        .iter()
        .map(|path| plain(path))
        .partition(|path| path.ends_with('/'));
    let files: HashSet<String> = files.into_iter().collect();
    moment
        .files
        .iter()
        .filter(|file| {
            let name = plain(&file.path);
            files.contains(&name)
                || folders
                    .iter()
                    .any(|folder| name.starts_with(folder.as_str()))
        })
        .map(|file| file.path.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edits::{Changed, Content, Origin, Source};

    fn moment(paths: &[&str]) -> Moment {
        Moment {
            id: 1,
            source: Source::Tool,
            origin: Origin::default(),
            at_ms: 0,
            files: paths
                .iter()
                .map(|path| Changed {
                    path: (*path).to_owned(),
                    source: Source::Tool,
                    before: Content::Absent,
                    after: Content::Absent,
                })
                .collect(),
        }
    }

    fn dirty(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|p| (*p).to_owned()).collect()
    }

    #[test]
    fn only_the_moments_files_that_are_dirty_are_listed() {
        let m = moment(&["a.rs", "src/b.rs", "src/c.rs"]);
        assert_eq!(
            uncommitted(&m, &dirty(&["src/c.rs", "other.rs", "a.rs"])),
            ["a.rs", "src/c.rs"]
        );
        assert!(uncommitted(&m, &[]).is_empty());
        assert!(uncommitted(&moment(&[]), &dirty(&["a.rs"])).is_empty());
    }

    #[test]
    fn backslashes_and_a_leading_dot_slash_do_not_matter() {
        let m = moment(&["src/b.rs", "docs/x.md"]);
        assert_eq!(
            uncommitted(&m, &dirty(&["src\\b.rs", "./docs/x.md"])),
            ["src/b.rs", "docs/x.md"]
        );
        assert_eq!(
            uncommitted(&moment(&["src\\b.rs"]), &dirty(&["./src/b.rs"])),
            ["src\\b.rs"]
        );
    }

    #[test]
    fn a_whole_untracked_folder_holds_its_files_but_a_name_prefix_does_not() {
        let m = moment(&["new/a.rs", "newer.rs"]);
        assert_eq!(uncommitted(&m, &dirty(&["new/"])), ["new/a.rs"]);
        assert_eq!(uncommitted(&m, &dirty(&["new\\"])), ["new/a.rs"]);
    }
}
