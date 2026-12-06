use super::*;
use crate::builtin::Tool;

#[tokio::test]
async fn read_only_refuses_writes_and_a_command_that_cannot_be_confined_does_not_run() {
    let dir = std::env::temp_dir().join(format!("viv-confined-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let confinement = Confinement::default();
    confinement.set(Mode::ReadOnly);
    let write = WriteFile::new(Workspace::new(&dir)).confined(confinement.clone());
    let refused = write
        .execute(&json!({"path": "a.txt", "content": "x"}), "")
        .await;
    assert!(
        refused.is_error && refused.content.contains("read-only"),
        "{}",
        refused.content
    );
    assert!(!dir.join("a.txt").exists());
    if cfg!(windows) {
        let shell = Shell::new(Workspace::new(&dir)).confined(confinement);
        let out = shell
            .execute(&json!({"command": "Set-Content b.txt x"}), "")
            .await;
        assert!(
            out.is_error
                && out
                    .content
                    .contains("refusing to run the command unconfined"),
            "{}",
            out.content
        );
        assert!(!dir.join("b.txt").exists());
    }
    let _ = std::fs::remove_dir_all(&dir);
}
