-- Vivianne shared projects, migration 6. Paste the whole file into the Supabase SQL editor and run it once, after
-- migration 5. It runs as one transaction: if anything fails, nothing is changed.
-- Never edit this file after it has been run. A change goes in a new file (see supabase/README.md).
--
-- Where a person's photo and banner are kept: a public file bucket called `profiles`. Anyone may read a picture (that
-- is what a profile page is). Nobody writes to it from a client: there is no policy for that. The service hands the
-- app a one-use signed upload address for one file in the person's own folder (`<user id>/avatar-<number>.<ext>` or
-- `banner-`), and records the name in `hub_people` (migration 5). The bucket takes pictures of at most 2 MB.
--
-- Do NOT add `alter table storage.objects enable row level security` here: Supabase has it on, and it fails with 42501.

begin;

do $$
begin
    if not exists (select 1 from private.schema_migrations where version = 5) then
        raise exception 'apply migration 5 (profile) first';
    end if;
    if exists (select 1 from private.schema_migrations where version = 6) then
        raise exception 'migration 6 (profile pictures) has already been applied';
    end if;
end
$$;

insert into storage.buckets (id, name, public, file_size_limit, allowed_mime_types)
values ('profiles', 'profiles', true, 2097152, array['image/png', 'image/jpeg', 'image/webp', 'image/gif'])
on conflict (id) do nothing;

insert into private.schema_migrations (version, name) values (6, 'profile pictures');

commit;
