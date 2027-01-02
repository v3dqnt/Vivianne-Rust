-- Vivianne shared agents, migration 4. Paste the whole file into the Supabase SQL editor and run it once, after
-- migration 3. It runs as one transaction: if anything fails, nothing is changed.
-- Never edit this file after it has been run. A change goes in a new file.
--
-- Why: GitHub signs a webhook's body but not when it was sent, so a signed delivery that was seen once (a retry, or a
-- copy taken from a log) could be sent again and tell every agent on a project that main moved a second time. A
-- project now hears of one commit once: the same commit is the same event.
--
-- Not run against any database yet; run it in the same disposable project as migration 3 first.

begin;

do $g$ begin
    if not exists (select 1 from private.schema_migrations where version = 3) then
        raise exception 'migration 4 needs migration 3 first';
    end if;
    if exists (select 1 from private.schema_migrations where version = 4) then
        raise exception 'migration 4 has already been run';
    end if;
end $g$;

-- Before the index can exist, a repeated event of an earlier test run must go (the lowest `seq` is kept).
delete from private.swarm_events a
using private.swarm_events b
where a.kind = 'main_moved' and b.kind = 'main_moved'
  and a.project = b.project and a.body ->> 'id' = b.body ->> 'id' and a.seq > b.seq;

create unique index swarm_events_main_moved_once
    on private.swarm_events (project, (body ->> 'id')) where kind = 'main_moved';

-- The same function as in migration 3, saying nothing more than before, except that a commit already told is skipped and
-- not counted. `create or replace` keeps who may call it (only the service role).
create or replace function public.swarm_main_moved(p_repo text, p_commit text, p_pr int, p_title text, p_paths text[]) returns int
language plpgsql security definer set search_path = private, pg_temp as $f$
declare p record; n int := 0;
begin
    if p_commit !~ '^[0-9a-f]{7,64}$' then raise exception 'not a commit' using errcode = '22023'; end if;
    for p in select id from hub_projects
             where (data::jsonb) ->> 'lifecycle' = 'active' and lower((data::jsonb) ->> 'repository') = lower(p_repo)
    loop
        insert into swarm_events (project, kind, body)
        values (p.id, 'main_moved', jsonb_build_object('v', 1, 'kind', 'main_moved', 'id', 'mm-' || left(p_commit, 12),
            'agent', 'server', 'at', swarm_ms(now()), 'commit', p_commit, 'pr', p_pr,
            'title', left(coalesce(p_title, ''), 200), 'paths', to_jsonb((select coalesce(array_agg(x), '{}') from (select x from unnest(coalesce(p_paths, '{}')) x limit 20) s))))
        on conflict (project, (body ->> 'id')) where kind = 'main_moved' do nothing;
        if found then n := n + 1; end if;
    end loop;
    return n;
end
$f$;

insert into private.schema_migrations (version, name) values (4, 'a commit is told once');

commit;
