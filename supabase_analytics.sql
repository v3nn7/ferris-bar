-- Run in Supabase SQL Editor (after supabase_telemetry.sql and supabase_first_run.sql):
-- https://supabase.com/dashboard/project/kdbryyhhnoyjpajunadi/sql/new
--
-- All views use `security_invoker = true` (PostgreSQL 15+) so underlying
-- Row Level Security (RLS) policies are always enforced for the caller.
-- Direct access is revoked from public/anon/authenticated and granted only
-- to service_role (SQL Editor / postgres retains full owner access).

-- 1) Daily event breakdown by event type and app version (UTC)
create or replace view public.v_daily_events
with (security_invoker = true) as
select
  (date_trunc('day', created_at at time zone 'UTC'))::date as event_date,
  event_type,
  app_version,
  count(*)::bigint as event_count,
  count(distinct nullif(os_version, ''))::bigint as distinct_os_count,
  min(created_at) as first_seen_at,
  max(created_at) as last_seen_at
from public.telemetry_events
group by 1, 2, 3
order by event_date desc, event_count desc, event_type asc;

-- 2) Top recurring errors / crashes / failures
create or replace view public.v_top_errors
with (security_invoker = true) as
select
  event_type,
  app_version,
  left(coalesce(nullif(btrim(message), ''), '(no message)'), 200) as error_message,
  count(*)::bigint as occurrence_count,
  count(distinct nullif(os_version, ''))::bigint as affected_os_count,
  min(created_at) as first_seen_at,
  max(created_at) as last_seen_at
from public.telemetry_events
where
  event_type ilike '%error%'
  or event_type ilike '%crash%'
  or event_type ilike '%fail%'
  or event_type ilike '%exception%'
group by 1, 2, 3
order by occurrence_count desc, last_seen_at desc;

-- 3) Computer-level retention summary anchored on public.first_runs
--    Joins telemetry_events when meta->>'computer_id' is present;
--    otherwise reports first-run metadata with 0 linked events.
create or replace view public.v_computer_retention
with (security_invoker = true) as
with linked_events as (
  select
    meta->>'computer_id' as computer_id,
    max(created_at) as last_event_at,
    count(*)::bigint as event_count
  from public.telemetry_events
  where meta ? 'computer_id'
    and nullif(btrim(meta->>'computer_id'), '') is not null
  group by 1
)
select
  fr.computer_id,
  (date_trunc('day', fr.first_run_at at time zone 'UTC'))::date as cohort_date,
  fr.first_run_at,
  fr.app_version as first_app_version,
  fr.os_version,
  fr.screen_res,
  coalesce(le.last_event_at, fr.first_run_at) as last_seen_at,
  coalesce(le.event_count, 0)::bigint as linked_event_count,
  greatest(
    0,
    floor(extract(epoch from (coalesce(le.last_event_at, fr.first_run_at) - fr.first_run_at)) / 86400.0)
  )::integer as days_retained,
  (coalesce(le.last_event_at, fr.first_run_at) >= fr.first_run_at + interval '1 day') as retained_d1,
  (coalesce(le.last_event_at, fr.first_run_at) >= fr.first_run_at + interval '7 days') as retained_d7,
  (coalesce(le.last_event_at, fr.first_run_at) >= fr.first_run_at + interval '30 days') as retained_d30
from public.first_runs fr
left join linked_events le
  on le.computer_id = fr.computer_id
order by fr.first_run_at desc;

-- Enforce least-privilege access on analytics views
revoke all on table
  public.v_daily_events,
  public.v_top_errors,
  public.v_computer_retention
from public, anon, authenticated;

grant select on table
  public.v_daily_events,
  public.v_top_errors,
  public.v_computer_retention
to service_role;

-- Optional performance index if telemetry_events begins including meta.computer_id:
-- create index if not exists idx_telemetry_events_computer_id
--   on public.telemetry_events ((meta->>'computer_id'))
--   where meta ? 'computer_id';
