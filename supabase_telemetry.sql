-- Run this once in Supabase SQL Editor:
-- https://supabase.com/dashboard/project/kdbryyhhnoyjpajunadi/sql/new

create table if not exists public.telemetry_events (
  id bigint generated always as identity primary key,
  created_at timestamptz not null default now(),
  app_version text not null,
  event_type text not null,
  message text,
  os_version text,
  meta jsonb not null default '{}'::jsonb
);

-- Index for fast recent logs & event filtering
create index if not exists idx_telemetry_events_created_at
  on public.telemetry_events (created_at desc);

create index if not exists idx_telemetry_events_event_type
  on public.telemetry_events (event_type);

-- Enable Row Level Security (RLS)
alter table public.telemetry_events enable row level security;

-- Allow anonymous/publishable clients to INSERT events only (no public SELECT/UPDATE/DELETE)
drop policy if exists "allow_anon_insert_telemetry" on public.telemetry_events;
create policy "allow_anon_insert_telemetry"
  on public.telemetry_events
  for insert
  to anon, authenticated
  with check (
    char_length(event_type) between 1 and 64
    and char_length(app_version) between 1 and 32
    and (message is null or char_length(message) <= 4000)
  );
