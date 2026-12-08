-- Vivianne shared projects, migration 5. Paste the whole file into the Supabase SQL editor and run it once.
-- It runs as one transaction: if anything fails, nothing is changed.
-- Never edit this file after it has been run. A change goes in a new file (see supabase/README.md).
--
-- What a person says about themselves, kept with their name in `private.hub_people` (the tables live in `private`,
-- not `public`, so a bare `hub_people` is not found). Additive only: the service that runs before this keeps
-- working after it, and the one after needs it. Run it BEFORE the service that reads these columns is deployed.

begin;

do $$
begin
    if exists (select 1 from private.schema_migrations where version = 5) then
        raise exception 'migration 5 (profile) has already been applied';
    end if;
end
$$;

set local search_path = private;

-- columns:begin  (the service's tests add exactly these to the tables they create)
alter table hub_people add column if not exists bio text not null default '' check (char_length(bio) <= 500);
-- Where a picture is kept in file storage (a path inside the bucket), never a web address.
alter table hub_people add column if not exists avatar text check (char_length(avatar) <= 200);
alter table hub_people add column if not exists banner text check (char_length(banner) <= 200);
alter table hub_people add column if not exists updated_at bigint not null default 0;
-- columns:end

insert into private.schema_migrations (version, name) values (5, 'profile');

commit;
