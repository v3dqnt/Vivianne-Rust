//! The Postgres store against a real database. Ignored by default: it needs one, over the network (R7).
//!
//! Set `VIV_HUB_TEST_DATABASE_URL` to a connection string (and `VIV_HUB_DATABASE_CA` to the provider's certificate,
//! PEM, if it has its own authority), then:
//! `cargo test -p vivianne-hub --features postgres postgres -- --ignored`
//!
//! Each store gets a new schema named `viv_test_â€¦`, and only those are dropped afterwards.

use std::cell::RefCell;

use super::*;
use crate::sessions::random_hex;

const MIGRATION: &str = include_str!("../../supabase/migrations/0002_hub.sql");
const PROFILE: &str = include_str!("../../supabase/migrations/0005_profile.sql");
const PAGES: &str = include_str!("../../supabase/migrations/0007_project_pages.sql");
const REVIEWS: &str = include_str!("../../supabase/migrations/0008_project_reviews.sql");
const SHOWCASE: &str = include_str!("../../supabase/migrations/0009_profile_projects.sql");
const FRIENDS: &str = include_str!("../../supabase/migrations/0011_friends.sql");
const THREADS: &str = include_str!("../../supabase/migrations/0014_threads.sql");
const JOBS: &str = include_str!("../../supabase/migrations/0015_jobs.sql");
const MEMORY: &str = include_str!("../../supabase/migrations/0016_memory.sql");
const DEVICES: &str = include_str!("../../supabase/migrations/0017_account_devices.sql");
const USAGE: &str = include_str!("../../supabase/migrations/0013_usage.sql");

/// The part of a migration between its `-- <name>:begin` line and its `-- <name>:end` marker, which it shares with
/// these tests.
fn between(sql: &'static str, name: &str) -> &'static str {
    let (_, after) = sql
        .split_once(&format!("-- {name}:begin"))
        .expect("start marker");
    let (_, from_next_line) = after.split_once('\n').expect("a line");
    let (part, _) = from_next_line
        .split_once(&format!("-- {name}:end"))
        .expect("end marker");
    part
}

/// The migration's table definitions.
fn tables() -> &'static str {
    between(MIGRATION, "tables")
}

fn connect(schema: &str) -> Postgres {
    let address = std::env::var("VIV_HUB_TEST_DATABASE_URL")
        .expect("set VIV_HUB_TEST_DATABASE_URL to run these");
    let certificate = std::env::var("VIV_HUB_DATABASE_CA").ok();
    Postgres::new(&address, schema, certificate.as_deref()).expect("configured")
}

fn batch(db: &Postgres, sql: &str) -> Stored<()> {
    db.with(async |c| {
        c.batch_execute(sql)
            .await
            .map_err(|e| unavailable(format!("{e:?}")))
    })
}

/// The schemas this run made, dropped when it ends, also when it fails.
#[derive(Default)]
struct Schemas(RefCell<Vec<String>>);

impl Schemas {
    fn fresh(&self) -> Postgres {
        let schema = format!("viv_test_{}", random_hex(8).expect("random"));
        let db = connect(&schema);
        batch(&db, &format!("CREATE SCHEMA {schema}")).expect("schema");
        self.0.borrow_mut().push(schema);
        batch(&db, tables()).expect("tables");
        batch(&db, between(PROFILE, "columns")).expect("profile columns");
        batch(&db, between(PAGES, "tables")).expect("page tables");
        batch(&db, between(REVIEWS, "tables")).expect("review tables");
        batch(&db, between(SHOWCASE, "tables")).expect("profile project tables");
        batch(&db, between(FRIENDS, "tables")).expect("friend tables");
        batch(&db, between(THREADS, "tables")).expect("thread tables");
        batch(&db, between(USAGE, "tables")).expect("usage table");
        batch(&db, between(JOBS, "tables")).expect("job tables");
        batch(&db, between(MEMORY, "tables")).expect("memory table");
        batch(&db, between(DEVICES, "tables")).expect("device tables");
        db
    }
}

impl Drop for Schemas {
    fn drop(&mut self) {
        let db = connect("public");
        for schema in self.0.borrow().iter() {
            if batch(&db, &format!("DROP SCHEMA {schema} CASCADE")).is_err() {
                eprintln!("left behind: drop schema {schema} cascade");
            }
        }
    }
}

#[test]
fn the_migration_has_the_tables_between_its_markers() {
    for table in [
        "projects",
        "members",
        "joins",
        "transfers",
        "blocks",
        "keys",
        "audit",
        "sessions",
        "people",
    ] {
        assert!(
            tables().contains(&format!("create table hub_{table} (")),
            "{table}"
        );
        assert!(
            tables().contains(&format!(
                "alter table hub_{table} enable row level security;"
            )),
            "{table} is closed"
        );
    }
}

#[test]
fn no_two_migrations_make_the_same_table() {
    let mut seen = std::collections::HashSet::new();
    for sql in [
        MIGRATION, PAGES, REVIEWS, SHOWCASE, FRIENDS, USAGE, THREADS, JOBS, MEMORY, DEVICES,
    ] {
        for name in sql.split("\ncreate table ").skip(1) {
            let name = name.split([' ', '(']).next().expect("a name");
            assert!(seen.insert(name), "{name} is there twice");
        }
    }
}

#[test]
fn a_password_is_not_repeated_when_the_string_is_wrong() {
    let refused =
        Postgres::new("host=db password=hunter2 nonsense", "private", None).expect_err("refused");
    assert!(!refused.contains("hunter2"), "{refused}");
    assert!(Postgres::new("host=db", "private; drop", None).is_err());
}

#[test]
#[ignore = "needs a Postgres database"]
fn postgres_passes_the_same_scenarios_as_the_memory_store() {
    let schemas = Schemas::default();
    vivianne_projects::scenarios::all(|| schemas.fresh());
}

#[test]
#[ignore = "needs a Postgres database"]
fn a_memory_behaves_as_on_sqlite() {
    let schemas = Schemas::default();
    crate::memory_tests::all(|| schemas.fresh());
}

#[test]
#[ignore = "needs a Postgres database"]
fn jobs_behave_as_on_sqlite() {
    let schemas = Schemas::default();
    crate::jobs_tests::all(|| schemas.fresh());
}

#[test]
#[ignore = "needs a Postgres database"]
fn usage_at_capacity_allows_replacement_and_rolls_back_over_limit_reports() {
    use crate::usage::{MOST_KEPT, Row, Usage};
    let schemas = Schemas::default();
    let db = schemas.fresh();
    batch(
        &db,
        &format!(
            "INSERT INTO hub_usage SELECT 'ada', 'pc', '2026-12-23', 'model-' || n,
             1, 10, 0, 0, 0, 0, false FROM generate_series(1, {MOST_KEPT}) n"
        ),
    )
    .expect("at capacity");
    let user = "ada".into();
    let row = |model: &str, input| Row {
        day: "2026-12-23".into(),
        model: model.into(),
        input,
        ..Row::default()
    };
    assert!(
        db.put_usage(&user, "pc", &[row("model-1", 20)])
            .expect("replacement")
    );
    assert!(
        !db.put_usage(&user, "pc", &[row("model-1", 30), row("new", 30)])
            .expect("rejected")
    );
    let rows = db.usage_of(&user).expect("kept");
    assert_eq!(rows.len() as u64, MOST_KEPT);
    assert_eq!(
        rows.iter()
            .find(|row| row.model == "model-1")
            .expect("replaced")
            .input,
        20
    );
}

#[test]
#[ignore = "needs a Postgres database"]
fn cloud_machines_behave_as_on_sqlite() {
    let schemas = Schemas::default();
    crate::cloud_tests::all(|| schemas.fresh());
}

#[test]
#[ignore = "needs a Postgres database"]
fn tokens_names_and_the_audit_log_behave_as_on_sqlite() {
    let schemas = Schemas::default();
    let db = schemas.fresh();
    let ann = UserId::from("ann");
    let token = db.issue_token(&ann, 100, 50).expect("issued");
    assert_eq!(db.user_of(&token, 149), Ok(Some(ann.clone())));
    assert_eq!(db.user_of(&token, 150), Ok(None), "expired");
    db.revoke_token(&token).expect("revoked");
    assert_eq!(db.user_of(&token, 101), Ok(None));
    db.set_name(&ann, "Ann").expect("kept");
    db.set_name(&ann, "two\nlines").expect("ignored");
    assert_eq!(db.name_of(&ann), Ok(Some("Ann".to_owned())));
    batch(
        &db,
        "INSERT INTO hub_audit (project, data) VALUES ('p', '{}')",
    )
    .expect("appended");
    for sql in [
        "UPDATE hub_audit SET data = 'x'",
        "DELETE FROM hub_audit",
        "TRUNCATE hub_audit",
    ] {
        assert!(batch(&db, sql).is_err(), "{sql}");
    }
}

#[test]
#[ignore = "needs a Postgres database"]
fn a_persons_page_is_kept_and_a_sign_in_does_not_put_their_name_back() {
    use crate::people::{Patch, People as _};
    let schemas = Schemas::default();
    let db = schemas.fresh();
    let ann = UserId::from("ann");
    db.set_name(&ann, "Ann Github").expect("first sign-in");
    let mine = Patch {
        name: Some("Ann".into()),
        bio: Some("Writes Rust.".into()),
        ..Patch::default()
    };
    db.save_person(&ann, &mine, 5).expect("saved");
    db.set_name(&ann, "Ann Github").expect("second sign-in");
    let person = db.person_of(&ann).expect("read").expect("there");
    assert_eq!(
        (person.name.as_deref(), person.bio.as_str()),
        (Some("Ann"), "Writes Rust.")
    );
    db.save_person(
        &ann,
        &Patch {
            name: None,
            bio: Some(String::new()),
            ..Patch::default()
        },
        6,
    )
    .expect("cleared");
    assert_eq!(
        db.person_of(&ann)
            .expect("read")
            .expect("there")
            .name
            .as_deref(),
        Some("Ann")
    );
    assert_eq!(db.person_of(&"nobody".into()), Ok(None));
}
