//! The two project-page calls that wait on the network: `GET /v1/projects/{id}/page` (which reads the repository's
//! releases, and its contributors when those last read are stale) and `POST /v1/projects/{id}/page/upload` (an upload
//! address from the file storage). Storage work runs on a blocking thread; the network waits run here.

use std::sync::Arc;

use serde_json::json;
use vivianne_projects::model::ProjectId;
use vivianne_projects::page::{MediaKind, MediaRequest, media_path};
use vivianne_projects::service::{Call, Projects};

use crate::answer::Incoming;
use crate::api::{Response, failure, record, refused};
use crate::backend::Backend;
use crate::page_api;
use crate::pictures::MEDIA_BUCKET;
use crate::sessions::random_hex;
use crate::signin::SignIns;

/// How long contributors read from GitHub are shown before they are read again.
const CONTRIBUTORS_FRESH_MS: u64 = 6 * 60 * 60 * 1000;

enum Which {
    Read,
    Upload,
}

fn which(request: &Incoming) -> Option<(ProjectId, Which)> {
    let segments: Vec<&str> = request.path.split('/').filter(|s| !s.is_empty()).collect();
    match (request.method.as_str(), segments.as_slice()) {
        ("GET", ["v1", "projects", id, "page"]) => Some((ProjectId((*id).to_owned()), Which::Read)),
        ("POST", ["v1", "projects", id, "page", "upload"]) => {
            Some((ProjectId((*id).to_owned()), Which::Upload))
        }
        _ => None,
    }
}

/// Runs `work` with the caller's [`Call`] and the project rules on a thread that may block.
pub(crate) async fn blocking<B: Backend + 'static, T: Send + 'static>(
    db: &Arc<B>,
    now: u64,
    request: &Incoming,
    work: impl FnOnce(&Projects<'_, B>, &Call) -> Result<T, Response> + Send + 'static,
) -> Result<T, Response> {
    let token = request
        .authorization
        .as_deref()
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::to_owned);
    let db = Arc::clone(db);
    tokio::task::spawn_blocking(move || {
        let user = match token.map(|t| db.user_of(&t, now)) {
            Some(Ok(Some(user))) => user,
            Some(Err(e)) => return Err(refused(&e.into())),
            None | Some(Ok(None)) => return Err(failure(401, "sign in first")),
        };
        let correlation = random_hex(8).map_err(|e| refused(&e.into()))?;
        let call = Call {
            user,
            now,
            correlation,
        };
        let ids = || random_hex(16).unwrap_or_default();
        let projects = Projects {
            store: &*db,
            ids: &ids,
        };
        work(&projects, &call)
    })
    .await
    .unwrap_or_else(|_| Err(failure(500, "the request could not be handled")))
}

pub(crate) async fn answer<B: Backend + 'static>(
    db: &Arc<B>,
    sign_ins: &SignIns,
    now: u64,
    request: &Incoming,
) -> Option<Response> {
    let (id, which) = which(request)?;
    Some(
        match which {
            Which::Read => read(db, sign_ins, now, request, id).await,
            Which::Upload => upload(db, sign_ins, now, request, id).await,
        }
        .unwrap_or_else(|refusal| refusal),
    )
}

async fn read<B: Backend + 'static>(
    db: &Arc<B>,
    sign_ins: &SignIns,
    now: u64,
    request: &Incoming,
    id: ProjectId,
) -> Result<Response, Response> {
    let at = id.clone();
    let (mut page, repository, read_at) = blocking(db, now, request, move |projects, call| {
        page_api::read(projects, call, &at)
    })
    .await?;
    if let Some(uploads) = sign_ins.uploads() {
        page.storage = uploads.public_base(MEDIA_BUCKET);
    }
    if let (Some(repo), Some(github)) = (repository.as_deref(), sign_ins.github()) {
        let stale = read_at.is_none_or(|at| now.saturating_sub(at) > CONTRIBUTORS_FRESH_MS);
        let (contributors, releases) = if stale {
            tokio::join!(github.contributors(repo), github.releases(repo))
        } else {
            (Err(String::new()), github.releases(repo).await)
        };
        match contributors {
            Ok(list) => {
                let (db, keep, at) = (Arc::clone(db), list.clone(), id.clone());
                // Keeping them is a courtesy to the next reader: a failure here still shows what was read.
                let _ = tokio::task::spawn_blocking(move || db.save_contributors(&at, &keep, now))
                    .await;
                page.contributors = list;
            }
            Err(why) if !why.is_empty() => eprintln!("viv-hub: github contributors: {why}"),
            Err(_) => {}
        }
        match releases {
            Ok(list) => page.releases = list,
            Err(why) => eprintln!("viv-hub: github releases: {why}"),
        }
    }
    Ok(Response {
        status: 200,
        body: record(&page),
    })
}

async fn upload<B: Backend + 'static>(
    db: &Arc<B>,
    sign_ins: &SignIns,
    now: u64,
    request: &Incoming,
    id: ProjectId,
) -> Result<Response, Response> {
    let Some(uploads) = sign_ins.uploads() else {
        return Err(failure(404, "this service keeps no pictures"));
    };
    let asked: MediaRequest = serde_json::from_slice(&request.body)
        .map_err(|_| failure(400, "say which picture, and its kind of file"))?;
    let Some(kind @ (MediaKind::Icon | MediaKind::Screenshot)) = MediaKind::parse(&asked.kind)
    else {
        return Err(failure(400, "an upload is an icon or a screenshot"));
    };
    let path = media_path(&id, kind, &asked.ext, now)
        .ok_or_else(|| failure(400, "a picture is a png, jpg, webp or gif file"))?;
    let at = id.clone();
    blocking(db, now, request, move |projects, call| {
        projects
            .page_editor(call, &at)
            .map(|_| ())
            .map_err(|e| refused(&e))
    })
    .await?;
    match uploads.ticket_in(MEDIA_BUCKET, &path).await {
        Ok(ticket) => Ok(Response {
            status: 200,
            body: record(&ticket),
        }),
        Err(why) => {
            eprintln!("viv-hub: project picture upload: {why}");
            Ok(Response {
                status: 503,
                body: json!({ "error": "a place for the picture could not be made" }),
            })
        }
    }
}
