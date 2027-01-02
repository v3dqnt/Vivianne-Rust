use super::*;
use crate::builtin::Tool;

fn scratch(name: &str) -> Workspace {
    let dir = std::env::temp_dir().join(format!("viv-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Workspace::new(&dir)
}

#[tokio::test]
async fn write_then_edit_changes_the_file() {
    let ws = scratch("flow");
    let out = WriteFile::new(ws.clone())
        .execute(&json!({"path": "a/b.txt", "content": "one two"}), "")
        .await;
    assert!(!out.is_error, "{}", out.content);
    let edit = json!({"path": "a/b.txt", "old_string": "two", "new_string": "2"});
    assert!(!EditFile::new(ws.clone()).execute(&edit, "").await.is_error);
    let text = std::fs::read_to_string(ws.root().join("a").join("b.txt")).unwrap();
    assert_eq!(text, "one 2");
    let _ = std::fs::remove_dir_all(ws.root());
}

#[tokio::test]
async fn edit_refuses_ambiguous_and_missing_matches() {
    let ws = scratch("edit");
    WriteFile::new(ws.clone())
        .execute(&json!({"path": "f", "content": "aa"}), "")
        .await;
    let edit = EditFile::new(ws.clone());
    let ambiguous = json!({"path": "f", "old_string": "a", "new_string": "b"});
    let missing = json!({"path": "f", "old_string": "z", "new_string": "b"});
    assert!(edit.execute(&ambiguous, "").await.is_error);
    assert!(edit.execute(&missing, "").await.is_error);
    let _ = std::fs::remove_dir_all(ws.root());
}

#[tokio::test]
async fn a_file_changed_since_it_was_read_is_not_overwritten_and_no_temp_is_left() {
    let ws = scratch("fresh");
    let file = ws.root().join("seen.txt");
    std::fs::write(&file, "as read").unwrap();
    crate::files::guard::observe(&file);
    std::fs::write(&file, "changed by someone else, longer").unwrap();
    let write = WriteFile::new(ws.clone());
    let out = write
        .execute(&json!({"path": "seen.txt", "content": "mine"}), "")
        .await;
    assert!(
        out.is_error && out.content.contains("changed on disk"),
        "{}",
        out.content
    );
    let edit = json!({"path": "seen.txt", "old_string": "longer", "new_string": "x"});
    assert!(EditFile::new(ws.clone()).execute(&edit, "").await.is_error);
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "changed by someone else, longer"
    );
    // Read again, and the change goes through.
    crate::files::guard::observe(&file);
    let out = write
        .execute(&json!({"path": "seen.txt", "content": "mine"}), "")
        .await;
    assert!(!out.is_error, "{}", out.content);
    let names: Vec<_> = std::fs::read_dir(ws.root())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["seen.txt"], "no temp file is left beside it");
    let _ = std::fs::remove_dir_all(ws.root());
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_inside_the_project_cannot_lead_a_write_outside_it() {
    let ws = scratch("link");
    let outside = std::env::temp_dir().join(format!("viv-outside-{}", std::process::id()));
    std::fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(&outside, ws.root().join("out")).unwrap();
    let out = WriteFile::new(ws.clone())
        .execute(&json!({"path": "out/x.txt", "content": "no"}), "")
        .await;
    assert!(
        out.is_error && !outside.join("x.txt").exists(),
        "{}",
        out.content
    );
    let _ = std::fs::remove_dir_all(ws.root());
    let _ = std::fs::remove_dir_all(&outside);
}

#[tokio::test]
async fn text_with_a_hidden_secret_marker_is_not_written_back() {
    let ws = scratch("marker");
    let marker = crate::secrets::MARKER;
    let write = WriteFile::new(ws.clone())
        .execute(
            &json!({"path": "k", "content": format!("key = {marker}")}),
            "",
        )
        .await;
    assert!(
        write.is_error && write.content.contains("hidden"),
        "{}",
        write.content
    );
    std::fs::write(ws.root().join("k"), "key = real").unwrap();
    let edit = EditFile::new(ws.clone())
        .execute(
            &json!({"path": "k", "old_string": "real", "new_string": marker}),
            "",
        )
        .await;
    assert!(edit.is_error);
    assert_eq!(
        std::fs::read_to_string(ws.root().join("k")).unwrap(),
        "key = real"
    );
    let _ = std::fs::remove_dir_all(ws.root());
}

#[test]
fn the_file_tools_have_a_default_time_limit_and_a_command_keeps_its_own() {
    let toolbox = crate::Toolbox::coding(&std::env::temp_dir());
    for name in ["ls", "glob", "grep", "write"] {
        assert_eq!(
            toolbox.timeout_of(name),
            Some(std::time::Duration::from_secs(60)),
            "{name}"
        );
    }
    // An edit may run a check after it, so it has that much more while the experiment is on.
    assert_eq!(
        toolbox.timeout_of("edit"),
        Some(std::time::Duration::from_secs(60))
    );
    toolbox.set_economy(true);
    assert_eq!(
        toolbox.timeout_of("edit"),
        Some(std::time::Duration::from_secs(160))
    );
    assert_eq!(
        toolbox.timeout_of("read"),
        Some(std::time::Duration::from_secs(180)),
        "OCR and documents take longer"
    );
    assert_ne!(
        toolbox.timeout_of("shell"),
        Some(std::time::Duration::from_secs(60))
    );
}

#[tokio::test]
async fn writing_outside_the_workspace_is_refused() {
    let ws = scratch("fence");
    let out = WriteFile::new(ws)
        .execute(&json!({"path": "../../x", "content": "no"}), "")
        .await;
    assert!(out.is_error);
}

#[tokio::test]
async fn a_write_does_not_depend_on_a_fixed_temp_name_beside_the_file() {
    // The old writer used `x.viv-tmp` beside `x.txt`. Anything of that name there made every write to it fail.
    let ws = scratch("tempname");
    std::fs::create_dir(ws.root().join("x.viv-tmp")).unwrap();
    let out = WriteFile::new(ws.clone())
        .execute(&json!({"path": "x.txt", "content": "fine"}), "")
        .await;
    assert!(!out.is_error, "{}", out.content);
    assert_eq!(
        std::fs::read_to_string(ws.root().join("x.txt")).unwrap(),
        "fine"
    );
    let _ = std::fs::remove_dir_all(ws.root());
}
