-- Vivianne shared projects, migration 12. Paste the whole file into the Supabase SQL editor and run it once, after
-- migration 11. It runs as one transaction: if anything fails, nothing is changed.
-- Never edit this file after it has been run. A change goes in a new file (see supabase/README.md).
--
-- swarm_role takes any member id, so a signed-in user could ask what role anyone holds in any project. Only
-- functions that run as their owner call it (swarm_can, swarm_memory_mode), so nobody else needs to.

begin;

do $$
begin
    if not exists (select 1 from private.schema_migrations where version = 11) then
        raise exception 'apply migration 11 (friends) first';
    end if;
    if exists (select 1 from private.schema_migrations where version = 12) then
        raise exception 'migration 12 (swarm role grant) has already been applied';
    end if;
end
$$;

revoke execute on function private.swarm_role(text, text) from public, anon, authenticated;

insert into private.schema_migrations (version, name) values (12, 'swarm_role_grant');

commit;
