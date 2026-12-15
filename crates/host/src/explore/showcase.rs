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

use super::unpublished::{Change, DRAFT_ID, Unpublished, save};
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

/// The open page as its viewer sees it: with their draft applied, and the controls for changing it only while editing.
pub(super) fn of(open: &Open) -> Option<Showcase> {
    let mut shown = showcase(&open.listing.id, open.page.as_ref()?);
    if let Some(draft) = &open.unpublished {
        preview(&mut shown, draft);
    }
    shown.can_edit = shown.can_edit && open.editing;
    Some(shown)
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

    /// One change to the open page: into the draft when one is open, else straight to the service, after which the
    /// page is read again. Says `done` or what went wrong.
    async fn change_page(&self, done: &str, change: Change) {
        let Some((service, _)) = self.service() else {
            return;
        };
        let id = {
            let mut state = self.state();
            state.clear_messages();
            let (dir, address) = state.drafts_dir();
            let Some(open) = state.open.as_mut() else {
                return;
            };
            if open.editing {
                let id = open.listing.id.clone();
                let revision = open.record.as_ref().map_or(0, |r| r.revision);
                let draft = open
                    .unpublished
                    .get_or_insert_with(|| Unpublished::new(revision));
                draft.record(change);
                let kept = save(&dir, &address, &id, draft);
                match kept {
                    Ok(()) => state.notice = Some("Kept in your draft.".to_owned()),
                    Err(error) => {
                        state.problem = Some(format!("The draft could not be kept: {error}"))
                    }
                }
                return;
            }
            open.listing.id.clone()
        };
        match apply(&service, &id, change).await {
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
        self.change_page(
            done,
            Change::Upload {
                kind,
                path,
                caption,
            },
        )
        .await;
    }

    pub async fn add_video(&self, url: String, caption: String) {
        self.change_page("Video added.", Change::AddVideo { url, caption })
            .await;
    }

    pub async fn remove_media(&self, media: String) {
        self.change_page("Removed.", Change::RemoveMedia { id: media })
            .await;
    }

    /// Writes a new entry, or rewrites `change`.
    pub async fn write_change(&self, change: Option<String>, entry: WriteChange) {
        let done = if change.is_some() {
            "Entry saved."
        } else {
            "Entry added."
        };
        self.change_page(done, Change::WriteChange { id: change, entry })
            .await;
    }

    pub async fn remove_change(&self, change: String) {
        self.change_page("Entry removed.", Change::RemoveChange { id: change })
            .await;
    }

    /// Opens the page for changing: what is changed is kept as a draft until it is published.
    pub fn start_editing(&self) {
        let mut state = self.state();
        state.clear_messages();
        if let Some(open) = state.open.as_mut() {
            open.editing = true;
        }
    }

    /// Shows the page as it will look, the draft applied, without the controls for changing it.
    pub fn stop_editing(&self) {
        let mut state = self.state();
        if let Some(open) = state.open.as_mut() {
            open.editing = false;
        }
    }

    /// Forgets the draft.
    pub fn discard_draft(&self) {
        let mut state = self.state();
        state.clear_messages();
        let (dir, address) = state.drafts_dir();
        let Some(open) = state.open.as_mut() else {
            return;
        };
        open.unpublished = None;
        open.editing = false;
        let id = open.listing.id.clone();
        match save(&dir, &address, &id, &Unpublished::default()) {
            Ok(()) => state.notice = Some("Draft discarded.".to_owned()),
            Err(error) => state.problem = Some(format!("The draft could not be removed: {error}")),
        }
    }

    /// Sends the draft, oldest change first. Each change is dropped from the draft once the service has it, so after
    /// a refusal the draft holds only what is left.
    pub async fn publish_draft(&self) {
        let Some((service, _)) = self.service() else {
            return;
        };
        let (id, draft, revision) = {
            let mut state = self.state();
            state.clear_messages();
            let Some(open) = state.open.as_ref() else {
                return;
            };
            let Some(draft) = open.unpublished.clone() else {
                return;
            };
            let revision = open.record.as_ref().map_or(draft.revision, |r| r.revision);
            (open.listing.id.clone(), draft, revision)
        };
        let mut left = draft;
        let mut failure = None;
        if let Some(listing) = left.listing.clone() {
            match self.send_listing(&service, &id, revision, listing).await {
                Ok(()) => left.listing = None,
                Err(error) => failure = Some(error),
            }
        }
        while failure.is_none() && !left.steps.is_empty() {
            let step = left.steps[0].clone();
            match apply(&service, &id, step.change).await {
                Ok(()) => {
                    left.steps.remove(0);
                }
                Err(error) => failure = Some(error),
            }
        }
        {
            let mut state = self.state();
            let (dir, address) = state.drafts_dir();
            let kept = save(&dir, &address, &id, &left);
            if let Some(open) = state.open.as_mut().filter(|o| o.listing.id == id) {
                open.unpublished = (!left.is_empty()).then_some(left);
                open.editing = open.editing && open.unpublished.is_some();
            }
            if let Err(error) = kept {
                state.problem = Some(format!("The draft could not be kept: {error}"));
            }
        }
        self.load_showcase().await;
        let mut state = self.state();
        match failure {
            Some(error) => state.failed(&error),
            None => state.notice = Some("Published.".to_owned()),
        }
    }
}

/// Sends one change to the service.
async fn apply(service: &super::Service, id: &ProjectId, change: Change) -> Result<(), Error> {
    match change {
        Change::Upload {
            kind,
            path,
            caption,
        } => {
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
            let ticket = service.page_ticket(id, kind.as_str(), ext).await?;
            picture::upload(&ticket.url, bytes)
                .await
                .map_err(Error::Refused)?;
            let add = AddMedia {
                kind: kind.as_str().to_owned(),
                file: Some(ticket.path),
                url: None,
                caption,
            };
            service.add_media(id, &add).await.map(|_| ())
        }
        Change::AddVideo { url, caption } => {
            let add = AddMedia {
                kind: "video".to_owned(),
                file: None,
                url: Some(url),
                caption,
            };
            service.add_media(id, &add).await.map(|_| ())
        }
        Change::RemoveMedia { id: media } => service.remove_media(id, &media).await,
        Change::WriteChange { id: change, entry } => {
            service.write_change(id, change.as_deref(), &entry).await
        }
        Change::RemoveChange { id: change } => service.remove_change(id, &change).await,
    }
}

/// The page as it will be once `draft` is published: what it adds shown with `draft-` ids (pictures from the files
/// picked here), what it removes left out.
pub fn preview(shown: &mut Showcase, draft: &Unpublished) {
    for step in &draft.steps {
        let id = format!("{DRAFT_ID}{}", step.key);
        match &step.change {
            Change::Upload {
                kind,
                path,
                caption,
            } => {
                let picture = Picture {
                    id,
                    url: path.clone(),
                    caption: caption.clone(),
                };
                if *kind == MediaKind::Icon {
                    shown.icon = Some(picture);
                } else {
                    shown.screenshots.push(picture);
                }
            }
            Change::AddVideo { url, caption } => {
                if let Some(url) = plain_video_link(url) {
                    shown.videos.push(Video {
                        id,
                        site: host_of(&url).to_owned(),
                        url,
                        caption: caption.clone(),
                    });
                }
            }
            Change::RemoveMedia { id: gone } => {
                if shown.icon.as_ref().is_some_and(|i| i.id == *gone) {
                    shown.icon = None;
                }
                shown.screenshots.retain(|p| p.id != *gone);
                shown.videos.retain(|v| v.id != *gone);
            }
            Change::WriteChange { id: None, entry } => shown.changelog.push(Entry {
                id: Some(id),
                version: entry.version.clone(),
                title: String::new(),
                day: entry.released_on.clone(),
                notes: entry.notes.clone(),
                link: None,
                from_github: false,
            }),
            Change::WriteChange {
                id: Some(which),
                entry,
            } => {
                if let Some(kept) = shown
                    .changelog
                    .iter_mut()
                    .find(|e| e.id.as_deref() == Some(which.as_str()))
                {
                    kept.version.clone_from(&entry.version);
                    kept.day.clone_from(&entry.released_on);
                    kept.notes.clone_from(&entry.notes);
                }
            }
            Change::RemoveChange { id: gone } => {
                shown
                    .changelog
                    .retain(|e| e.id.as_deref() != Some(gone.as_str()));
            }
        }
    }
    shown.changelog.sort_by(|a, b| b.day.cmp(&a.day));
    shown.room_for_screenshots = shown.screenshots.len() < MediaKind::Screenshot.most();
    shown.room_for_videos = shown.videos.len() < MediaKind::Video.most();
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
