-- Vivianne: is the Supabase project set up for shared projects and profile pictures?
-- Paste the whole file into the Supabase SQL editor and run it. It only reads (it changes nothing) and returns one
-- row per thing it looks for: `ok` is true when it is there. Anything false is what to fix first; `how` says how.

with migrations as (
    select
        v as version,
        exists (select 1 from private.schema_migrations m where m.version = v) as present
    from generate_series(1, 6) as v
),
tables(name) as (
    values ('hub_projects'), ('hub_members'), ('hub_joins'), ('hub_transfers'), ('hub_blocks'), ('hub_keys'),
           ('hub_audit'), ('hub_sessions'), ('hub_people'),
           ('swarm_settings'), ('swarm_claims'), ('swarm_memory'), ('swarm_brief'), ('swarm_events')
),
columns(name) as (
    values ('bio'), ('avatar'), ('banner'), ('updated_at')
)
select 'migration ' || version as thing,
       present as ok,
       case when present then '' else 'run supabase/migrations/000' || version || '_*.sql (in order)' end as how
from migrations

union all
select 'table private.' || t.name,
       exists (select 1 from information_schema.tables x where x.table_schema = 'private' and x.table_name = t.name),
       'a migration (2 or 3) did not finish'
from tables t

union all
select 'column private.hub_people.' || c.name,
       exists (
           select 1 from information_schema.columns x
           where x.table_schema = 'private' and x.table_name = 'hub_people' and x.column_name = c.name
       ),
       'migration 5 (profile) has not been run'
from columns c

union all
select 'storage bucket "profiles" exists',
       exists (select 1 from storage.buckets b where b.id = 'profiles'),
       'migration 6 (profile pictures) has not been run'

union all
select 'bucket "profiles" is public',
       coalesce((select b.public from storage.buckets b where b.id = 'profiles'), false),
       'the bucket must be public so the website can show pictures'

union all
select 'bucket "profiles" takes png, jpeg, webp and gif up to 2 MB',
       coalesce((
           select b.file_size_limit >= 2097152
                  and b.allowed_mime_types @> array['image/png', 'image/jpeg', 'image/webp', 'image/gif']
           from storage.buckets b where b.id = 'profiles'
       ), false),
       'edit the bucket in Storage, Settings: 2 MB and the four image types'

union all
select 'row level security on private.hub_people',
       coalesce((
           select c.relrowsecurity from pg_class c join pg_namespace n on n.oid = c.relnamespace
           where n.nspname = 'private' and c.relname = 'hub_people'
       ), false),
       'migration 2 turns it on'

union all
select 'hub_people rows (how many people the service has seen)',
       (select count(*) from private.hub_people) > 0,
       'none yet: nobody has signed in to the service since the tables were made'

order by ok, thing;
