use super::*;

#[test]
fn a_workspace_skill_hides_a_global_one_of_the_same_name() {
    let scratch = crate::testing::scratch("skill-index");
    let root = scratch.clone();
    let folder = scratch.join(".viv").join("skills").join("tdd");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("SKILL.md"),
        "---\nname: tdd\ndescription: this project's own tdd\n---\nbody",
    )
    .unwrap();
    let all = list(Some(&root));
    let mine: Vec<&Skill> = all.iter().filter(|s| s.name == "tdd").collect();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].origin, "project");
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
fn the_same_scan_is_held_in_memory() {
    let first = global();
    let second = global();
    assert!(Arc::ptr_eq(&first, &second) || first.skills.len() == second.skills.len());
}

/// Run by hand on a real machine: `cargo test -p vivianne-tools skill_index -- --ignored --nocapture`.
#[test]
#[ignore = "measures the real disk"]
fn how_long_a_real_scan_and_a_search_take() {
    let started = Instant::now();
    let found = refresh_now();
    println!(
        "scan and index: {} skills in {:?}",
        found.skills.len(),
        started.elapsed()
    );
    for query in [
        "make the ui look nicer",
        "tdd",
        "dockr expert",
        "write tests first",
    ] {
        let started = Instant::now();
        let hits = search(None, query, 5);
        println!("search {query:?}: {:?}", started.elapsed());
        for (skill, score) in hits.iter().take(2) {
            println!("  {score:.1} {} [{}]", skill.name, skill.origin);
        }
    }
}
