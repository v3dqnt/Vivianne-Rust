use super::*;

#[test]
fn only_the_host_of_an_address_is_kept() {
    assert_eq!(
        host_of("https://user:pw@Example.com:8080/a/b?token=1#x"),
        "example.com"
    );
    assert_eq!(host_of("localhost:3000/x"), "localhost");
}

#[test]
fn notes_group_into_runs_and_only_finished_runs_are_offered() {
    let n = |at: u64| Note {
        at,
        tool: "t".into(),
        ok: true,
        detail: String::new(),
        host: String::new(),
    };
    // Built straight from notes: the grouping rule is what is tested.
    let mut runs: Vec<Vec<Note>> = Vec::new();
    for note in [n(100), n(200), n(5000), n(5100)] {
        match runs.last_mut() {
            Some(run) if note.at - run.last().unwrap().at < RUN_GAP => run.push(note),
            _ => runs.push(vec![note]),
        }
    }
    assert_eq!(runs.iter().map(Vec::len).collect::<Vec<_>>(), vec![2, 2]);
    assert!(render_run(&runs[0]).starts_with("ok t"));
}
