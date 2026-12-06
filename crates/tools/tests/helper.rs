//! In a process of its own, since the helper is named once for the whole program.
#![cfg(windows)]

use vivianne_sandbox::confine::{self, usable_backend};

#[test]
fn a_missing_helper_leaves_confinement_unavailable() {
    let missing = std::env::temp_dir().join("viv-no-such-helper.exe");
    assert!(!vivianne_tools::confinement::use_sandbox_helper(missing));
    assert_eq!(usable_backend(), None::<confine::Backend>);
}
