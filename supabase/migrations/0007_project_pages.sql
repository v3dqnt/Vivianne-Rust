-- Vivianne shared projects, migration 7. Paste the whole file into the Supabase SQL editor and run it once, after
-- migration 6. It runs as one transaction: if anything fails, nothing is changed.
-- Never edit this file after it has been run. A change goes in a new file (see supabase/README.md).
--
-- A project's page beyond its listing (the description stays in `hub_projects.data`, migration 2):
--
-- - `hub_project_media`: its app icon, screenshots and videos, in the order the page shows them. An icon or a
--   screenshot is a file in the `project-media` bucket below (`file`, the object's name); a video is a link to where
--   it is hosted (`url`, https only), so no large files are stored here.
-- - `hub_project_changes`: changelog entries a maintainer wrote. Releases of a linked GitHub repository are read by
--   the service and shown beside them; they are not copied here.
-- - `hub_project_contributors`: who committed to the linked GitHub repository, as the service last read it, so a page
--   does not call GitHub on every view. Members are listed from `hub_members`; this is only the GitHub side.
--
-- Like every hub table these live in `private` and are written by the service only: no client can reach them, and who
-- may edit a page (owners and maintainers) is decided in `crates/projects`, not here.
--
-- Files: a public bucket called `project-media`. Anyone may read (that is what a project page is). Nobody writes from
-- a client: there is no policy for that. The service hands the app a one-use signed upload address for one file in the
-- project's folder (`<project id>/icon-<number>.<ext>` or `shot-`). Pictures only, at most 2 MB, and no SVG (it can
-- carry script).
--
-- Do NOT add `alter table storage.objects enable row level security` here: Supabase has it on, and it fails with 42501.

begin;

do $$
begin
    if not exists (select 1 from private.schema_migrations where version = 6) then
        raise exception 'apply migration 6 (profile pictures) first';
    end if;
    if exists (select 1 from private.schema_migrations where version = 7) then
        raise exception 'migration 7 (project pages) has already been applied';
    end if;
end
$$;

set local search_path = private;

-- tables:begin  (the service's tests create exactly these in a schema of their own)
create table hub_project_media (
    project    text collate "C" not null references hub_projects (id) on delete cascade,
    id         text collate "C" not null,
    kind       text not null check (kind in ('icon', 'screenshot', 'video')),
    position   integer not null check (position between 0 and 99),
    file       text check (char_length(file) <= 200),
    url        text check (char_length(url) <= 500 and url like 'https://%'),
    caption    text not null default '' check (char_length(caption) <= 200),
    added_by   text collate "C" not null,
    added_at   bigint not null,
    primary key (project, id),
    -- A picture is a stored file; a video is a link. Never both, never neither.
    check ((kind = 'video') = (url is not null) and (kind = 'video') = (file is null))
);
-- One icon per project.
create unique index hub_project_media_one_icon on hub_project_media (project) where kind = 'icon';
create index hub_project_media_order on hub_project_media (project, kind, position);

create table hub_project_changes (
    project     text collate "C" not null references hub_projects (id) on delete cascade,
    id          text collate "C" not null,
    version     text not null check (char_length(version) between 1 and 40),
    released_on date not null,
    notes       text not null check (char_length(notes) <= 20000),
    written_by  text collate "C" not null,
    written_at  bigint not null,
    edited_at   bigint not null,
    primary key (project, id)
);
create index hub_project_changes_latest on hub_project_changes (project, released_on desc, written_at desc);

create table hub_project_contributors (
    project    text collate "C" not null references hub_projects (id) on delete cascade,
    login      text collate "C" not null check (char_length(login) between 1 and 39),
    avatar     text check (char_length(avatar) <= 300 and avatar like 'https://%'),
    commits    integer not null check (commits >= 0),
    read_at    bigint not null,
    primary key (project, login)
);
create index hub_project_contributors_top on hub_project_contributors (project, commits desc);
-- tables:end

alter table hub_project_media enable row level security;
alter table hub_project_changes enable row level security;
alter table hub_project_contributors enable row level security;
revoke all on hub_project_media, hub_project_changes, hub_project_contributors from public, anon, authenticated;

insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
values ('project-media', 'project-media', true, 2097152, array['image/png', 'image/jpeg', 'image/webp', 'image/gif'])
on conflict (id) do nothing;

insert into private.schema_migrations (version, name) values (7, 'project pages');

commit;
