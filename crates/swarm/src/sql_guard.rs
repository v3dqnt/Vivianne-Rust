//! Guards on migration 0003. They do not prove the SQL works (that needs a database); they stop it drifting from the
//! role table and from the rules it must keep.

use vivianne_projects::model::Policy;
use vivianne_projects::permission::{Permission, Role, grants};

const SQL: &str = include_str!("../../../cloud/supabase/migrations/0003_swarm.sql");

/// The lowest role that holds `permission`, as the SQL's rank (viewer is 1).
fn rank_needed(permission: Permission) -> usize {
    let policy = Policy::default();
    Role::ALL
        .iter()
        .position(|r| grants(*r, permission, &policy))
        .map_or(6, |at| at + 1)
}

#[test]
fn the_sql_role_table_matches_the_rust_one() {
    for (word, permission) in [
        ("view", Permission::ViewContent),
        ("join", Permission::JoinTeam),
        ("retract", Permission::RetractMemory),
        ("brief", Permission::EditBrief),
    ] {
        let line = format!("when '{word}' then {}", rank_needed(permission));
        assert!(SQL.contains(&line), "the SQL does not say `{line}`");
    }
}

#[test]
fn it_never_touches_realtimes_own_row_security() {
    // The file's own comments say not to do it; only the statements count.
    let code: Vec<&str> = SQL
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect();
    let lower = code.join(" ").to_lowercase();
    assert!(!lower.contains("alter table realtime.messages"));
    assert!(lower.contains("create policy swarm_channel_read on realtime.messages"));
    assert!(lower.contains("create policy swarm_channel_send on realtime.messages"));
}

#[test]
fn every_function_a_client_can_reach_is_closed_to_the_public_first() {
    let names: Vec<&str> = SQL
        .lines()
        .filter_map(|l| l.strip_prefix("create function public."))
        .filter_map(|l| l.split('(').next())
        .collect();
    assert!(names.len() >= 10, "{names:?}");
    for name in names {
        let revoke = format!("revoke execute on function public.{name}(");
        let grant = format!("grant execute on function public.{name}(");
        assert!(
            SQL.contains(&revoke),
            "{name} is never revoked from the public"
        );
        assert!(SQL.contains(&grant), "{name} is never granted to anyone");
    }
}

#[test]
fn only_the_service_role_can_say_main_moved() {
    assert!(SQL.contains("revoke execute on function public.swarm_main_moved(text, text, int, text, text[]) from public, anon, authenticated;"));
    assert!(SQL.contains("grant execute on function public.swarm_main_moved(text, text, int, text, text[]) to service_role;"));
    assert!(!SQL.contains("'main_moved', 'removed'"));
    // The send policy lists what a client may broadcast, and the server-only kinds are not among them.
    let send = SQL.split("swarm_channel_send").nth(1).unwrap_or_default();
    assert!(send.contains("in ('ask', 'answer', 'note', 'handoff')"));
    assert!(!send.contains("main_moved") && !send.contains("'removed'"));
}

#[test]
fn every_new_table_is_closed_and_the_note_table_is_append_only() {
    for table in [
        "swarm_settings",
        "swarm_claims",
        "swarm_memory",
        "swarm_brief",
        "swarm_events",
    ] {
        assert!(
            SQL.contains(&format!("alter table {table} enable row level security;")),
            "{table}"
        );
    }
    assert!(
        SQL.contains("create trigger swarm_memory_rows before update or delete on swarm_memory")
    );
    assert!(SQL.contains("create trigger swarm_memory_all before truncate on swarm_memory"));
    assert!(
        SQL.contains(
            "revoke all on all tables in schema private from public, anon, authenticated;"
        )
    );
}

#[test]
fn it_waits_for_migration_two_and_refuses_to_run_twice() {
    assert!(SQL.contains("apply migration 2 (shared projects) first"));
    assert!(SQL.contains("migration 3 (shared agents) has already been applied"));
    assert!(SQL.contains(
        "insert into private.schema_migrations (version, name) values (3, 'shared agents');"
    ));
}
