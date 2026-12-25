-- Vivianne shared projects, migration 10. Paste the whole file into the Supabase SQL editor and run it once.
-- It runs as one transaction: if anything fails, nothing is changed.
-- Never edit this file after it has been run. A change goes in a new file (see supabase/README.md).
--
-- Two fixes from the security review of 2026-12-08 (M10). Functions are replaced in place (`create or replace` keeps who
-- may call them); no table changes. Run it AFTER migration 9.
--
-- 1. A note may replace ("supersede") only a note of the same project that is the writer's own, or any note when the
--    writer may retract notes (a maintainer). Before, a contributor could name a maintainer's note and hide it for
--    everyone. And only a live or retracted replacement hides the note it replaces: a pending one (review mode) no
--    longer hides it while it waits.
-- 2. A repository's main-branch news goes only to projects whose repository is verified (`repository_verified` true in
--    the project's data), which the service sets after checking the GitHub App installation can reach it. Before, any
--    owner could type someone else's private repository and receive its commits, pull request titles and paths.

begin;

do $$
begin
    if not exists (select 1 from private.schema_migrations where version = 9) then
        raise exception 'apply migration 9 (profile projects) first';
    end if;
    if exists (select 1 from private.schema_migrations where version = 10) then
        raise exception 'migration 10 (swarm hardening) has already been applied';
    end if;
end
$$;

create or replace function public.swarm_memory_add(p_project text, p_id text, p_kind text, p_text text, p_agent text, p_source text, p_supersedes text)
returns jsonb language plpgsql security definer set search_path = private, pg_temp as $f$
declare
    me text := swarm_me();
    mode text;
    today int;
    live int;
    stored swarm_memory;
    replaced swarm_memory;
begin
    if me is null then raise exception 'not signed in' using errcode = '28000'; end if;
    if not swarm_can(p_project, 'join') then raise exception 'not allowed' using errcode = '42501'; end if;
    perform pg_advisory_xact_lock(hashtext(p_project));
    -- The same id again (an outbox replay) changes nothing.
    select * into stored from swarm_memory where id = p_id;
    if stored.id is not null then
        if stored.member <> me or stored.project <> p_project then raise exception 'that id belongs to someone else' using errcode = '42501'; end if;
        return jsonb_build_object('status', 'exists', 'entry', swarm_memory_json(stored));
    end if;
    if p_supersedes is not null then
        select * into replaced from swarm_memory where id = p_supersedes and project = p_project;
        if replaced.id is null then raise exception 'no such note' using errcode = 'P0002'; end if;
        if replaced.member <> me and not swarm_can(p_project, 'retract') then
            raise exception 'only its writer or a maintainer may replace that note' using errcode = '42501';
        end if;
    end if;
    select count(*) into today from swarm_memory
    where project = p_project and member = me and agent = p_agent and created_at > now() - interval '1 day';
    if today >= 20 then return jsonb_build_object('status', 'daily_cap'); end if;
    select count(*) into live from swarm_memory where project = p_project and status = 'live';
    if live >= 5000 then return jsonb_build_object('status', 'project_full'); end if;
    select coalesce((select memory_mode from swarm_settings where project = p_project), 'automatic') into mode;
    insert into swarm_memory (id, project, kind, text, member, agent, source, supersedes, status)
    values (p_id, p_project, p_kind, p_text, me, p_agent, left(coalesce(p_source, ''), 64), p_supersedes,
            case when mode = 'review' then 'pending' else 'live' end)
    returning * into stored;
    return jsonb_build_object('status', stored.status, 'entry', swarm_memory_json(stored));
end
$f$;

-- What a member reads: live notes, plus their own pending ones. A note is left out once a live or retracted note
-- replaces it; a replacement still waiting for review hides nothing.
create or replace function public.swarm_memory_read(p_project text, p_limit int default 200) returns jsonb
language plpgsql stable security definer set search_path = private, pg_temp as $f$
declare me text := swarm_me();
begin
    if not swarm_can(p_project, 'view') then raise exception 'not allowed' using errcode = '42501'; end if;
    return (
        select coalesce(jsonb_agg(swarm_memory_json(m) order by m.seq desc), '[]'::jsonb)
        from (
            select * from swarm_memory m
            where m.project = p_project
              and (m.status = 'live' or (m.status = 'pending' and m.member = me))
              and not exists (select 1 from swarm_memory n
                              where n.supersedes = m.id and n.project = p_project and n.status in ('live', 'retracted'))
            order by m.seq desc
            limit least(greatest(coalesce(p_limit, 200), 1), 500)
        ) m
    );
end
$f$;

create or replace function public.swarm_main_moved(p_repo text, p_commit text, p_pr int, p_title text, p_paths text[]) returns int
language plpgsql security definer set search_path = private, pg_temp as $f$
declare p record; n int := 0;
begin
    if p_commit !~ '^[0-9a-f]{7,64}$' then raise exception 'not a commit' using errcode = '22023'; end if;
    for p in select id from hub_projects
             where (data::jsonb) ->> 'lifecycle' = 'active'
               and lower((data::jsonb) ->> 'repository') = lower(p_repo)
               and coalesce(((data::jsonb) ->> 'repository_verified')::boolean, false)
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

insert into private.schema_migrations (version, name) values (10, 'swarm hardening');

commit;
