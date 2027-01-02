//! `/v1/projects/{id}/page…`: reading a project's page and changing its pictures, videos and changelog. The upload
//! address and the GitHub side are asynchronous and live in `answer.rs`; everything here is storage.

use serde_json::{Value, json};
use vivianne_projects::model::{Invalid, ProjectId};
use vivianne_projects::page::{
    AddMedia, Change, MAX_CHANGES, Media, MediaKind, Page, WriteChange, plain_caption,
    plain_media_file, plain_video_link, room_for,
};
use vivianne_projects::service::{Call, Error, Projects};

use crate::api::{Request, Response, body, failure, record, refused};
use crate::backend::Backend;

fn stored<T>(result: vivianne_projects::store::Stored<T>) -> Result<T, Response> {
    result.map_err(|e| refused(&e.into()))
}

fn invalid(why: Invalid) -> Response {
    refused(&Error::Invalid(why))
}

fn ok(value: Value) -> Response {
    Response {
        status: 200,
        body: value,
    }
}

/// The page as storage holds it, with the project's repository for the GitHub side to read. `releases` and
/// `storage` are filled in by the caller that can reach GitHub and the file storage.
pub fn read<B: Backend>(
    projects: &Projects<'_, B>,
    call: &Call,
    id: &ProjectId,
) -> Result<(Page, Option<String>, Option<u64>), Response> {
    let (project, can_edit) = projects.page_reader(call, id).map_err(|e| refused(&e))?;
    let (contributors, read_at) = stored(projects.store.contributors(id))?;
    let page = Page {
        media: stored(projects.store.media(id))?,
        changes: stored(projects.store.changes(id))?,
        contributors,
        releases: Vec::new(),
        can_edit,
        storage: String::new(),
    };
    Ok((page, project.repository, read_at))
}

pub(crate) fn route<B: Backend>(
    projects: &Projects<'_, B>,
    call: &Call,
    id: &ProjectId,
    rest: &[&str],
    request: &Request<'_>,
) -> Result<Response, Response> {
    let db = projects.store;
    Ok(match (request.method, rest) {
        ("GET", []) => ok(record(&read(projects, call, id)?.0)),
        ("POST", ["media"]) => {
            let asked: AddMedia = body(request)?;
            projects.page_editor(call, id).map_err(|e| refused(&e))?;
            let kind = MediaKind::parse(&asked.kind)
                .ok_or_else(|| failure(400, "media is an icon, a screenshot or a video"))?;
            let (file, url) = if kind == MediaKind::Video {
                let link = asked.url.as_deref().and_then(plain_video_link);
                (None, Some(link.ok_or_else(|| invalid(Invalid::VideoLink))?))
            } else {
                let path = asked
                    .file
                    .as_deref()
                    .and_then(|p| plain_media_file(id, kind, p));
                (Some(path.ok_or_else(|| invalid(Invalid::MediaFile))?), None)
            };
            let caption = plain_caption(&asked.caption).ok_or_else(|| invalid(Invalid::Caption))?;
            let existing = stored(db.media(id))?;
            room_for(&existing, kind).map_err(invalid)?;
            let position = existing
                .iter()
                .filter(|m| m.kind == kind)
                .map(|m| m.position + 1)
                .max()
                .unwrap_or(0);
            let media = Media {
                id: (projects.ids)(),
                kind,
                position,
                file,
                url,
                caption,
                added_by: call.user.clone(),
                added_at: call.now,
            };
            stored(db.add_media(id, &media))?;
            ok(record(&media))
        }
        ("DELETE", ["media", media]) => {
            projects.page_editor(call, id).map_err(|e| refused(&e))?;
            match stored(db.remove_media(id, media))? {
                Some(_) => ok(json!({})),
                None => failure(404, "there is no such picture or video"),
            }
        }
        ("POST", ["changes"]) => {
            let asked: WriteChange = body(request)?;
            projects.page_editor(call, id).map_err(|e| refused(&e))?;
            let entry = asked.tidied().map_err(invalid)?;
            if stored(db.changes(id))?.len() >= MAX_CHANGES {
                return Err(invalid(Invalid::ChangelogFull));
            }
            let change = Change {
                id: (projects.ids)(),
                version: entry.version,
                released_on: entry.released_on,
                notes: entry.notes,
                written_by: call.user.clone(),
                written_at: call.now,
                edited_at: call.now,
            };
            stored(db.add_change(id, &change))?;
            ok(record(&change))
        }
        ("PUT", ["changes", change]) => {
            let asked: WriteChange = body(request)?;
            projects.page_editor(call, id).map_err(|e| refused(&e))?;
            let entry = asked.tidied().map_err(invalid)?;
            if stored(db.edit_change(id, change, &entry, call.now))? {
                ok(json!({}))
            } else {
                failure(404, "there is no such changelog entry")
            }
        }
        ("DELETE", ["changes", change]) => {
            projects.page_editor(call, id).map_err(|e| refused(&e))?;
            if stored(db.remove_change(id, change))? {
                ok(json!({}))
            } else {
                failure(404, "there is no such changelog entry")
            }
        }
        _ => failure(404, "there is no such call"),
    })
}
