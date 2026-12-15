//! Tests for `host.rs`.

use super::download::{check_sha256, github_digest, unpack_zip};
use std::io::Write as _;

#[test]
fn an_archive_cannot_write_outside_its_folder_or_leave_a_link_and_a_bad_checksum_is_refused() {
    let dir = std::env::temp_dir().join(format!("viv-unpack-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("out")).expect("a folder");
    let zip_path = dir.join("a.zip");
    {
        let mut w = zip::ZipWriter::new(std::fs::File::create(&zip_path).expect("a file"));
        let opts = zip::write::SimpleFileOptions::default();
        w.start_file("bin/ok.txt", opts).expect("entry");
        w.write_all(b"fine").expect("write");
        w.start_file("../escaped.txt", opts).expect("entry");
        w.write_all(b"bad").expect("write");
        w.add_symlink("bin/link", "/etc/passwd", opts)
            .expect("link");
        w.finish().expect("finish");
    }
    unpack_zip(&zip_path, &dir.join("out")).expect("unpacks");
    assert!(dir.join("out").join("bin").join("ok.txt").exists());
    assert!(!dir.join("escaped.txt").exists());
    assert!(dir
        .join("out")
        .join("bin")
        .join("link")
        .symlink_metadata()
        .is_err());

    assert!(github_digest(&serde_json::json!({})).is_err());
    assert!(check_sha256(&zip_path, &"0".repeat(64)).is_err());
    assert!(
        !zip_path.exists(),
        "a file that fails its checksum is deleted"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
