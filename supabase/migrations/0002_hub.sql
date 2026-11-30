-- Vivianne shared projects, migration 2. Paste the whole file into the Supabase SQL editor and run it once.
-- It runs as one transaction: if anything fails, nothing is changed.
-- Never edit this file after it has been run. A change goes in a new file (see supabase/README.md).
--
-- These tables are the service's own (`crates/hub`). They live in `private`, which no API client reaches; the
-- service connects with the database's connection string and is the only reader and writer.

begin;

do $$
begin
    if exists (select 1 from private.schema_migrations where version = 2) then
        raise exception 'migration 2 (shared projects) has already been applied';
    end if;
end
$$;

set local search_path = private;

-- tables:begin  (the service's tests create exactly these in a schema of their own)
-- Ids and names are compared byte by byte, so pages come out in the same order everywhere.
create table hub_projects (
    id       text collate "C" primary key,
    slug     text collate "C" not null unique,
    listed   boolean not null,
    revision bigint not null,
    category text not null,
    search   text not null,
    data     text not null
);
create table hub_members (
    project  text collate "C" not null,
    member   text collate "C" not null,
    removed  boolean not null,
    revision bigint not null,
    data     text not null,
    primary key (project, member)
);
create index hub_members_by on hub_members (member, removed, project);
create table hub_joins (
    id         text collate "C" primary key,
    project    text collate "C" not null,
    member     text collate "C" not null,
    pending    boolean not null,
    created_at bigint not null,
    expires_at bigint not null,
    revision   bigint not null,
    data       text not null
);
create index hub_joins_of on hub_joins (project, member);
create index hub_joins_pending on hub_joins (project, pending, created_at, id);
create index hub_joins_by on hub_joins (member, pending, created_at, id);
create table hub_transfers (
    project text collate "C" primary key,
    data    text not null
);
create table hub_blocks (
    project text collate "C" not null,
    member  text collate "C" not null,
    primary key (project, member)
);
create table hub_keys (
    member   text collate "C" not null,
    key      text collate "C" not null,
    resource text not null,
    primary key (member, key)
);
create table hub_audit (
    seq     bigint generated always as identity primary key,
    project text collate "C" not null,
    data    text not null
);
create index hub_audit_of on hub_audit (project, seq);
create function hub_audit_append_only() returns trigger language plpgsql as $f$
begin
    raise exception 'audit is append-only';
end
$f$;
create trigger hub_audit_rows before update or delete on hub_audit
    for each row execute function hub_audit_append_only();
create trigger hub_audit_all before truncate on hub_audit
    for each statement execute function hub_audit_append_only();
-- Only a token's SHA-256 is kept, so a copy of this table signs nobody in.
create table hub_sessions (
    hash       bytea primary key,
    member     text collate "C" not null,
    expires_at bigint not null
);
create index hub_sessions_of on hub_sessions (member);
create table hub_people (
    member text collate "C" primary key,
    name   text not null
);
-- Closed to everyone but the owner: row level security on, and no policy.
alter table hub_projects enable row level security;
alter table hub_members enable row level security;
alter table hub_joins enable row level security;
alter table hub_transfers enable row level security;
alter table hub_blocks enable row level security;
alter table hub_keys enable row level security;
alter table hub_audit enable row level security;
alter table hub_sessions enable row level security;
alter table hub_people enable row level security;
-- tables:end

revoke all on all tables in schema private from public, anon, authenticated;
revoke execute on function private.hub_audit_append_only() from public, anon, authenticated;

insert into private.schema_migrations (version, name) values (2, 'shared projects');

commit;
