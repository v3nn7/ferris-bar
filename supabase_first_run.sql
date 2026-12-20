-- Run in Supabase SQL Editor:
-- https://supabase.com/dashboard/project/kdbryyhhnoyjpajunadi/sql/new

create table if not exists public.first_runs (
  id bigint generated always as identity primary key,
  install_id text not null unique,
  computer_id text not null unique,
  first_run_at timestamptz not null default now(),
  app_version text not null,
  os_version text,
  screen_res text,
  meta jsonb not null default '{}'::jsonb
);

-- If table already exists, add computer_id safely:
alter table public.first_runs
  add column if not exists computer_id text;

create index if not exists idx_first_runs_at
  on public.first_runs (first_run_at desc);

create index if not exists idx_first_runs_computer_id
  on public.first_runs (computer_id);

-- Enable Row Level Security (RLS)
alter table public.first_runs enable row level security;

-- Allow anonymous/publishable clients to INSERT first launch only (no public SELECT/UPDATE/DELETE)
drop policy if exists "allow_anon_insert_first_runs" on public.first_runs;
create policy "allow_anon_insert_first_runs"
  on public.first_runs
  for insert
  to anon, authenticated
  with check (
    char_length(install_id) between 8 and 128
    and char_length(computer_id) between 8 and 128
    and char_length(app_version) between 1 and 32
  );
