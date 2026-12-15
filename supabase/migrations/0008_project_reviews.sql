-- Vivianne shared projects, migration 8. Paste the whole file into the Supabase SQL editor and run it once, after
-- migration 7. It runs as one transaction: if anything fails, nothing is changed.
-- Never edit this file after it has been run. A change goes in a new file (see supabase/README.md).
--
-- The check before a project is listed in the marketplace (`crates/projects/src/review.rs`). A project is listed when
-- it is active and public, and it may become both only when its latest check found nothing, or a reviewer approved
-- what it found. One row per project: the latest check, kept as the service wrote it (`review`), with its state
-- pulled out so the reviewers' queue can be read in order.
--
-- Reviewers are named by the service's `HUB_REVIEWERS` setting (user ids, separated by commas), not in a table.
--
-- Like every hub table this lives in `private` and is written by the service only: no client can reach it.

begin;

do $$
begin
    if not exists (select 1 from private.schema_migrations where version = 7) then
        raise exception 'apply migration 7 (project pages) first';
    end if;
    if exists (select 1 from private.schema_migrations where version = 8) then
        raise exception 'migration 8 (project reviews) has already been applied';
    end if;
end
$$;

set local search_path = private;

-- tables:begin  (the service's tests create exactly these in a schema of their own)
create table hub_project_reviews (
    project    text collate "C" primary key references hub_projects (id) on delete cascade,
    state      text not null check (state in ('checked', 'held', 'approved', 'refused')),
    checked_at bigint not null,
    review     jsonb not null check (octet_length(review::text) <= 65536)
);
create index hub_project_reviews_queue on hub_project_reviews (state, checked_at);
-- tables:end

alter table hub_project_reviews enable row level security;
revoke all on hub_project_reviews from public, anon, authenticated;

insert into private.schema_migrations (version, name) values (8, 'project reviews');

commit;
