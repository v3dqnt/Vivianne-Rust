-- 0005: what a person says about themselves, kept with their name in hub_people.
-- Additive only: the service that runs before this keeps working after it, and the one after needs it.
-- Run it BEFORE the service that reads these columns is deployed.
alter table hub_people add column if not exists bio text not null default '' check (char_length(bio) <= 500);
-- Where a picture is kept in file storage (a path inside the bucket), never a web address.
alter table hub_people add column if not exists avatar text check (char_length(avatar) <= 200);
alter table hub_people add column if not exists banner text check (char_length(banner) <= 200);
alter table hub_people add column if not exists updated_at bigint not null default 0;
