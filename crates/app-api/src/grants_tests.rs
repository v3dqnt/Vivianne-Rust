use super::*;

#[test]
fn a_taken_over_lock_is_not_deleted_or_saved_through_by_its_old_owner() {
    let home = std::env::temp_dir().join(format!("viv-grants-lock-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let old = Lock::take(&home).unwrap();
    // Another process takes it over (as after the 10 s), writing its own id.
    std::fs::write(&old.path, "someone-else").unwrap();
    assert!(!old.still_held());
    drop(old);
    assert!(home.join("apps").join("grants.lock").exists());
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn approval_needs_the_code_the_app_shows() {
    let mut g = Grants::default();
    let m = Manifest {
        id: "notes".into(),
        name: "Notes".into(),
        version: "1".into(),
        capabilities: vec![],
        icon: None,
    };
    g.hello(&m, None, "t1");
    assert!(g.approve("notes", &[], &[], None).is_err());
    assert!(g.approve("notes", &[], &[], Some("0000-0000")).is_err());
    let code = code_of(&g, "notes");
    assert!(
        g.approve("notes", &[], &[], Some(&code.to_lowercase()))
            .is_ok()
    );
    // Approved already: more folders need no code; switched off, it does again.
    assert!(g.approve("notes", &[], &["/p".into()], None).is_ok());
    g.disable("notes").unwrap();
    assert!(g.approve("notes", &[], &[], None).is_err());
}

#[test]
fn spending_is_counted_per_day_and_capped() {
    let mut g = Grants::default();
    g.apps.insert(
        "a".into(),
        AppGrant {
            name: "A".into(),
            version: "1".into(),
            token_sha256: String::new(),
            status: Status::Approved,
            requested: vec![],
            granted: vec![],
            projects: vec![],
            daily_tokens: Some(100),
            spent_day: 0,
            spent_tokens: 0,
            icon: None,
        },
    );
    g.spend("a", 5, 70);
    assert_eq!(g.tokens_left("a", 5), 30);
    assert_eq!(g.tokens_left("a", 6), 100);
    g.spend("a", 5, 70);
    assert_eq!(g.tokens_left("a", 5), 0);
    g.settle("a", 5, 70, 20);
    assert_eq!(g.tokens_left("a", 5), 10);
    assert_eq!(g.tokens_left("nobody", 5), 0);
}

fn manifest(caps: &[Capability]) -> Manifest {
    Manifest {
        id: "notes".into(),
        name: "Notes".into(),
        version: "1.0".into(),
        capabilities: caps.to_vec(),
        icon: None,
    }
}

#[test]
fn a_new_app_pairs_as_pending_and_only_its_token_works_after() {
    let mut g = Grants::default();
    let m = manifest(&[Capability::AgentSessions]);
    assert_eq!(
        g.hello(&m, None, "t1"),
        HelloOutcome::Paired { token: "t1".into() }
    );
    assert_eq!(g.status("notes"), Some(Status::Pending));
    assert!(!g.apps["notes"].token_sha256.contains("t1"));
    assert_eq!(g.hello(&m, Some("t1"), "t2"), HelloOutcome::Known);
    assert_eq!(g.hello(&m, Some("wrong"), "t2"), HelloOutcome::Refused);
    assert_eq!(g.hello(&m, None, "t2"), HelloOutcome::Refused);
}

#[test]
fn approval_leaves_sensitive_capabilities_out_unless_named() {
    let mut g = Grants::default();
    let m = manifest(&[Capability::AgentSessions, Capability::Network]);
    g.hello(&m, None, "t");
    g.approve(
        "notes",
        &[],
        &["/p".into()],
        Some(&crate::grants::code_of(&g, "notes")),
    )
    .unwrap();
    assert!(g.allows("notes", Capability::AgentSessions));
    assert!(!g.allows("notes", Capability::Network));
    g.approve(
        "notes",
        &[Capability::Network],
        &[],
        Some(&crate::grants::code_of(&g, "notes")),
    )
    .unwrap();
    assert!(g.allows("notes", Capability::Network));
    assert!(g.allows_workspace("notes", "/p"));
    assert!(
        g.approve(
            "notes",
            &[Capability::WriteOutsideProject],
            &[],
            Some(&crate::grants::code_of(&g, "notes"))
        )
        .is_err()
    );
}

#[test]
fn a_wider_manifest_is_never_granted_by_itself() {
    let mut g = Grants::default();
    g.hello(&manifest(&[Capability::AgentSessions]), None, "t");
    g.approve(
        "notes",
        &[],
        &[],
        Some(&crate::grants::code_of(&g, "notes")),
    )
    .unwrap();
    g.hello(
        &manifest(&[Capability::AgentSessions, Capability::Memory]),
        Some("t"),
        "x",
    );
    assert!(g.allows("notes", Capability::AgentSessions));
    assert!(!g.allows("notes", Capability::Memory));
    // A narrower one drops what it no longer declares.
    g.hello(&manifest(&[]), Some("t"), "x");
    assert!(!g.allows("notes", Capability::AgentSessions));
}

#[test]
fn disabled_and_revoked_apps_are_allowed_nothing() {
    let mut g = Grants::default();
    g.hello(&manifest(&[Capability::AgentSessions]), None, "t");
    g.approve(
        "notes",
        &[],
        &["/p".into()],
        Some(&crate::grants::code_of(&g, "notes")),
    )
    .unwrap();
    g.disable("notes").unwrap();
    assert!(!g.allows("notes", Capability::AgentSessions));
    assert!(!g.allows_workspace("notes", "/p"));
    g.revoke("notes").unwrap();
    assert_eq!(g.status("notes"), None);
}

#[test]
fn ids_cannot_name_a_path() {
    assert!(id_ok("my-app.v2"));
    assert!(!id_ok("../x"));
    assert!(!id_ok("A"));
    assert!(!id_ok(""));
    assert!(!id_ok(".hidden"));
}

#[test]
fn grants_round_trip_through_a_folder() {
    let home = std::env::temp_dir().join(format!("viv-app-api-{}", std::process::id()));
    let mut g = Grants::default();
    g.hello(&manifest(&[Capability::Tools]), None, "t");
    g.save(&home).unwrap();
    assert_eq!(Grants::load(&home).unwrap(), g);
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_money_cap_is_a_token_ceiling_no_model_can_cost_more_than_and_never_raises_a_lower_one() {
    let mut g = Grants::default();
    let m = crate::Manifest {
        id: "kit".into(),
        name: "Kit".into(),
        version: "1".into(),
        capabilities: vec![],
        icon: None,
    };
    g.hello(&m, None, "tok");
    g.set_daily_usd("kit", 1.5).unwrap();
    // $1.50 at the worst $75 per million tokens.
    assert_eq!(g.apps["kit"].daily_tokens, Some(20_000));
    g.set_daily_usd("kit", 100.0).unwrap();
    assert_eq!(g.apps["kit"].daily_tokens, Some(20_000));
    assert!(g.set_daily_usd("kit", 0.0).is_err());
    assert!(g.set_daily_usd("kit", f64::NAN).is_err());
    assert!(g.set_daily_usd("nobody", 1.0).is_err());
}
