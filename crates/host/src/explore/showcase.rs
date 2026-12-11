//! A project's page as people see it beyond its listing: its icon, screenshots and video links, who committed to its
//! repository, and its changelog (entries members wrote, beside the repository's releases). Pictures come only from
//! the service's own file storage and GitHub's avatar host; links only go to https addresses the service checked, and
//! open in the person's own browser. The text is still drawn as plain text.

use serde::Serialize;
use vivianne_hub_client::{Error, avatar, picture};
use vivianne_projects::model::ProjectId;
use vivianne_projects::page::{
    AddMedia, MediaKind, Page, WriteChange, plain_github_avatar, plain_login, plain_media_file,
    plain_video_link,
};

use super::{Explore, Open, words::host_of};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Picture {
    pub id: String,
    pub url: String,
    pub caption: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Video {
    pub id: String,
    pub url: String,
    pub caption: String,
    /// Where it is hosted, to say before it is opened.
    pub site: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Contributor {
    pub login: String,
    pub avatar: Option<String>,
    pub commits: u32,
    pub profile: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// A written entry's id; `None` for a release read from GitHub.
    pub id: Option<String>,
    pub version: String,
    pub title: String,
    pub day: String,
    pub notes: String,
    pub link: Option<String>,
    pub from_github: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Showcase {
    pub icon: Option<Picture>,
    pub screenshots: Vec<Picture>,
    pub videos: Vec<Video>,
    pub contributors: Vec<Contributor>,
    pub changelog: Vec<Entry>,
    pub can_edit: bool,
    pub room_for_screenshots: bool,
    pub room_for_videos: bool,
}

/// The address of a stored picture of `project`'s, only when both halves are what the service would have made.
fn picture_url(storage: &str, project: &ProjectId, kind: MediaKind, file: &str) -> Option<String> {
    let base = storage.strip_prefix("https://")?;
    let plain_base = !base.is_empty()
        && base.contains("/storage/v1/object/public/")
        && !base
            .chars()
            .any(|c| c.is_whitespace() || c == '?' || c == '#' || c == '@');
    let file = plain_media_file(project, kind, file)?;
    plain_base.then(|| format!("{storage}/{file}"))
}

/// What the page shows of `page`, everything the service sent checked again here.
#[must_use]
pub fn showcase(project: &ProjectId, page: &Page) -> Showcase {
    let mut icon = None;
    let (mut screenshots, mut videos) = (Vec::new(), Vec::new());
    for media in &page.media {
        match media.kind {
            MediaKind::Video => {
                if let Some(url) = media.url.as_deref().and_then(plain_video_link) {
                    videos.push(Video {
                        id: media.id.clone(),
                        site: host_of(&url).to_owned(),
                        url,
                        caption: media.caption.clone(),
                    });
                }
            }
            kind => {
                let url = media
                    .file
                    .as_deref()
                    .and_then(|f| picture_url(&page.storage, project, kind, f));
                if let Some(url) = url {
                    let picture = Picture {
                        id: media.id.clone(),
                        url,
                        caption: media.caption.clone(),
                    };
                    if kind == MediaKind::Icon {
                        icon = Some(picture);
                    } else {
                        screenshots.push(picture);
                    }
                }
            }
        }
    }
    let contributors = page
        .contributors
        .iter()
        .filter(|c| plain_login(&c.login))
        .map(|c| Contributor {
            login: c.login.clone(),
            avatar: c.avatar.as_deref().and_then(plain_github_avatar),
            commits: c.commits,
            profile: format!("https://github.com/{}", c.login),
        })
        .collect();
    let mut changelog: Vec<Entry> = page
        .changes
        .iter()
        .map(|c| Entry {
            id: Some(c.id.clone()),
            version: c.version.clone(),
            title: String::new(),
            day: c.released_on.clone(),
            notes: c.notes.clone(),
            link: None,
            from_github: false,
        })
        .collect();
    // A release already written up by hand (same version) is shown once, as written.
    for release in &page.releases {
        if changelog.iter().any(|e| e.version == release.tag) {
            continue;
        }
        changelog.push(Entry {
            id: None,
            version: release.tag.clone(),
            title: release.name.clone(),
            day: release.published_on.clone(),
            notes: release.notes.clone(),
            link: Some(release.url.clone()),
            from_github: true,
        });
    }
    changelog.sort_by(|a, b| b.day.cmp(&a.day));
    let count = |kind| page.media.iter().filter(|m| m.kind == kind).count();
    Showcase {
        icon,
        screenshots,
        videos,
        contributors,
        changelog,
        can_edit: page.can_edit,
        room_for_screenshots: count(MediaKind::Screenshot) < MediaKind::Screenshot.most(),
        room_for_videos: count(MediaKind::Video) < MediaKind::Video.most(),
    }
}

pub(super) fn of(open: &Open) -> Option<Showcase> {
    open.page
        .as_ref()
        .map(|page| showcase(&open.listing.id, page))
}

impl Explore {
    /// Reads the open project's page.
    pub(super) async fn load_showcase(&self) {
        let Some((service, generation)) = self.service() else {
            return;
        };
        let Some(id) = self.state().open.as_ref().map(|o| o.listing.id.clone()) else {
            return;
        };
        let found = service.page(&id).await;
        let mut state = self.state();
        match found {
            Ok(page) => {
                if let Some(open) = state.open_at(generation, &id) {
                    open.page = Some(page);
                    open.pages_off = false;
                }
            }
            // An older service has no pages: the page says so and shows what it can without them.
            Err(Error::NotFound) => {
                if let Some(open) = state.open_at(generation, &id) {
                    open.pages_off = true;
                }
            }
            Err(error) => state.failed(&error),
        }
    }

    /// Runs one change to the open page, then reads it again and says `done` or what went wrong.
    async fn change_page<F, Fut>(&self, done: &str, change: F)
    where
        F: FnOnce(super::Service, ProjectId) -> Fut,
        Fut: std::future::Future<Output = Result<(), Error>>,
    {
        let Some((service, _)) = self.service() else {
            return;
        };
        let Some(id) = self.state().open.as_ref().map(|o| o.listing.id.clone()) else {
            return;
        };
        self.state().clear_messages();
        let result = change(service, id).await;
        match result {
            Ok(()) => {
                self.load_showcase().await;
                self.state().notice = Some(done.to_owned());
            }
            Err(error) => self.state().failed(&error),
        }
    }

    /// Sends the picture at `path` (a file the person picked) as the icon or a screenshot.
    pub async fn upload_media(&self, kind: MediaKind, path: String, caption: String) {
        let done = if kind == MediaKind::Icon {
            "Icon changed."
        } else {
            "Screenshot added."
        };
        self.change_page(done, |service, id| async move {
            let bytes = tokio::task::spawn_blocking(move || std::fs::read(path))
                .await
                .map_err(|e| Error::Refused(e.to_string()))?
                .map_err(|e| Error::Refused(e.to_string()))?;
            if bytes.len() > avatar::MAX_BYTES {
                return Err(Error::Refused("a picture is at most 2 MB".to_owned()));
            }
            let ext = avatar::sniff(&bytes).ok_or_else(|| {
                Error::Refused("that is not a png, jpg, webp or gif picture".to_owned())
            })?;
            let ticket = service.page_ticket(&id, kind.as_str(), ext).await?;
            picture::upload(&ticket.url, bytes)
                .await
                .map_err(Error::Refused)?;
            let add = AddMedia {
                kind: kind.as_str().to_owned(),
                file: Some(ticket.path),
                url: None,
                caption,
            };
            service.add_media(&id, &add).await.map(|_| ())
        })
        .await;
    }

    pub async fn add_video(&self, url: String, caption: String) {
        self.change_page("Video added.", |service, id| async move {
            let add = AddMedia {
                kind: "video".to_owned(),
                file: None,
                url: Some(url),
                caption,
            };
            service.add_media(&id, &add).await.map(|_| ())
        })
        .await;
    }

    pub async fn remove_media(&self, media: String) {
        self.change_page("Removed.", |service, id| async move {
            service.remove_media(&id, &media).await
        })
        .await;
    }

    /// Writes a new entry, or rewrites `change`.
    pub async fn write_change(&self, change: Option<String>, entry: WriteChange) {
        let done = if change.is_some() {
            "Entry saved."
        } else {
            "Entry added."
        };
        self.change_page(done, |service, id| async move {
            service.write_change(&id, change.as_deref(), &entry).await
        })
        .await;
    }

    pub async fn remove_change(&self, change: String) {
        self.change_page("Entry removed.", |service, id| async move {
            service.remove_change(&id, &change).await
        })
        .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vivianne_projects::model::UserId;
    use vivianne_projects::page::{Change, Media, Release};

    fn media(id: &str, kind: MediaKind, file: Option<&str>, url: Option<&str>) -> Media {
        Media {
            id: id.into(),
            kind,
            position: 0,
            file: file.map(str::to_owned),
            url: url.map(str::to_owned),
            caption: String::new(),
            added_by: UserId::from("u"),
            added_at: 0,
        }
    }

    #[test]
    fn only_checked_pictures_and_links_are_shown_and_releases_join_the_changelog() {
        let p = ProjectId("p1".into());
        let page = Page {
            media: vec![
                media("i", MediaKind::Icon, Some("p1/icon-1.png"), None),
                media("s", MediaKind::Screenshot, Some("p1/shot-2.png"), None),
                media("x", MediaKind::Screenshot, Some("p2/shot-2.png"), None),
                media("v", MediaKind::Video, None, Some("https://youtu.be/abc")),
                media("w", MediaKind::Video, None, Some("javascript:alert(1)")),
            ],
            changes: vec![Change {
                id: "c".into(),
                version: "v1.1".into(),
                released_on: "2026-12-05".into(),
                notes: "Written".into(),
                written_by: UserId::from("u"),
                written_at: 0,
                edited_at: 0,
            }],
            contributors: Vec::new(),
            releases: vec![
                Release {
                    tag: "v1.1".into(),
                    name: String::new(),
                    published_on: "2026-12-05".into(),
                    notes: "From GitHub".into(),
                    url: "https://github.com/a/b/releases/tag/v1.1".into(),
                },
                Release {
                    tag: "v1.2".into(),
                    name: "Two".into(),
                    published_on: "2026-12-09".into(),
                    notes: String::new(),
                    url: "https://github.com/a/b/releases/tag/v1.2".into(),
                },
            ],
            can_edit: true,
            storage: "https://abc.supabase.co/storage/v1/object/public/project-media".into(),
        };
        let shown = showcase(&p, &page);
        assert_eq!(
            shown.icon.map(|i| i.url),
            Some(
                "https://abc.supabase.co/storage/v1/object/public/project-media/p1/icon-1.png"
                    .into()
            )
        );
        assert_eq!(shown.screenshots.len(), 1);
        assert_eq!(shown.videos.len(), 1);
        let versions: Vec<_> = shown
            .changelog
            .iter()
            .map(|e| (e.version.as_str(), e.from_github))
            .collect();
        assert_eq!(versions, [("v1.2", true), ("v1.1", false)]);

        let unstored = Page {
            storage: String::new(),
            ..page
        };
        assert!(showcase(&p, &unstored).icon.is_none());
    }
}
