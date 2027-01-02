-- Vivianne shared agents, migration 3 (docs/plans/shared-agents.md). Paste the whole file into the Supabase SQL editor
-- and run it once, after migration 2. It runs as one transaction: if anything fails, nothing is changed.
-- Never edit this file after it has been run. A change goes in a new file.
--
-- Not run against any database yet. Before relying on it, run it in a disposable Supabase project and check each
-- policy with a token that holds a member, an outsider, a removed member and a viewer (the plan's section 10). One thing
-- to check first: the send policy reads the `event` column of realtime.messages, which this file assumes exists.
--
-- Who is who: the person's Clerk user id is the token's `sub` (Supabase Third-Party Auth with Clerk). The service's own
-- membership tables (migration 2) are the one place that says who belongs to a project and in what role.
--
-- Do NOT add `alter table realtime.messages enable row level security` here: it fails with 42501, and Supabase has it on.

begin;

do $$
begin
    if not exists (select 1 from private.schema_migrations where version = 2) then
        raise exception 'apply migration 2 (shared projects) first';
    end if;
    if exists (select 1 from private.schema_migrations where version = 3) then
        raise exception 'migration 3 (shared agents) has already been applied';
    end if;
end
$$;

set local search_path = private;

-- Tables. Private: no API client reaches them; the functions below are the only way in.
create table swarm_settings (
    project     text collate "C" primary key,
    -- 'automatic': a note is live at once. 'review': it waits for a maintainer.
    memory_mode text not null default 'automatic' check (memory_mode in ('automatic', 'review'))
);

create table swarm_claims (
    id          text collate "C" primary key check (id ~ '^[A-Za-z0-9_-]{1,64}$'),
    project     text collate "C" not null,
    member      text collate "C" not null,
    agent       text collate "C" not null check (agent ~ '^[A-Za-z0-9_-]{1,64}$'),
    areas       text[] not null default '{}',
    paths       text[] not null default '{}',
    intent      text not null default '',
    taken_at    timestamptz not null,
    expires_at  timestamptz not null,
    released_at timestamptz
);
create index swarm_claims_live on swarm_claims (project, expires_at) where released_at is null;

create table swarm_memory (
    seq        bigint generated always as identity primary key,
    id         text collate "C" not null unique check (id ~ '^[A-Za-z0-9_-]{1,64}$'),
    project    text collate "C" not null,
    kind       text not null check (kind in ('rule', 'standard', 'goal', 'decision', 'gotcha', 'learned')),
    text       text not null check (char_length(text) between 12 and 600),
    member     text collate "C" not null,
    agent      text collate "C" not null,
    source     text not null default '',
    created_at timestamptz not null default now(),
    supersedes text collate "C",
    -- 'pending' waits for review; 'retracted' is a row that says an earlier one is withdrawn.
    status     text not null check (status in ('live', 'pending', 'retracted'))
);
create index swarm_memory_of on swarm_memory (project, seq);

create table swarm_brief (
    seq        bigint generated always as identity primary key,
    project    text collate "C" not null,
    text       text not null check (char_length(text) <= 1500),
    member     text collate "C" not null,
    created_at timestamptz not null default now()
);
create index swarm_brief_of on swarm_brief (project, seq);

create table swarm_events (
    seq        bigint generated always as identity primary key,
    project    text collate "C" not null,
    kind       text not null,
    body       jsonb not null,
    created_at timestamptz not null default now()
);
create index swarm_events_of on swarm_events (project, seq);

alter table swarm_settings enable row level security;
alter table swarm_claims enable row level security;
alter table swarm_memory enable row level security;
alter table swarm_brief enable row level security;
alter table swarm_events enable row level security;

-- Shared memory is append-only: nobody updates or deletes a row. The consolidation job, which sets
-- `swarm.consolidating` for its own transaction, is the one exception.
create function swarm_memory_append_only() returns trigger language plpgsql as $f$
begin
    if coalesce(current_setting('swarm.consolidating', true), '') = 'on' and current_user in ('postgres', 'service_role') then
        return coalesce(new, old);
    end if;
    raise exception 'shared memory is append-only';
end
$f$;
create trigger swarm_memory_rows before update or delete on swarm_memory
    for each row execute function swarm_memory_append_only();
create trigger swarm_memory_all before truncate on swarm_memory
    for each statement execute function swarm_memory_append_only();

-- Who is asking, and what the project's own tables say they may do. The role table mirrors
-- crates/projects/src/permission.rs (JoinTeam: contributor and up; RetractMemory and EditBrief: maintainer and up;
-- viewing: any role). A test in crates/swarm reads this file and fails if they drift apart.
create function swarm_me() returns text language sql stable as $f$
    select nullif(auth.jwt() ->> 'sub', '')
$f$;

create function swarm_role(p_project text, p_member text) returns text
language sql stable security definer set search_path = private, pg_temp as $f$
    select (m.data::jsonb) ->> 'role'
    from hub_members m
    join hub_projects pr on pr.id = m.project
    where m.project = p_project
      and m.member = p_member
      and not m.removed
      and (m.data::jsonb) ->> 'status' = 'active'
      and (pr.data::jsonb) ->> 'lifecycle' = 'active'
$f$;

create function swarm_rank(p_role text) returns int language sql immutable as $f$
    select case p_role when 'viewer' then 1 when 'contributor' then 2 when 'maintainer' then 3 when 'admin' then 4 when 'owner' then 5 else 0 end
$f$;

create function swarm_can(p_project text, p_need text) returns boolean
language sql stable security definer set search_path = private, pg_temp as $f$
    select swarm_rank(swarm_role(p_project, swarm_me())) >=
        case p_need
            when 'view' then 1
            when 'join' then 2
            when 'retract' then 3
            when 'brief' then 3
            else 6
        end
$f$;

-- A path pattern as a regular expression: `*` stays inside a folder, `**` crosses folders, everything else is literal.
create function swarm_glob(p_pattern text, p_path text) returns boolean language plpgsql immutable as $f$
declare
    rx text := '^';
    i int := 1;
    c text;
begin
    while i <= char_length(p_pattern) loop
        c := substr(p_pattern, i, 1);
        if c = '*' and substr(p_pattern, i + 1, 1) = '*' then
            rx := rx || '.*';
            i := i + 1;
        elsif c = '*' then
            rx := rx || '[^/]*';
        elsif c ~ '^[A-Za-z0-9/_-]$' then
            rx := rx || c;
        else
            rx := rx || chr(92) || c;
        end if;
        i := i + 1;
    end loop;
    return p_path ~ (rx || '$');
end
$f$;

create function swarm_covers(p_held text, p_other text) returns boolean language sql immutable as $f$
    select p_held = p_other
        or position((rtrim(p_held, '/') || '/') in p_other) = 1
        or swarm_glob(p_held, p_other)
$f$;

create function swarm_overlaps(p_areas_a text[], p_paths_a text[], p_areas_b text[], p_paths_b text[]) returns boolean
language sql immutable as $f$
    select exists (select 1 from unnest(p_areas_a) a join unnest(p_areas_b) b on lower(a) = lower(b))
        or exists (select 1 from unnest(p_paths_a) a, unnest(p_paths_b) b where swarm_covers(a, b) or swarm_covers(b, a))
$f$;

create function swarm_ms(p_at timestamptz) returns bigint language sql immutable as $f$
    select (extract(epoch from p_at) * 1000)::bigint
$f$;

create function swarm_claim_json(c swarm_claims) returns jsonb language sql immutable as $f$
    select jsonb_build_object('id', c.id, 'member', c.member, 'agent', c.agent, 'areas', c.areas, 'paths', c.paths,
        'intent', c.intent, 'taken_at', swarm_ms(c.taken_at), 'expires_at', swarm_ms(c.expires_at),
        'released_at', case when c.released_at is null then null else swarm_ms(c.released_at) end)
$f$;

-- Claims. One transaction per request, serialised per project, so two agents cannot both win the same ground.
create function public.swarm_claim(p_project text, p_id text, p_agent text, p_areas text[], p_paths text[], p_intent text, p_seconds int)
returns jsonb language plpgsql security definer set search_path = private, pg_temp as $f$
declare
    me text := swarm_me();
    lease int := case when coalesce(p_seconds, 0) <= 0 then 1800 else least(greatest(p_seconds, 60), 14400) end;
    areas text[] := coalesce(p_areas, '{}');
    paths text[] := coalesce(p_paths, '{}');
    held jsonb;
    mine int;
    stored swarm_claims;
begin
    if me is null then raise exception 'not signed in' using errcode = '28000'; end if;
    if not swarm_can(p_project, 'join') then raise exception 'not allowed' using errcode = '42501'; end if;
    if coalesce(array_length(areas, 1), 0) + coalesce(array_length(paths, 1), 0) not between 1 and 20 then
        raise exception 'a claim names between 1 and 20 areas or paths' using errcode = '22023';
    end if;
    if exists (select 1 from unnest(areas || paths) x where char_length(x) not between 1 and 300) then
        raise exception 'an area or path is empty or too long' using errcode = '22023';
    end if;
    perform pg_advisory_xact_lock(hashtext(p_project));
    select coalesce(jsonb_agg(swarm_claim_json(c)), '[]'::jsonb) into held
    from swarm_claims c
    where c.project = p_project and c.member <> me and c.released_at is null and c.expires_at > now()
      and swarm_overlaps(c.areas, c.paths, areas, paths);
    if jsonb_array_length(held) > 0 then
        return jsonb_build_object('status', 'contended', 'holders', held);
    end if;
    select count(*) into mine from swarm_claims
    where project = p_project and member = me and released_at is null and expires_at > now() and id <> p_id;
    if mine >= 5 then return jsonb_build_object('status', 'too_many'); end if;
    insert into swarm_claims as c (id, project, member, agent, areas, paths, intent, taken_at, expires_at)
    values (p_id, p_project, me, p_agent, areas, paths, left(coalesce(p_intent, ''), 1000), now(), now() + make_interval(secs => lease))
    on conflict (id) do update
        set areas = excluded.areas, paths = excluded.paths, intent = excluded.intent,
            expires_at = excluded.expires_at, released_at = null
        where c.member = me and c.project = p_project
    returning * into stored;
    if stored.id is null then raise exception 'that claim id belongs to someone else' using errcode = '42501'; end if;
    return jsonb_build_object('status', 'granted', 'claim', swarm_claim_json(stored));
end
$f$;

create function public.swarm_release(p_project text, p_id text) returns boolean
language plpgsql security definer set search_path = private, pg_temp as $f$
declare me text := swarm_me(); done int;
begin
    if me is null then raise exception 'not signed in' using errcode = '28000'; end if;
    if not swarm_can(p_project, 'view') then raise exception 'not allowed' using errcode = '42501'; end if;
    update swarm_claims set released_at = now()
    where id = p_id and project = p_project and released_at is null
      and (member = me or swarm_can(p_project, 'retract'));
    get diagnostics done = row_count;
    return done > 0;
end
$f$;

create function public.swarm_claims_live(p_project text) returns jsonb
language plpgsql stable security definer set search_path = private, pg_temp as $f$
begin
    if not swarm_can(p_project, 'view') then raise exception 'not allowed' using errcode = '42501'; end if;
    return (select coalesce(jsonb_agg(swarm_claim_json(c) order by c.taken_at), '[]'::jsonb)
            from swarm_claims c where c.project = p_project and c.released_at is null and c.expires_at > now());
end
$f$;

-- Shared memory.
create function swarm_memory_json(m swarm_memory) returns jsonb language sql immutable as $f$
    select jsonb_build_object('id', m.id, 'project', m.project, 'kind', m.kind, 'text', m.text, 'member', m.member,
        'agent', m.agent, 'source', m.source, 'created_at', swarm_ms(m.created_at), 'supersedes', m.supersedes, 'status', m.status)
$f$;

create function public.swarm_memory_add(p_project text, p_id text, p_kind text, p_text text, p_agent text, p_source text, p_supersedes text)
returns jsonb language plpgsql security definer set search_path = private, pg_temp as $f$
declare
    me text := swarm_me();
    mode text;
    today int;
    live int;
    stored swarm_memory;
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

create function public.swarm_memory_retract(p_project text, p_id text, p_new_id text) returns jsonb
language plpgsql security definer set search_path = private, pg_temp as $f$
declare me text := swarm_me(); old swarm_memory; stored swarm_memory;
begin
    if me is null then raise exception 'not signed in' using errcode = '28000'; end if;
    if not swarm_can(p_project, 'retract') then raise exception 'not allowed' using errcode = '42501'; end if;
    select * into old from swarm_memory where id = p_id and project = p_project;
    if old.id is null then raise exception 'no such note' using errcode = 'P0002'; end if;
    insert into swarm_memory (id, project, kind, text, member, agent, source, supersedes, status)
    values (p_new_id, p_project, old.kind, old.text, me, old.agent, old.source, old.id, 'retracted')
    returning * into stored;
    return swarm_memory_json(stored);
end
$f$;

-- A maintainer accepts a pending note (a live copy that replaces it) or refuses it (a retraction).
create function public.swarm_memory_review(p_project text, p_id text, p_new_id text, p_accept boolean) returns jsonb
language plpgsql security definer set search_path = private, pg_temp as $f$
declare me text := swarm_me(); old swarm_memory; stored swarm_memory;
begin
    if me is null then raise exception 'not signed in' using errcode = '28000'; end if;
    if not swarm_can(p_project, 'retract') then raise exception 'not allowed' using errcode = '42501'; end if;
    select * into old from swarm_memory where id = p_id and project = p_project and status = 'pending';
    if old.id is null then raise exception 'no such pending note' using errcode = 'P0002'; end if;
    insert into swarm_memory (id, project, kind, text, member, agent, source, supersedes, status)
    values (p_new_id, p_project, old.kind, old.text, old.member, old.agent, old.source, old.id,
            case when p_accept then 'live' else 'retracted' end)
    returning * into stored;
    return swarm_memory_json(stored);
end
$f$;

-- What a member reads: live notes, plus their own pending ones. A note that something later replaced is left out.
create function public.swarm_memory_read(p_project text, p_limit int default 200) returns jsonb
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
              and not exists (select 1 from swarm_memory n where n.supersedes = m.id and n.project = p_project)
            order by m.seq desc
            limit least(greatest(coalesce(p_limit, 200), 1), 500)
        ) m
    );
end
$f$;

create function public.swarm_memory_mode(p_project text, p_mode text) returns void
language plpgsql security definer set search_path = private, pg_temp as $f$
begin
    if swarm_me() is null then raise exception 'not signed in' using errcode = '28000'; end if;
    if swarm_rank(swarm_role(p_project, swarm_me())) < 4 then raise exception 'not allowed' using errcode = '42501'; end if;
    if p_mode not in ('automatic', 'review') then raise exception 'unknown mode' using errcode = '22023'; end if;
    insert into swarm_settings (project, memory_mode) values (p_project, p_mode)
    on conflict (project) do update set memory_mode = excluded.memory_mode;
end
$f$;

-- The brief for a joining agent.
create function public.swarm_brief_set(p_project text, p_text text) returns void
language plpgsql security definer set search_path = private, pg_temp as $f$
begin
    if swarm_me() is null then raise exception 'not signed in' using errcode = '28000'; end if;
    if not swarm_can(p_project, 'brief') then raise exception 'not allowed' using errcode = '42501'; end if;
    insert into swarm_brief (project, text, member) values (p_project, left(coalesce(p_text, ''), 1500), swarm_me());
end
$f$;

create function public.swarm_brief_get(p_project text) returns jsonb
language plpgsql stable security definer set search_path = private, pg_temp as $f$
begin
    if not swarm_can(p_project, 'view') then raise exception 'not allowed' using errcode = '42501'; end if;
    return jsonb_build_object(
        'text', coalesce((select b.text from swarm_brief b where b.project = p_project order by b.seq desc limit 1), ''),
        'notes', public.swarm_memory_read(p_project, 60),
        'names', coalesce((select jsonb_object_agg(p.member, p.name)
                           from hub_people p join hub_members m on m.member = p.member
                           where m.project = p_project and not m.removed), '{}'::jsonb));
end
$f$;

-- What reaches the channel from the database: claims, notes, and a member being removed.
create function swarm_announce() returns trigger language plpgsql security definer set search_path = private, pg_temp as $f$
begin
    if tg_table_name = 'swarm_claims' then
        perform realtime.send(swarm_claim_json(new), 'claim_changed', 'project:' || new.project, true);
    elsif tg_table_name = 'swarm_memory' and new.status = 'live' then
        perform realtime.send(swarm_memory_json(new), 'memory_added', 'project:' || new.project, true);
    elsif tg_table_name = 'swarm_events' then
        perform realtime.send(new.body, new.kind, 'project:' || new.project, true);
    end if;
    return new;
end
$f$;
create trigger swarm_claims_announce after insert or update on swarm_claims for each row execute function swarm_announce();
create trigger swarm_memory_announce after insert on swarm_memory for each row execute function swarm_announce();
create trigger swarm_events_announce after insert on swarm_events for each row execute function swarm_announce();

create function swarm_announce_removal() returns trigger language plpgsql security definer set search_path = private, pg_temp as $f$
begin
    if (new.removed and not old.removed)
       or ((old.data::jsonb) ->> 'status' = 'active' and (new.data::jsonb) ->> 'status' is distinct from 'active') then
        perform realtime.send(jsonb_build_object('member', new.member), 'removed', 'project:' || new.project, true);
    end if;
    return new;
end
$f$;
create trigger hub_members_announce after update on hub_members for each row execute function swarm_announce_removal();

-- The webhook's door: the Vercel function, after it has checked GitHub's signature, tells the database that a
-- repository's main branch moved. Only the service role may call it; a client cannot make the channel say so.
create function public.swarm_main_moved(p_repo text, p_commit text, p_pr int, p_title text, p_paths text[]) returns int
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
            'title', left(coalesce(p_title, ''), 200), 'paths', to_jsonb((select coalesce(array_agg(x), '{}') from (select x from unnest(coalesce(p_paths, '{}')) x limit 20) s))));
        n := n + 1;
    end loop;
    return n;
end
$f$;

-- Who may call what. Functions are executable by anyone by default; take that away first.
revoke all on all tables in schema private from public, anon, authenticated;
revoke execute on all functions in schema private from public, anon, authenticated;
revoke execute on function public.swarm_claim(text, text, text, text[], text[], text, int) from public, anon;
revoke execute on function public.swarm_release(text, text) from public, anon;
revoke execute on function public.swarm_claims_live(text) from public, anon;
revoke execute on function public.swarm_memory_add(text, text, text, text, text, text, text) from public, anon;
revoke execute on function public.swarm_memory_retract(text, text, text) from public, anon;
revoke execute on function public.swarm_memory_review(text, text, text, boolean) from public, anon;
revoke execute on function public.swarm_memory_read(text, int) from public, anon;
revoke execute on function public.swarm_memory_mode(text, text) from public, anon;
revoke execute on function public.swarm_brief_set(text, text) from public, anon;
revoke execute on function public.swarm_brief_get(text) from public, anon;
revoke execute on function public.swarm_main_moved(text, text, int, text, text[]) from public, anon, authenticated;
grant execute on function public.swarm_claim(text, text, text, text[], text[], text, int) to authenticated;
grant execute on function public.swarm_release(text, text) to authenticated;
grant execute on function public.swarm_claims_live(text) to authenticated;
grant execute on function public.swarm_memory_add(text, text, text, text, text, text, text) to authenticated;
grant execute on function public.swarm_memory_retract(text, text, text) to authenticated;
grant execute on function public.swarm_memory_review(text, text, text, boolean) to authenticated;
grant execute on function public.swarm_memory_read(text, int) to authenticated;
grant execute on function public.swarm_memory_mode(text, text) to authenticated;
grant execute on function public.swarm_brief_set(text, text) to authenticated;
grant execute on function public.swarm_brief_get(text) to authenticated;
grant execute on function public.swarm_main_moved(text, text, int, text, text[]) to service_role;
-- The functions that the policies below call run as the caller, so they need to reach the helpers.
grant usage on schema private to authenticated;
grant execute on function private.swarm_can(text, text) to authenticated;
grant execute on function private.swarm_me() to authenticated;
grant execute on function private.swarm_rank(text) to authenticated;
grant execute on function private.swarm_role(text, text) to authenticated;

-- Channel policies. A topic is `project:<project id>`. Reading (joining, presence, broadcast) needs any active role.
-- Sending needs a contributor, and only the kinds a client may send: claims and notes written to the database come
-- from the triggers above, and `main_moved` and `removed` only ever come from the server.
create policy swarm_channel_read on realtime.messages for select to authenticated
using (
    realtime.topic() like 'project:%'
    and private.swarm_can(substr(realtime.topic(), 9), 'view')
);

create policy swarm_channel_send on realtime.messages for insert to authenticated
with check (
    realtime.topic() like 'project:%'
    and private.swarm_can(substr(realtime.topic(), 9), 'join')
    and (
        extension = 'presence'
        or (extension = 'broadcast' and coalesce(event, '') in ('ask', 'answer', 'note', 'handoff'))
    )
);

insert into private.schema_migrations (version, name) values (3, 'shared agents');

commit;
