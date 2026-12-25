//! What keeps a repository from running a program when Vivianne reads it. Its `.git/config` can be written by a
//! sandboxed command, a partner's merge or a downloaded folder, so nothing it names may be started.
//!
//! The list of removed variables is ported from `GitHalo` (Apache-2.0, see `NOTICE`), changed.

use std::collections::BTreeMap;
use std::ffi::OsString;

/// Given as `GIT_CONFIG_*` variables, which outrank every config file: no file-system monitor and no hooks.
pub const SAFE_GIT_CONFIG: [(&str, &str); 3] = [
    ("core.fsmonitor", "false"),
    // A folder that never exists, so no hook is ever found.
    ("core.hooksPath", "/dev/null/viv-no-hooks"),
    ("protocol.ext.allow", "never"),
];

/// The environment for [`SAFE_GIT_CONFIG`]. With `no_attributes`, the repository's `.gitattributes` are not read
/// either (`GIT_ATTR_SOURCE` is the empty tree), so no clean, smudge or textconv filter can run: for the app's own
/// snapshots and scans, which never need them.
#[must_use]
pub fn safe_git_env(no_attributes: bool) -> Vec<(String, String)> {
    let mut env = vec![(
        "GIT_CONFIG_COUNT".to_owned(),
        SAFE_GIT_CONFIG.len().to_string(),
    )];
    for (at, (key, value)) in SAFE_GIT_CONFIG.iter().enumerate() {
        env.push((format!("GIT_CONFIG_KEY_{at}"), (*key).to_owned()));
        env.push((format!("GIT_CONFIG_VALUE_{at}"), (*value).to_owned()));
    }
    env.push(("GIT_TERMINAL_PROMPT".to_owned(), "0".to_owned()));
    if no_attributes {
        env.push((
            "GIT_ATTR_SOURCE".to_owned(),
            "4b825dc642cb6eb9a060e54bf8d69288fbee4904".to_owned(),
        ));
    }
    env
}

/// Variables that would point git at another repository, or change what its arguments mean, if Vivianne itself was
/// started with them (from a hook, say).
const REMOVED: [&str; 24] = [
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_ATTR_SOURCE",
    "GIT_CEILING_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_CONFIG",
    "GIT_CONFIG_PARAMETERS",
    "GIT_DIR",
    "GIT_DISCOVERY_ACROSS_FILESYSTEM",
    "GIT_EXTERNAL_DIFF",
    "GIT_GLOB_PATHSPECS",
    "GIT_GRAFT_FILE",
    "GIT_ICASE_PATHSPECS",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_LITERAL_PATHSPECS",
    "GIT_NAMESPACE",
    "GIT_NOGLOB_PATHSPECS",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
    "GIT_QUARANTINE_PATH",
    "GIT_REPLACE_REF_BASE",
    "GIT_SHALLOW_FILE",
    "GIT_WORK_TREE",
];

/// The environment of a read: the variables above gone, the safe settings in, no question ever asked, no lock taken,
/// and nothing fetched from a partial clone's remote.
#[must_use]
pub fn read_env() -> BTreeMap<OsString, Option<OsString>> {
    let mut env: BTreeMap<OsString, Option<OsString>> =
        REMOVED.iter().map(|name| ((*name).into(), None)).collect();
    for (name, value) in safe_git_env(false) {
        env.insert(name.into(), Some(value.into()));
    }
    for (name, value) in [
        ("GIT_NO_LAZY_FETCH", "1"),
        ("GIT_OPTIONAL_LOCKS", "0"),
        ("GIT_ASKPASS", ""),
        ("SSH_ASKPASS", ""),
        // What git says is shown as it is, and looked for in a few places, so it is always the same language.
        ("LC_ALL", "C.UTF-8"),
    ] {
        env.insert(name.into(), Some(value.into()));
    }
    env
}
