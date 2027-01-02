-- Vivianne shared projects, migration 9. Paste the whole file into the Supabase SQL editor and run it once.
-- It runs as one transaction: if anything fails, nothing is changed.
-- Never edit this file after it has been run. A change goes in a new file (see supabase/README.md).
--
-- A profile address (a handle) for each person, and the projects the app syncs from their own computer. Every
-- project arrives private; the person switches on the ones visitors see. Only a name, a description the person
-- wrote, a language and a GitHub link are kept: never a folder path. Additive only. Run it AFTER migration 8 and
-- BEFORE the service that reads these columns is deployed.

begin;

do $$
begin
    if not exists (select 1 from private.schema_migrations where version = 8) then
        raise exception 'apply migration 8 (project reviews) first';
    end if;
    if exists (select 1 from private.schema_migrations where version = 9) then
        raise exception 'migration 9 (profile projects) has already been applied';
    end if;
end
$$;

set local search_path = private;

-- tables:begin  (the service's tests add exactly these to the tables they create)
alter table hub_people add column if not exists handle text collate "C"
    check (handle ~ '^[a-z0-9]([a-z0-9-]{1,28})[a-z0-9]$');
alter table hub_people add column if not exists hidden_from_search boolean not null default false;
create unique index if not exists hub_people_handle on hub_people (handle);

create table hub_profile_projects (
    member      text collate "C" not null,
    id          text collate "C" not null check (id ~ '^[A-Za-z0-9-]{1,40}$'),
    name        text not null check (char_length(name) between 1 and 80),
    description text not null default '' check (char_length(description) <= 300),
    language    text check (char_length(language) <= 30),
    github      text check (char_length(github) <= 220 and github like 'https://github.com/%'),
    shown       boolean not null default false,
    updated_at  bigint not null,
    primary key (member, id)
);
create index hub_profile_projects_shown on hub_profile_projects (member) where shown;
-- Closed to everyone but the owner: row level security on, and no policy.
alter table hub_profile_projects enable row level security;
-- tables:end

revoke all on hub_profile_projects from public, anon, authenticated;

insert into private.schema_migrations (version, name) values (9, 'profile projects');

commit;
