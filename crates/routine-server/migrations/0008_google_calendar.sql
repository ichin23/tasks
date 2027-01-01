-- Google Calendar bidirectional synchronization tables

CREATE TABLE IF NOT EXISTS google_calendar_account (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    account_email TEXT NOT NULL,
    access_token TEXT NOT NULL,
    refresh_token TEXT NOT NULL,
    token_expires_at TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    pull_enabled INTEGER NOT NULL DEFAULT 1,
    push_enabled INTEGER NOT NULL DEFAULT 1,
    push_mode TEXT NOT NULL DEFAULT 'single_calendar',
    default_push_calendar_id TEXT NULL,
    push_tasks INTEGER NOT NULL DEFAULT 1,
    push_courses INTEGER NOT NULL DEFAULT 1,
    push_habits INTEGER NOT NULL DEFAULT 1,
    push_fixed INTEGER NOT NULL DEFAULT 1,
    push_sleep INTEGER NOT NULL DEFAULT 0,
    last_sync_at TEXT NULL,
    last_sync_error TEXT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS google_oauth_states (
    state TEXT PRIMARY KEY NOT NULL,
    created_at TEXT NOT NULL,
    expires_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS google_calendars (
    calendar_id TEXT PRIMARY KEY NOT NULL,
    summary TEXT NOT NULL,
    background_color TEXT NULL,
    is_primary INTEGER NOT NULL DEFAULT 0,
    access_role TEXT NOT NULL DEFAULT 'reader',
    linity_owned INTEGER NOT NULL DEFAULT 0,
    pull_enabled INTEGER NOT NULL DEFAULT 0,
    sync_token TEXT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS google_project_calendar_maps (
    project_id TEXT PRIMARY KEY NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    google_calendar_id TEXT NOT NULL,
    auto_created INTEGER NOT NULL DEFAULT 0,
    is_explicit_override INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL
);

-- Deliberately NO FOREIGN KEY ON DELETE CASCADE on block_id:
-- apply_schedule_with_changeset wipes and reinserts time_blocks on every reschedule.
CREATE TABLE IF NOT EXISTS google_event_links (
    id TEXT PRIMARY KEY NOT NULL,
    block_id TEXT NULL,
    origin TEXT NOT NULL CHECK (origin IN ('google', 'linity')),
    reconcile_key TEXT NULL,
    google_calendar_id TEXT NOT NULL,
    google_event_id TEXT NOT NULL,
    google_etag TEXT NULL,
    google_updated_at TEXT NULL,
    local_payload_hash TEXT NOT NULL,
    local_updated_at TEXT NULL,
    pending_remote_update INTEGER NOT NULL DEFAULT 0,
    pending_remote_delete INTEGER NOT NULL DEFAULT 0,
    last_synced_at TEXT NOT NULL,
    UNIQUE(google_calendar_id, google_event_id)
);

CREATE INDEX IF NOT EXISTS idx_google_event_links_block_id ON google_event_links(block_id);
CREATE INDEX IF NOT EXISTS idx_google_event_links_reconcile_key ON google_event_links(reconcile_key);
