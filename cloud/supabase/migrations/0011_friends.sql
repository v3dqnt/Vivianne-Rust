-- Vivianne shared projects, migration 11. Paste the whole file into the Supabase SQL editor and run it once, after
-- migration 10. It runs as one transaction: if anything fails, nothing is changed.
-- Never edit this file after it has been run. A change goes in a new file (see supabase/README.md).
--
-- Friends (`crates/hub/src/friends.rs`): one person asks, the other accepts. One row per pair, whoever asked: the
-- unique index on the pair in either order keeps a second row from being made the other way round. Declining,
-- withdrawing and unfriending all delete the row.
--
-- Like every hub table this lives in `private` and is written by the service only: no client can reach it.

begin;

do $$
begin
    if not exists (select 1 from private.schema_migrations where version = 10) then
        raise exception 'apply migration 10 (swarm hardening) first';
    end if;
    if exists (select 1 from private.schema_migrations where version = 11) then
        raise exception 'migration 11 (friends) has already been applied';
    end if;
end
$$;

set local search_path = private;

-- tables:begin  (the service's tests create exactly these in a schema of their own)
create table hub_friends (
    asker    text collate "C" not null,
    answerer text collate "C" not null,
    friends  boolean not null default false,
    at       bigint not null,
    primary key (asker, answerer),
    check (asker <> answerer)
);
create unique index hub_friends_pair on hub_friends (least(asker, answerer), greatest(asker, answerer));
create index hub_friends_answerer on hub_friends (answerer);
-- tables:end

alter table hub_friends enable row level security;
revoke all on hub_friends from public, anon, authenticated;

insert into private.schema_migrations (version, name) values (11, 'friends');

commit;
