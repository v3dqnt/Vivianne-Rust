-- Vivianne shared projects, migration 13. Paste the whole file into the Supabase SQL editor and run it once, after
-- migration 12. It runs as one transaction: if anything fails, nothing is changed.
-- Never edit this file after it has been run. A change goes in a new file (see supabase/README.md).
--
-- Reported usage (`hub/src/usage.rs`): one row per member, device, day and model. A device reports it, so it is for
-- looking at and never for billing.
--
-- Like every hub table this lives in `private` and is written by the service only: no client can reach it.

begin;

do $$
begin
    if not exists (select 1 from private.schema_migrations where version = 12) then
        raise exception 'apply migration 12 (threads) first';
    end if;
    if exists (select 1 from private.schema_migrations where version = 13) then
        raise exception 'migration 13 (usage) has already been applied';
    end if;
end
$$;

set local search_path = private;

-- tables:begin  (the service's tests create exactly these in a schema of their own)
create table hub_usage (
    member       text collate "C" not null,
    device       text collate "C" not null,
    day          text collate "C" not null,
    model        text collate "C" not null,
    requests     bigint not null,
    input        bigint not null,
    output       bigint not null,
    cache_read   bigint not null,
    cache_write  bigint not null,
    cost_micros  bigint not null,
    cost_partial boolean not null,
    primary key (member, device, day, model)
);
-- tables:end

alter table hub_usage enable row level security;
revoke all on hub_usage from public, anon, authenticated;

insert into private.schema_migrations (version, name) values (13, 'usage');

commit;
