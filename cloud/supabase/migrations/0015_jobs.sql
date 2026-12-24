-- Vivianne shared projects, migration 15. Paste the whole file into the Supabase SQL editor and run it once, after
-- migration 14. It runs as one transaction: if anything fails, nothing is changed.
-- Never edit this file after it has been run. A change goes in a new file (see supabase/README.md).
--
-- Jobs from a person's phone to their own computer or cloud machine (`hub/src/jobs.rs`). Orders, events and files are
-- not encrypted beyond what the database does at rest: whoever runs the database can read them. It cannot make or
-- change an order, which carries a code the service does not have. `parcel` holds provider keys sealed to a cloud
-- worker's own key: the service cannot open it.
--
-- Like every hub table this lives in `private` and is written by the service only: no client can reach it.

begin;

do $$
begin
    if not exists (select 1 from private.schema_migrations where version = 14) then
        raise exception 'apply migration 14 (threads) first';
    end if;
    if exists (select 1 from private.schema_migrations where version = 15) then
        raise exception 'migration 15 (jobs) has already been applied';
    end if;
end
$$;

set local search_path = private;

-- tables:begin  (the service's tests create exactly these in a schema of their own)
create table hub_workers (
    member    text collate "C" not null,
    id        text collate "C" not null,
    name      text not null,
    cloud     bigint not null,
    seen_at   bigint not null,
    seats     text not null,
    box_key   text not null,
    parcel    bytea not null,
    parcel_at bigint not null,
    primary key (member, id)
);
create table hub_jobs (
    member      text collate "C" not null,
    id          text collate "C" not null,
    chat        text not null,
    seat        text not null,
    model       text not null,
    words       text not null,
    mac         text not null,
    parts       bigint not null,
    status      text not null,
    worker      text not null,
    lease       text not null,
    lease_until bigint not null,
    cancel      bigint not null,
    error       text not null,
    created_at  bigint not null,
    updated_at  bigint not null,
    primary key (member, id)
);
create table hub_job_events (
    member text collate "C" not null,
    job    text collate "C" not null,
    seq    bigint not null,
    mark   text not null,
    kind   text not null,
    body   text not null,
    primary key (member, job, seq),
    unique (member, job, mark)
);
create table hub_job_parts (
    member text collate "C" not null,
    job    text collate "C" not null,
    dir    text collate "C" not null,
    file   bigint not null,
    part   bigint not null,
    body   bytea not null,
    primary key (member, job, dir, file, part)
);
-- tables:end

alter table hub_workers enable row level security;
alter table hub_jobs enable row level security;
alter table hub_job_events enable row level security;
alter table hub_job_parts enable row level security;
revoke all on hub_workers, hub_jobs, hub_job_events, hub_job_parts from public, anon, authenticated;

insert into private.schema_migrations (version, name) values (15, 'jobs');

commit;
