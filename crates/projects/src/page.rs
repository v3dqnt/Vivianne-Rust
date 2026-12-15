//! A project's page beyond its listing: its icon, screenshots and video links, its changelog, and who committed to
//! its linked repository. Members write it and anyone who may see the project reads it, so everything is checked
//! here and drawn as plain text. Pictures are files in the service's storage, named only by [`media_path`]; videos
//! are links, opened in the person's own browser.

use serde::{Deserialize, Serialize};

use crate::model::{Invalid, Project, ProjectId, UserId, has_controls};
use crate::permission::{Permission, authorize};
use crate::service::{Call, Error, Projects};
use crate::store::Store;

pub const MAX_SCREENSHOTS: usize = 12;
pub const MAX_VIDEOS: usize = 4;
pub const MAX_CHANGES: usize = 200;
pub const MAX_NOTES: usize = 20_000;
pub const MAX_CAPTION: usize = 200;
pub const MAX_VERSION: usize = 40;
pub const MAX_VIDEO_LINK: usize = 500;
/// The most contributors a page lists, busiest first.
pub const MAX_CONTRIBUTORS: usize = 30;
/// The most releases read from the repository, newest first.
pub const MAX_RELEASES: usize = 20;
/// A release's notes are cut to this many characters.
pub const MAX_RELEASE_NOTES: usize = 4_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Icon,
    Screenshot,
    Video,
}

impl MediaKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Icon => "icon",
            Self::Screenshot => "screenshot",
            Self::Video => "video",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "icon" => Some(Self::Icon),
            "screenshot" => Some(Self::Screenshot),
            "video" => Some(Self::Video),
            _ => None,
        }
    }

    /// The start of a stored file's name; a video is not a file.
    fn label(self) -> Option<&'static str> {
        match self {
            Self::Icon => Some("icon-"),
            Self::Screenshot => Some("shot-"),
            Self::Video => None,
        }
    }

    /// How many of this kind a page may show.
    #[must_use]
    pub fn most(self) -> usize {
        match self {
            Self::Icon => 1,
            Self::Screenshot => MAX_SCREENSHOTS,
            Self::Video => MAX_VIDEOS,
        }
    }
}

/// One picture or video on a page. A picture has `file` (its path in storage), a video has `url`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Media {
    pub id: String,
    pub kind: MediaKind,
    pub position: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default)]
    pub caption: String,
    pub added_by: UserId,
    pub added_at: u64,
}

/// A changelog entry a member wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub id: String,
    pub version: String,
    /// `YYYY-MM-DD`.
    pub released_on: String,
    pub notes: String,
    pub written_by: UserId,
    pub written_at: u64,
    pub edited_at: u64,
}

/// Someone who committed to the linked repository, as GitHub last said.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contributor {
    pub login: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
    pub commits: u32,
}

/// A release of the linked repository, read from GitHub when the page is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub tag: String,
    #[serde(default)]
    pub name: String,
    /// `YYYY-MM-DD`.
    pub published_on: String,
    #[serde(default)]
    pub notes: String,
    pub url: String,
}

// Wire bodies.

/// `GET /v1/projects/{id}/page`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    pub media: Vec<Media>,
    pub changes: Vec<Change>,
    pub contributors: Vec<Contributor>,
    pub releases: Vec<Release>,
    /// Whether the caller may change the page.
    pub can_edit: bool,
    /// Where uploaded pictures are read from: `<storage>/<file>`. Empty when the service keeps no files.
    pub storage: String,
}

/// `POST /v1/projects/{id}/page/upload`: the kind of picture about to be sent and its kind of file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MediaRequest {
    /// `icon` or `screenshot`.
    pub kind: String,
    /// `png`, `jpg`, `webp` or `gif`.
    pub ext: String,
}

/// `POST /v1/projects/{id}/page/media`: a picture already uploaded (`file`) or a video link (`url`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddMedia {
    pub kind: String,
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub caption: String,
}

/// `POST /v1/projects/{id}/page/changes` and `PUT …/changes/{change}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WriteChange {
    pub version: String,
    pub released_on: String,
    pub notes: String,
}

/// The kinds of picture file storage takes. SVG is not one: it can carry script.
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

/// Where a new picture of `project`'s goes: `<project>/icon-<now>.<ext>` or `shot-`. `None` for a video or an
/// extension storage does not take.
#[must_use]
pub fn media_path(project: &ProjectId, kind: MediaKind, ext: &str, now: u64) -> Option<String> {
    let label = kind.label()?;
    let path = format!("{}/{label}{now}.{}", project.0, plain_extension(ext)?);
    // What this makes is what adding it will later accept: nothing else.
    plain_media_file(project, kind, &path)
}

/// The path to keep for a picture of `project`'s, if it is one [`media_path`] would make. Anything else, a path
/// into another project's folder included, is refused.
#[must_use]
pub fn plain_media_file(project: &ProjectId, kind: MediaKind, path: &str) -> Option<String> {
    let rest = path.strip_prefix(project.0.as_str())?.strip_prefix('/')?;
    let (stamp, ext) = rest.strip_prefix(kind.label()?)?.split_once('.')?;
    let stamp_ok = (1..=16).contains(&stamp.len()) && stamp.bytes().all(|b| b.is_ascii_digit());
    let ext_ok = matches!(ext, "png" | "jpg" | "webp" | "gif");
    (stamp_ok && ext_ok).then(|| path.to_owned())
}

/// A video link to keep: `https`, one line, no spaces or credentials, at most [`MAX_VIDEO_LINK`] long.
#[must_use]
pub fn plain_video_link(url: &str) -> Option<String> {
    let url = url.trim();
    let rest = url.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let ok = url.len() <= MAX_VIDEO_LINK
        && !host.is_empty()
        && !host.contains('@')
        && host.contains('.')
        && !url
            .chars()
            .any(|c| c.is_whitespace() || c == '"' || c == '<' || c == '>')
        && !has_controls(url);
    ok.then(|| url.to_owned())
}

/// A caption to keep: one line of at most [`MAX_CAPTION`] characters. Empty is fine.
#[must_use]
pub fn plain_caption(caption: &str) -> Option<String> {
    let caption = caption.trim();
    let ok =
        caption.chars().count() <= MAX_CAPTION && !caption.contains('\n') && !has_controls(caption);
    ok.then(|| caption.to_owned())
}

/// Whether `day` is a real day written `YYYY-MM-DD`, between the years 1970 and 9999.
#[must_use]
pub fn plain_day(day: &str) -> bool {
    let parts: Vec<&str> = day.split('-').collect();
    let [y, m, d] = parts.as_slice() else {
        return false;
    };
    let digits = |s: &str, n| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    if !(digits(y, 4) && digits(m, 2) && digits(d, 2)) {
        return false;
    }
    let (y, m, d): (u32, u32, u32) = (
        y.parse().unwrap_or(0),
        m.parse().unwrap_or(0),
        d.parse().unwrap_or(0),
    );
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    y >= 1970 && (1..=days).contains(&d)
}

impl WriteChange {
    /// The entry as it is kept: trimmed, one kind of line end, and checked.
    ///
    /// # Errors
    /// A field is too long, holds control characters, or the date is not a real day.
    pub fn tidied(&self) -> Result<Self, Invalid> {
        let version = self.version.trim();
        if version.is_empty()
            || version.chars().count() > MAX_VERSION
            || version.contains('\n')
            || has_controls(version)
        {
            return Err(Invalid::Version);
        }
        let day = self.released_on.trim();
        if !plain_day(day) {
            return Err(Invalid::ReleaseDate);
        }
        let notes = crate::about::pasted(self.notes.trim());
        if notes.chars().count() > MAX_NOTES || has_controls(&notes) {
            return Err(Invalid::Notes);
        }
        Ok(Self {
            version: version.to_owned(),
            released_on: day.to_owned(),
            notes,
        })
    }
}

/// Whether one more `kind` fits beside `existing`. An icon always fits: a new one replaces the old.
///
/// # Errors
/// The page already shows as many of that kind as it may.
pub fn room_for(existing: &[Media], kind: MediaKind) -> Result<(), Invalid> {
    if kind == MediaKind::Icon {
        return Ok(());
    }
    let held = existing.iter().filter(|m| m.kind == kind).count();
    (held < kind.most()).then_some(()).ok_or(Invalid::MediaFull)
}

/// A GitHub login: 1 to 39 letters, digits or single hyphens, not starting or ending with one.
#[must_use]
pub fn plain_login(login: &str) -> bool {
    (1..=39).contains(&login.len())
        && login
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && !login.starts_with('-')
        && !login.ends_with('-')
        && !login.contains("--")
    // Bots (`name[bot]`) are left out by the character check above.
}

/// A contributor's picture as GitHub serves it, and nothing else.
#[must_use]
pub fn plain_github_avatar(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://avatars.githubusercontent.com/")?;
    let ok = url.len() <= 300
        && !rest.is_empty()
        && !url
            .chars()
            .any(|c| c.is_whitespace() || c == '"' || c == '<' || c == '>')
        && !has_controls(url);
    ok.then(|| url.to_owned())
}

/// A release's page on github.com, for the repository `repository` (`owner/name`), and nothing else.
#[must_use]
pub fn plain_release_link(repository: &str, url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://github.com/")?;
    let tail = rest.strip_prefix(repository)?.strip_prefix("/releases/")?;
    let ok = url.len() <= 500
        && !tail.is_empty()
        && !url
            .chars()
            .any(|c| c.is_whitespace() || c == '"' || c == '<' || c == '>')
        && !has_controls(url);
    ok.then(|| url.to_owned())
}

/// Text from GitHub made what a page holds: one kind of line end, no control characters, cut to `most` characters.
#[must_use]
pub fn plain_text(text: &str, most: usize) -> String {
    crate::about::pasted(text)
        .chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .filter(|c| {
            !matches!(c, '\u{200e}' | '\u{200f}' | '\u{061c}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(most)
        .collect()
}

impl<S: Store> Projects<'_, S> {
    /// The project whose page `call` reads, and whether they may change it. A project they may not see is missing.
    ///
    /// # Errors
    /// The project is missing or hidden from the caller, or storage failed.
    pub fn page_reader(&self, call: &Call, id: &ProjectId) -> Result<(Project, bool), Error> {
        let (project, member) = self.seen(call, id)?;
        let can_edit = authorize(&project, member.as_ref(), Permission::EditPage).is_ok();
        Ok((project, can_edit))
    }

    /// The project whose page `call` changes: owners and maintainers of an active project.
    ///
    /// # Errors
    /// The caller may not change the page, the project is missing, or storage failed.
    pub fn page_editor(&self, call: &Call, id: &ProjectId) -> Result<Project, Error> {
        self.allowed(call, id, Permission::EditPage)
            .map(|(project, _)| project)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(n: usize) -> Vec<Media> {
        (0..n)
            .map(|i| Media {
                id: i.to_string(),
                kind: MediaKind::Screenshot,
                position: u32::try_from(i).unwrap_or(0),
                file: Some(format!("p/shot-{i}.png")),
                url: None,
                caption: String::new(),
                added_by: UserId::from("u"),
                added_at: 0,
            })
            .collect()
    }

    #[test]
    fn a_picture_path_is_one_this_project_would_make() {
        let p = ProjectId("p1".into());
        assert_eq!(
            media_path(&p, MediaKind::Icon, "JPEG", 17),
            Some("p1/icon-17.jpg".into())
        );
        assert_eq!(media_path(&p, MediaKind::Video, "png", 1), None);
        assert_eq!(media_path(&p, MediaKind::Screenshot, "svg", 1), None);
        let kept = |kind, path: &str| plain_media_file(&p, kind, path);
        assert!(kept(MediaKind::Screenshot, "p1/shot-1700000000000.webp").is_some());
        for bad in [
            "p2/shot-1.png",
            "p1/icon-1.png",
            "p1/shot-1.svg",
            "p1/shot-x.png",
            "p1/../p2/shot-1.png",
            "p1/shot-1.png/x",
            "p12/shot-1.png",
            "https://example.com/a.png",
        ] {
            assert_eq!(kept(MediaKind::Screenshot, bad), None, "{bad}");
        }
    }

    #[test]
    fn a_video_is_a_plain_https_link() {
        assert!(plain_video_link(" https://www.youtube.com/watch?v=abc ").is_some());
        for bad in [
            "http://youtube.com/x",
            "javascript:alert(1)",
            "https://user:pw@evil.com/x",
            "https://localhost/x",
            "https://a.com/x y",
            "https:///x",
        ] {
            assert_eq!(plain_video_link(bad), None, "{bad}");
        }
        assert!(
            plain_video_link(&format!("https://a.com/{}", "x".repeat(MAX_VIDEO_LINK))).is_none()
        );
    }

    #[test]
    fn a_changelog_entry_is_checked() {
        let entry = |v: &str, d: &str, n: &str| WriteChange {
            version: v.into(),
            released_on: d.into(),
            notes: n.into(),
        };
        let ok = entry(" v1.2 ", "2026-02-28", "Fixed\r\nthings").tidied();
        assert_eq!(
            ok.map(|e| (e.version, e.notes)),
            Ok(("v1.2".into(), "Fixed\nthings".into()))
        );
        assert_eq!(entry("", "2026-01-01", "").tidied(), Err(Invalid::Version));
        assert_eq!(
            entry("v1", "2026-02-30", "").tidied(),
            Err(Invalid::ReleaseDate)
        );
        assert_eq!(
            entry("v1", "2026-2-3", "").tidied(),
            Err(Invalid::ReleaseDate)
        );
        assert!(plain_day("2024-02-29"));
        assert!(!plain_day("2023-02-29"));
        assert_eq!(
            entry("v1", "2026-01-01", "bell\u{7}").tidied(),
            Err(Invalid::Notes)
        );
    }

    #[test]
    fn a_page_holds_a_bounded_number_of_each_kind() {
        assert!(room_for(&shot(MAX_SCREENSHOTS - 1), MediaKind::Screenshot).is_ok());
        assert_eq!(
            room_for(&shot(MAX_SCREENSHOTS), MediaKind::Screenshot),
            Err(Invalid::MediaFull)
        );
        assert!(room_for(&shot(MAX_SCREENSHOTS), MediaKind::Icon).is_ok());
    }

    #[test]
    fn what_github_says_is_checked_before_it_is_kept() {
        assert!(plain_login("octo-cat"));
        assert!(!plain_login("dependabot[bot]"));
        assert!(!plain_login("-x"));
        assert!(plain_github_avatar("https://avatars.githubusercontent.com/u/1?v=4").is_some());
        assert!(plain_github_avatar("https://evil.com/u/1").is_none());
        assert!(plain_release_link("a/b", "https://github.com/a/b/releases/tag/v1").is_some());
        assert!(plain_release_link("a/b", "https://github.com/a/bc/releases/tag/v1").is_none());
        assert_eq!(plain_text("a\r\nb\u{7}c\u{202e}", 3), "a\nb");
    }
}
