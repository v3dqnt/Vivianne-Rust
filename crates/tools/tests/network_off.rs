//! A box built without the network offers no tool that reaches it (R7.1, R7.3: no network needed to check).

use vivianne_tools::Toolbox;

#[test]
fn without_network_takes_away_the_tools_that_reach_it() {
    let dir = std::env::temp_dir().join(format!("viv-net-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut toolbox = Toolbox::coding(&dir);
    let before: Vec<String> = toolbox.definitions().into_iter().map(|d| d.name).collect();
    assert!(before.iter().any(|n| n == "repo_clone"));
    toolbox.without_network();
    let after: Vec<String> = toolbox.definitions().into_iter().map(|d| d.name).collect();
    {
        let gone = "repo_clone";
        assert!(!after.iter().any(|n| n == gone), "{gone} is still offered");
    }
    assert!(after.iter().any(|n| n == "read") && after.iter().any(|n| n == "grep"));
    let _ = std::fs::remove_dir_all(&dir);
}
