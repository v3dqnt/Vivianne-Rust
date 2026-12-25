-- Vivianne shared projects, migration 17. Paste the whole file into the Supabase SQL editor and run it once, after
-- migration 16. It runs as one transaction: if anything fails, nothing is changed.
-- Never edit this file after it has been run. A change goes in a new file (see supabase/README.md).
--
-- What an account needs so that its devices work together without a code (`hub/src/{devices,keys,cloud,apps}.rs`):
--   hub_devices   the public half of each phone's signing key, so a computer can check who sent it work
--   hub_account_keys      a provider key the person typed once, sealed by the service with a key of its own (HUB_KEYS_SECRET)
--   hub_use       how much of a shared service a person used on a day
--   hub_machines  the cloud machine that works for a person now, and the hash of the token it calls with
--
-- Like every hub table these live in `private` and are written by the service only: no client can reach them.

begin;

do $$
begin
    if not exists (select 1 from private.schema_migrations where version = 16) then
        raise exception 'apply migration 16 (memory) first';
    end if;
    if exists (select 1 from private.schema_migrations where version = 17) then
        raise exception 'migration 17 (account devices) has already been applied';
    end if;
end
$$;

set local search_path = private;

-- tables:begin  (the service's tests create exactly these in a schema of their own)
create table hub_devices (
    member     text collate "C" not null,
    id         text collate "C" not null,
    name       text not null,
    sign_key   text not null,
    gone       bigint not null,
    created_at bigint not null,
    primary key (member, id)
);
create table hub_account_keys (
    member     text collate "C" not null,
    name       text collate "C" not null,
    rev        bigint not null,
    updated_at bigint not null,
    deleted    bigint not null,
    body       bytea not null,
    primary key (member, name)
);
create table hub_use (
    member text collate "C" not null,
    what   text collate "C" not null,
    day    bigint not null,
    used   bigint not null,
    primary key (member, what, day)
);
create table hub_machines (
    member      text collate "C" primary key,
    id          text not null,
    box         text not null,
    token       bytea not null,
    state       text not null,
    why         text not null,
    started_at  bigint not null,
    awake_until bigint not null,
    lock_until  bigint not null
);
create index hub_machines_token on hub_machines (token);
-- tables:end

alter table hub_devices enable row level security;
alter table hub_account_keys enable row level security;
alter table hub_use enable row level security;
alter table hub_machines enable row level security;
revoke all on hub_devices, hub_account_keys, hub_use, hub_machines from public, anon, authenticated;

insert into private.schema_migrations (version, name) values (17, 'account_devices');

commit;
