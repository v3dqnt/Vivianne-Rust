//! The scenarios about a project's repository, part of [`super::all`].

use super::{add, call, project, service};
use crate::about::{About, searchable};
use crate::model::{FORMAT, Invalid, Lifecycle, Visibility};
use crate::permission::{Denied, Role};
use crate::service::Error;
use crate::store::{Store, StoreError, Write};

pub(super) fn only_the_owner_links_a_repository<S: Store>(store: &S) {
    let id = project(store, Visibility::Public);
    add(store, &id, "ada", Role::Admin);
    let projects = service(store);
    let now = |user| projects.view(&call(user), &id).expect("seen");
    let revision = now("owner").revision;
    assert_eq!(
        projects.set_repository(&call("ada"), &id, revision, Some("acme/charts")),
        Err(Error::Denied(Denied::Role))
    );
    assert_eq!(
        projects.set_repository(&call("owner"), &id, revision, Some("nonsense")),
        Err(Error::Invalid(Invalid::Repository))
    );
    let linked = projects
        .set_repository(
            &call("owner"),
            &id,
            revision,
            Some("https://github.com/acme/charts.git"),
        )
        .expect("linked");
    assert_eq!(linked.repository.as_deref(), Some("acme/charts"));
    assert_eq!((linked.revision, linked.format), (revision + 1, FORMAT));
    assert!(!searchable(&linked).contains("acme"));
    assert_eq!(
        projects.set_repository(&call("owner"), &id, revision, None),
        Err(Error::Store(StoreError::Conflict))
    );
    let log = projects.audit_log(&call("owner"), &id).expect("read");
    assert!(log.iter().any(|e| e.action == "project.repository"));
    assert_eq!(
        projects
            .set_repository(&call("owner"), &id, linked.revision, None)
            .map(|p| p.repository),
        Ok(None)
    );
}

pub(super) fn an_archived_project_keeps_its_repository<S: Store>(store: &S) {
    let id = project(store, Visibility::Private);
    let projects = service(store);
    let archived = projects
        .set_lifecycle(&call("owner"), &id, Lifecycle::Archived)
        .expect("archived");
    assert_eq!(
        projects.set_repository(&call("owner"), &id, archived.revision, Some("acme/charts")),
        Err(Error::Denied(Denied::Lifecycle))
    );
}

pub(super) fn a_newer_record_is_not_rewritten<S: Store>(store: &S) {
    let id = project(store, Visibility::Public);
    let projects = service(store);
    let mut newer = store.project(&id).expect("readable").expect("exists");
    newer.format = FORMAT + 1;
    newer.revision += 1;
    store
        .commit(vec![], vec![Write::Project(newer.clone())], vec![])
        .expect("written");
    let (owner, revision) = (call("owner"), newer.revision);
    let refused = [
        projects.edit_listing(&owner, &id, revision, "n".to_owned(), "", About::default()),
        projects.set_visibility(&owner, &id, Visibility::Private),
        projects.set_lifecycle(&owner, &id, Lifecycle::Archived),
        projects.set_repository(&owner, &id, revision, Some("acme/charts")),
    ];
    for done in refused {
        assert_eq!(done, Err(Error::Newer));
    }
    assert_eq!(store.project(&id), Ok(Some(newer)));
}
