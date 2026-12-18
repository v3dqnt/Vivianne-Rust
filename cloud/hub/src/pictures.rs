//! Where a person's photo and banner are put: a public file bucket (`cloud/supabase/migrations/0006_profile_pictures.sql`).
//! The service never takes the picture's bytes. It asks the file storage for a one-use upload address for one file in
//! the person's own folder, with the storage's service key (which lives in the server's environment and nowhere
//! else), and hands that address to the app, which sends the file straight there. The name is chosen here, from the
//! caller's id, the kind and the time, so nobody can write anywhere else.

use std::time::Duration;

use reqwest::Url;
use vivianne_projects::model::UserId;
use vivianne_projects::wire::PictureTicket;

use crate::people::{Picture, plain_picture};

const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_REPLY: usize = 8 * 1024;
const BUCKET: &str = "profiles";
/// Where project pages keep their icon and screenshots (`cloud/supabase/migrations/0007_project_pages.sql`).
pub const MEDIA_BUCKET: &str = "project-media";

/// The file kinds the bucket takes.
#[must_use]
pub fn plain_extension(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "png" => Some("png"),
        "jpg" | "jpeg" => Some("jpg"),
        "webp" => Some("webp"),
        "gif" => Some("gif"),
        _ => None,
    }
}

/// The picture's path in the bucket: `<user>/avatar-<now>.<ext>`. `None` for an extension the bucket does not take.
#[must_use]
pub fn path_for(user: &UserId, which: Picture, ext: &str, now: u64) -> Option<String> {
    let label = match which {
        Picture::Avatar => "avatar",
        Picture::Banner => "banner",
    };
    let path = format!("{}/{label}-{now}.{}", user.0, plain_extension(ext)?);
    // What this makes is what `PUT /v1/me` will later accept: nothing else.
    plain_picture(user, which, &path)
}

/// The file storage, reached with its service key.
#[derive(Clone)]
pub struct Uploads {
    base: Url,
    key: String,
    client: reqwest::Client,
}

impl std::fmt::Debug for Uploads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Uploads").finish_non_exhaustive()
    }
}

impl Uploads {
    /// `base` is the project's address (`https://<ref>.supabase.co`); `key` is its service key.
    ///
    /// # Errors
    /// The address is not a plain `https` one, or the key is empty.
    pub fn new(base: &str, key: &str) -> Result<Self, String> {
        let base = Url::parse(base.trim().trim_end_matches('/'))
            .ok()
            .filter(|u| {
                u.scheme() == "https"
                    && u.host_str().is_some()
                    && u.username().is_empty()
                    && u.query().is_none()
                    && u.fragment().is_none()
            })
            .ok_or("the file storage address is a plain https address")?;
        if key.trim().is_empty() {
            return Err("the file storage key is empty".to_owned());
        }
        let client = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            base,
            key: key.trim().to_owned(),
            client,
        })
    }

    /// An upload address for `path`, which the app sends the file to.
    ///
    /// # Errors
    /// The storage did not answer, refused, or answered with something that is not an address for this file.
    pub async fn ticket(&self, path: &str) -> Result<PictureTicket, String> {
        self.ticket_in(BUCKET, path).await
    }

    /// Where anyone reads the files of `bucket`: `<this>/<path>`.
    #[must_use]
    pub fn public_base(&self, bucket: &str) -> String {
        format!(
            "{}/storage/v1/object/public/{bucket}",
            self.base.as_str().trim_end_matches('/')
        )
    }

    /// [`Self::ticket`] for a file in `bucket`.
    ///
    /// # Errors
    /// As [`Self::ticket`].
    pub async fn ticket_in(&self, bucket: &str, path: &str) -> Result<PictureTicket, String> {
        let sign = format!(
            "{}/storage/v1/object/upload/sign/{bucket}/{path}",
            self.base.as_str().trim_end_matches('/')
        );
        let mut request = self
            .client
            .post(sign)
            .header("apikey", &self.key)
            .header("content-type", "application/json")
            .body("{}");
        // Supabase's newer secret keys (`sb_secret_…`) are not tokens: sent as a bearer they are refused as a bad JWT.
        // The older `service_role` key is a JWT and is sent both ways.
        if !self.key.starts_with("sb_") {
            request = request.header("authorization", format!("Bearer {}", self.key));
        }
        let mut reply = request
            .send()
            .await
            .map_err(|e| e.without_url().to_string())?;
        if !reply.status().is_success() {
            // What the storage says about the refusal never holds the key, and is what says which of the key, the
            // address or the bucket is wrong.
            let status = reply.status();
            let said = reply.text().await.unwrap_or_default();
            let said: String = said.chars().take(200).collect();
            return Err(format!("the file storage answered {status}: {said}"));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = reply
            .chunk()
            .await
            .map_err(|e| e.without_url().to_string())?
        {
            if bytes.len() + chunk.len() > MAX_REPLY {
                return Err("the file storage's answer was too large".to_owned());
            }
            bytes.extend_from_slice(&chunk);
        }
        let said: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|_| "the file storage's answer is not understood")?;
        let relative = said["url"]
            .as_str()
            .ok_or("the file storage gave no address")?;
        let url = self.upload_address(bucket, relative, path)?;
        Ok(PictureTicket {
            path: path.to_owned(),
            url,
        })
    }

    /// The address the storage gave, as a full one, only when it is exactly the upload for `path` here.
    fn upload_address(&self, bucket: &str, relative: &str, path: &str) -> Result<String, String> {
        let expected = format!("/object/upload/sign/{bucket}/{path}?token=");
        if !relative.starts_with(&expected) || relative.len() > expected.len() + 4096 {
            return Err("the file storage gave an address for something else".to_owned());
        }
        Ok(format!(
            "{}/storage/v1{relative}",
            self.base.as_str().trim_end_matches('/')
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_made_from_the_caller_alone() {
        let ann = UserId::from("user_ann");
        assert_eq!(
            path_for(&ann, Picture::Avatar, "JPEG", 17),
            Some("user_ann/avatar-17.jpg".into())
        );
        assert_eq!(path_for(&ann, Picture::Banner, "svg", 17), None);
        assert_eq!(path_for(&ann, Picture::Banner, "png/../x", 17), None);
    }

    #[test]
    fn only_an_address_for_that_file_on_that_storage_is_handed_on() {
        let uploads = Uploads::new("https://abc.supabase.co/", "key").expect("builds");
        let path = "user_ann/avatar-17.png";
        let good = format!("/object/upload/sign/profiles/{path}?token=abc.def");
        assert_eq!(
            uploads.upload_address(BUCKET, &good, path).as_deref(),
            Ok(format!("https://abc.supabase.co/storage/v1{good}").as_str())
        );
        for bad in [
            "https://evil.test/x?token=1",
            "/object/upload/sign/profiles/user_bob/avatar-17.png?token=1",
            "/object/sign/profiles/user_ann/avatar-17.png?token=1",
            "",
        ] {
            assert!(uploads.upload_address(BUCKET, bad, path).is_err(), "{bad}");
        }
        assert!(Uploads::new("http://abc.supabase.co", "key").is_err());
        assert!(Uploads::new("https://abc.supabase.co", " ").is_err());
    }
}
