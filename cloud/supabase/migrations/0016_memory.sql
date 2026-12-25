-- Vivianne shared projects, migration 16. Paste the whole file into the Supabase SQL editor and run it once, after
-- migration 15. It runs as one transaction: if anything fails, nothing is changed.
-- Never edit this file after it has been run. A change goes in a new file (see supabase/README.md).
--
-- A person's memory (`hub/src/memory.rs`): one row per member and part (`life` for the bot, `code` for the coding
-- agents). `body` is the memory's own compressed file, which only the service writes and opens. It is not encrypted
-- beyond what the database does at rest: the service has to search it, so whoever runs the database can read it.
--
-- Like every hub table this lives in `private` and is written by the service only: no client can reach it.

begin;

do $$
begin
    if not exists (select 1 from private.schema_migrations where version = 15) then
        raise exception 'apply migration 15 (jobs) first';
    end if;
    if exists (select 1 from private.schema_migrations where version = 16) then
        raise exception 'migration 16 (memory) has already been applied';
    end if;
end
$$;

set local search_path = private;

-- tables:begin  (the service's tests create exactly these in a schema of their own)
create table hub_memories (
    member     text collate "C" not null,
    part       text collate "C" not null check (part in ('life', 'code')),
    rev        bigint not null,
    updated_at bigint not null,
    body       bytea not null,
    primary key (member, part)
);
-- tables:end

-- Already compressed: trying again would only cost time.
alter table hub_memories alter column body set storage external;

alter table hub_memories enable row level security;
revoke all on hub_memories from public, anon, authenticated;

insert into private.schema_migrations (version, name) values (16, 'memory');

commit;
