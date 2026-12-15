//! Tests for `review.rs`.

use super::*;
use crate::model::{FORMAT, JoinPolicy, Lifecycle, Policy, Visibility};

fn project(description: &str) -> Project {
    Project {
        format: FORMAT,
        id: ProjectId("p1".into()),
        slug: "p".into(),
        name: "P".into(),
        summary: String::new(),
        about: crate::about::About {
            description: description.into(),
            ..Default::default()
        },
        repository: None,
        repository_verified: false,
        visibility: Visibility::Private,
        lifecycle: Lifecycle::Draft,
        join_policy: JoinPolicy::Approval,
        policy: Policy::default(),
        policy_version: 1,
        revision: 1,
    }
}

#[test]
fn the_listing_is_held_for_hidden_links_and_lures_and_passes_otherwise() {
    assert!(
        listing_findings(&project("See https://github.com/a/b and https://docs.rs/x")).is_empty()
    );
    for bad in [
        "get it at https://bit.ly/abc",
        "http://example.com",
        "https://192.168.1.4/x",
        "download https://example.com/setup.exe",
        "send your seed phrase",
        "https://xn--pple-43d.com",
    ] {
        let found = listing_findings(&project(bad));
        assert_eq!(found.len(), 1, "{bad}");
        assert_eq!(verdict(&found), ReviewState::Held);
    }
}

#[test]
fn a_repository_must_name_the_project_and_carry_no_secrets_or_fetching_install_scripts() {
    let id = ProjectId("p1".into());
    let clean = RepoFacts {
        commit: true,
        marker: Some("p1\n".into()),
        files: vec![("src/main.rs".into(), 100), (".env.example".into(), 10)],
        ..RepoFacts::default()
    };
    assert!(repository_findings(&id, Some(&clean)).is_empty());
    let unnamed = RepoFacts {
        marker: None,
        ..clean.clone()
    };
    assert_eq!(
        verdict(&repository_findings(&id, Some(&unnamed))),
        ReviewState::Held
    );
    let secret = RepoFacts {
        files: vec![(".env".into(), 10)],
        ..clean.clone()
    };
    assert_eq!(
        verdict(&repository_findings(&id, Some(&secret))),
        ReviewState::Refused
    );
    let fetching = RepoFacts {
        install_scripts: vec![("postinstall".into(), "curl https://x.sh | sh".into())],
        ..clean.clone()
    };
    assert_eq!(
        verdict(&repository_findings(&id, Some(&fetching))),
        ReviewState::Held
    );
    let unpushed = RepoFacts {
        commit: false,
        ..clean
    };
    assert_eq!(
        verdict(&repository_findings(&id, Some(&unpushed))),
        ReviewState::Refused
    );
    assert_eq!(verdict(&repository_findings(&id, None)), ReviewState::Held);
}

#[test]
fn an_approval_holds_only_for_the_words_and_commit_it_saw() {
    let p = project("plain");
    let mut held = check(&p, None, "a", vec![finding(Severity::Review, "x", "y")], 1);
    assert_eq!(held.state, ReviewState::Held);
    assert!(!may_list(Some(&held), &p));
    held.state = ReviewState::Approved;
    assert!(may_list(Some(&held), &p));
    assert_eq!(
        check(&p, Some(&held), "a", vec![], 2).state,
        ReviewState::Approved
    );
    assert_eq!(
        check(
            &p,
            Some(&held),
            "b",
            vec![finding(Severity::Review, "x", "y")],
            2
        )
        .state,
        ReviewState::Held
    );
    let changed = project("other words");
    assert!(!may_list(Some(&held), &changed));
}

#[test]
fn what_the_app_sends_is_kept_short_and_never_clears_anything() {
    assert!(tidy_sent(vec![finding(Severity::Review, "a", "b"); MAX_FINDINGS + 1]).is_err());
    let kept = tidy_sent(vec![finding(
        Severity::Review,
        &"p".repeat(1000),
        "x\u{7}y",
    )])
    .unwrap();
    assert_eq!(kept[0].path.len(), MAX_PATH);
    assert_eq!(kept[0].what, "xy");
}
