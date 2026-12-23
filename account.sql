-- Apply to a fresh project. Row policies verify the owner against the authenticated user.
create table public.freebot_chats (
  owner_id text not null default (auth.uid()::text),
  chat_id text not null check (chat_id ~ '^[0-9a-f]{32}$'),
  title text not null check (length(title) between 1 and 100),
  updated bigint not null check(updated between 1 and 8640000000000000),
  turns jsonb not null check (jsonb_typeof(turns)='array' and octet_length(turns::text)<=2097152),
  primary key(owner_id,chat_id)
);
alter table public.freebot_chats enable row level security;
revoke all on public.freebot_chats from public, anon;
grant select, insert, update, delete on public.freebot_chats to authenticated;
create policy own_chats on public.freebot_chats for all to authenticated
using (owner_id = (select auth.uid()::text))
with check (owner_id = (select auth.uid()::text));


