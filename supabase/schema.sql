create extension if not exists pgcrypto;

create type public.workspace_role as enum ('owner', 'editor', 'viewer');

create table public.workspaces (
  id uuid primary key default gen_random_uuid(),
  name text not null check (length(trim(name)) > 0),
  owner_id uuid not null references auth.users(id) on delete cascade,
  created_at timestamptz not null default now()
);

create table public.workspace_members (
  workspace_id uuid not null references public.workspaces(id) on delete cascade,
  user_id uuid not null references auth.users(id) on delete cascade,
  role public.workspace_role not null default 'viewer',
  created_at timestamptz not null default now(),
  primary key (workspace_id, user_id)
);

create table public.items (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references public.workspaces(id) on delete cascade,
  sku text,
  name text not null check (length(trim(name)) > 0),
  description text,
  quantity integer not null default 0,
  low_stock_threshold integer not null default 1,
  location text,
  created_at timestamptz not null default now(),
  updated_at timestamptz not null default now()
);

create table public.inventory_transactions (
  id uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references public.workspaces(id) on delete cascade,
  item_id uuid not null references public.items(id) on delete cascade,
  change_amount integer not null,
  reason text not null check (length(trim(reason)) > 0),
  notes text,
  created_by uuid not null references auth.users(id) on delete restrict,
  created_at timestamptz not null default now()
);

create table public.workspace_invites (
  token uuid primary key default gen_random_uuid(),
  workspace_id uuid not null references public.workspaces(id) on delete cascade,
  role public.workspace_role not null default 'viewer',
  created_by uuid not null references auth.users(id) on delete cascade,
  created_at timestamptz not null default now(),
  accepted_at timestamptz
);

create or replace function public.is_workspace_member(target_workspace uuid)
returns boolean
language sql
security definer
set search_path = public
stable
as $$
  select exists (
    select 1 from public.workspace_members
    where workspace_id = target_workspace
      and user_id = auth.uid()
  );
$$;

create or replace function public.workspace_role(target_workspace uuid)
returns public.workspace_role
language sql
security definer
set search_path = public
stable
as $$
  select role from public.workspace_members
  where workspace_id = target_workspace
    and user_id = auth.uid()
  limit 1;
$$;

create or replace function public.can_write_workspace(target_workspace uuid)
returns boolean
language sql
security definer
set search_path = public
stable
as $$
  select public.workspace_role(target_workspace) in ('owner', 'editor');
$$;

create or replace function public.create_workspace(workspace_name text)
returns public.workspaces
language plpgsql
security definer
set search_path = public
as $$
declare
  created_workspace public.workspaces;
begin
  insert into public.workspaces (name, owner_id)
  values (workspace_name, auth.uid())
  returning * into created_workspace;

  insert into public.workspace_members (workspace_id, user_id, role)
  values (created_workspace.id, auth.uid(), 'owner');

  return created_workspace;
end;
$$;

create or replace function public.create_workspace_invite(target_workspace uuid, invite_role public.workspace_role)
returns public.workspace_invites
language plpgsql
security definer
set search_path = public
as $$
declare
  created_invite public.workspace_invites;
begin
  if public.workspace_role(target_workspace) <> 'owner' then
    raise exception 'only workspace owners can invite users';
  end if;

  insert into public.workspace_invites (workspace_id, role, created_by)
  values (target_workspace, invite_role, auth.uid())
  returning * into created_invite;

  return created_invite;
end;
$$;

create or replace function public.accept_workspace_invite(invite_token uuid)
returns void
language plpgsql
security definer
set search_path = public
as $$
declare
  invite public.workspace_invites;
begin
  select * into invite
  from public.workspace_invites
  where token = invite_token
    and accepted_at is null;

  if invite.token is null then
    raise exception 'invite not found or already accepted';
  end if;

  insert into public.workspace_members (workspace_id, user_id, role)
  values (invite.workspace_id, auth.uid(), invite.role)
  on conflict (workspace_id, user_id)
  do update set role = excluded.role;

  update public.workspace_invites
  set accepted_at = now()
  where token = invite_token;
end;
$$;

create or replace function public.apply_inventory_transaction(
  target_workspace uuid,
  target_item uuid,
  amount integer,
  transaction_reason text,
  transaction_notes text
)
returns public.inventory_transactions
language plpgsql
security definer
set search_path = public
as $$
declare
  created_transaction public.inventory_transactions;
begin
  if not public.can_write_workspace(target_workspace) then
    raise exception 'insufficient workspace permissions';
  end if;

  update public.items
  set quantity = quantity + amount,
      updated_at = now()
  where id = target_item
    and workspace_id = target_workspace;

  if not found then
    raise exception 'item not found';
  end if;

  insert into public.inventory_transactions (
    workspace_id,
    item_id,
    change_amount,
    reason,
    notes,
    created_by
  )
  values (
    target_workspace,
    target_item,
    amount,
    transaction_reason,
    transaction_notes,
    auth.uid()
  )
  returning * into created_transaction;

  return created_transaction;
end;
$$;

alter table public.workspaces enable row level security;
alter table public.workspace_members enable row level security;
alter table public.items enable row level security;
alter table public.inventory_transactions enable row level security;
alter table public.workspace_invites enable row level security;

create policy "members can read workspaces"
on public.workspaces for select
using (public.is_workspace_member(id));

create policy "owners can update workspaces"
on public.workspaces for update
using (public.workspace_role(id) = 'owner')
with check (public.workspace_role(id) = 'owner');

create policy "members can read workspace memberships"
on public.workspace_members for select
using (public.is_workspace_member(workspace_id));

create policy "owners can manage workspace memberships"
on public.workspace_members for all
using (public.workspace_role(workspace_id) = 'owner')
with check (public.workspace_role(workspace_id) = 'owner');

create policy "members can read items"
on public.items for select
using (public.is_workspace_member(workspace_id));

create policy "editors can create items"
on public.items for insert
with check (public.can_write_workspace(workspace_id));

create policy "editors can update items"
on public.items for update
using (public.can_write_workspace(workspace_id))
with check (public.can_write_workspace(workspace_id));

create policy "editors can delete items"
on public.items for delete
using (public.can_write_workspace(workspace_id));

create policy "members can read transactions"
on public.inventory_transactions for select
using (public.is_workspace_member(workspace_id));

create policy "owners can read invites"
on public.workspace_invites for select
using (public.workspace_role(workspace_id) = 'owner');

create index items_workspace_name_idx on public.items (workspace_id, name);
create index transactions_workspace_created_idx on public.inventory_transactions (workspace_id, created_at desc);
