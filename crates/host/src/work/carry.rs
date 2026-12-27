//! The files of a job: what the phone sent comes down, and what the work made goes back.

use std::path::{Path, PathBuf};

use serde_json::json;
use vivianne_hub_client::Transport;
use vivianne_projects::jobs::{Order, PART_BYTES, parts_of};

use super::folder::{free_path, made, sha256};
use super::job::Bench;
use super::telling::Telling;

impl<T: Transport + Clone + 'static> Bench<T> {
    pub(super) async fn fetch(&self, order: &Order, folder: &Path) -> Result<Vec<PathBuf>, String> {
        let mut paths = Vec::new();
        for (n, file) in order.files.iter().enumerate() {
            let mut bytes = Vec::new();
            for part in 0..parts_of(file.size) {
                let more = self
                    .insist(|| self.client.job_part(&order.id, n, part))
                    .await
                    .map_err(|e| format!("{} could not be fetched: {e}", file.name))?;
                bytes.extend_from_slice(&more);
                if bytes.len() as u64 > file.size {
                    break;
                }
            }
            if bytes.len() as u64 != file.size || sha256(&bytes) != file.sha256.to_lowercase() {
                return Err(format!("{} did not arrive as it was sent.", file.name));
            }
            let path = free_path(folder, &file.name);
            std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", file.name))?;
            paths.push(path);
        }
        Ok(paths)
    }

    /// Sends the finished files back. How many parts they took.
    pub(super) async fn deliver(
        &self,
        order: &Order,
        out: &Path,
        then: &std::collections::BTreeMap<String, String>,
        telling: &Telling,
    ) -> Result<u64, String> {
        let (files, left) = made(out, then);
        let mut parts = 0;
        for (n, file) in files.iter().enumerate() {
            let pieces: Vec<&[u8]> = if file.bytes.is_empty() {
                vec![&[]]
            } else {
                file.bytes.chunks(PART_BYTES).collect()
            };
            for (at, piece) in pieces.iter().enumerate() {
                self.insist(|| {
                    self.client
                        .put_job_part(&order.id, &self.lease, n, at, piece)
                })
                .await
                .map_err(|e| format!("{} could not be sent back: {e}", file.name))?;
                parts += 1;
            }
            let body = json!({ "index": n, "name": file.name, "size": file.bytes.len(), "sha256": file.sha256 });
            telling.say(format!("file:{n}"), "file", body);
        }
        if !left.is_empty() {
            telling.note(
                "left",
                &format!(
                    "Too large or too many to send, so still on {}: {}. They are in {}.",
                    self.name,
                    left.join(", "),
                    out.display()
                ),
            );
        }
        Ok(parts)
    }
}
