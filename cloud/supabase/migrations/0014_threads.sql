-- Vivianne shared projects, migration 14. Paste the whole file into the Supabase SQL editor and run it once, after
-- migration 13. It runs as one transaction: if anything fails, nothing is changed.
-- Never edit this file after it has been run. A change goes in a new file (see supabase/README.md).
--
-- Synced conversations (`hub/src/threads.rs`): one row per member and conversation. `title` and `body` are bytes,
-- because a conversation can hold characters Postgres text refuses. They are not encrypted beyond what the database
-- does at rest: whoever runs the database can read them.
--
-- Like every hub table this lives in `private` and is written by the service only: no client can reach it.

begin;

do $$
begin
    if not exists (select 1 from private.schema_migrations where version = 13) then
        raise exception 'apply migration 13 (usage) first';
    end if;
    if exists (select 1 from private.schema_migrations where version = 14) then
        raise exception 'migration 14 (threads) has already been applied';
    end if;
end
$$;

set local search_path = private;

-- tables:begin  (the service's tests create exactly these in a schema of their own)
create table hub_threads (
    member     text collate "C" not null,
    id         text collate "C" not null,
    rev        bigint not null,
    title      bytea not null,
    updated_at bigint not null,
    deleted    boolean not null default false,
    body       bytea not null,
    primary key (member, id)
);
-- tables:end

alter table hub_threads enable row level security;
revoke all on hub_threads from public, anon, authenticated;

insert into private.schema_migrations (version, name) values (14, 'threads');

commit;
