-- Vivianne, migration 18. Paste the whole file into the Supabase SQL editor and run it once, after migration 17. It runs
-- as one transaction: if anything fails, nothing is changed. Never edit this file after it has been run.
--
-- A wake signal for a person's own devices, so that a computer picks up a job at once and a phone reads the answer at
-- once, with no call held open on the service. The database sends it when a job write commits, on the private channel
-- `person:<user id>`. It carries nothing: a device that hears it makes its usual signed-in call.
--
-- Who may hear: only the person, whose id is their token's `sub`. Who may send: no client. There is no send policy, so
-- only the triggers below write to these channels. Also turn off "Allow public access" in Realtime's settings.
--
-- To take it out again, run these, then delete version 18 from private.schema_migrations:
--   drop trigger hub_jobs_wake_new on private.hub_jobs;
--   drop trigger hub_jobs_wake_status on private.hub_jobs;
--   drop trigger hub_jobs_wake_stop on private.hub_jobs;
--   drop trigger hub_job_events_wake on private.hub_job_events;
--   drop function private.hub_job_wake();
--   drop function private.hub_job_event_wake();
--   drop function private.hub_wake(text, text);
--   drop policy person_channel_read on realtime.messages;

begin;

do $$
begin
    if not exists (select 1 from private.schema_migrations where version = 17) then
        raise exception 'apply migration 17 (account devices) first';
    end if;
    if exists (select 1 from private.schema_migrations where version = 18) then
        raise exception 'migration 18 (wake signals) has already been applied';
    end if;
end
$$;

set local search_path = private;

-- `work` is for computers, `job` for phones, so that what a computer itself says does not wake it.
-- A signal that cannot be sent must never fail the write that caused it: the devices still poll.
create function hub_wake(p_member text, p_event text) returns void
language plpgsql security definer set search_path = private, pg_temp as $f$
begin
    perform realtime.send('{}'::jsonb, p_event, 'person:' || p_member, true);
exception when others then
    raise warning 'wake signal not sent: %', sqlstate;
end
$f$;

create function hub_job_wake() returns trigger
language plpgsql security definer set search_path = private, pg_temp as $f$
begin
    if tg_op = 'INSERT' then
        if new.status = 'queued' then
            perform hub_wake(new.member, 'work');
        end if;
    elsif old.status is distinct from new.status then
        if new.status = 'queued' then
            perform hub_wake(new.member, 'work');
        end if;
        perform hub_wake(new.member, 'job');
    elsif old.cancel is distinct from new.cancel then
        perform hub_wake(new.member, 'work');
    end if;
    return new;
end
$f$;

-- An answer is for the computer at work; everything else said about a job is for the phone.
create function hub_job_event_wake() returns trigger
language plpgsql security definer set search_path = private, pg_temp as $f$
begin
    perform hub_wake(new.member, case when new.kind = 'answer' then 'work' else 'job' end);
    return new;
end
$f$;

revoke all on function hub_wake(text, text), hub_job_wake(), hub_job_event_wake() from public, anon, authenticated;

create trigger hub_jobs_wake_new after insert on hub_jobs for each row execute function hub_job_wake();
-- Only real changes: a working computer renews its lease every few seconds.
create trigger hub_jobs_wake_status after update of status on hub_jobs
    for each row when (old.status is distinct from new.status) execute function hub_job_wake();
create trigger hub_jobs_wake_stop after update of cancel on hub_jobs
    for each row when (old.status is not distinct from new.status and old.cancel is distinct from new.cancel)
    execute function hub_job_wake();
create trigger hub_job_events_wake after insert on hub_job_events for each row execute function hub_job_event_wake();

-- `sub` is read as text: a Clerk id is not a uuid, so auth.uid() would not do. No sub matches nothing.
create policy person_channel_read on realtime.messages for select to authenticated
using (
    realtime.messages.extension = 'broadcast'
    and realtime.topic() = 'person:' || nullif((select auth.jwt()) ->> 'sub', '')
);

insert into private.schema_migrations (version, name) values (18, 'wake signals');

commit;
