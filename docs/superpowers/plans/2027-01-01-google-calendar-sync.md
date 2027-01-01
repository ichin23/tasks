# Google Calendar Bidirectional Sync Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add native two-way Google Calendar synchronization to Linity (`routine-core`, `routine-server`, and `mobile-kmp`), prompted during Welcome Onboarding and fully configurable in Settings, supporting multi-calendar pull, bidirectional editing/deletion of Google-origin fixed events, and configurable outbound project separation (`single_calendar` vs `per_project` + manual project overrides).

**Architecture:** `routine-server` authenticates with Google Calendar API v3 via OAuth 2.0 (reusing `/oauth` already exposed on Tailscale Funnel `:443`/`:8443`), stores per-instance tokens, calendars, project mappings, and link state in SQLite (`0008_google_calendar.sql`), and runs a serialized `GoogleCalendarSyncer` (incremental `syncToken` pull on daemon tick + immediate/debounced outbound push reconciled via stable logical keys). Mobile KMP adds a 5th Welcome Onboarding step ("Google Agenda"), an Android deep-link OAuth return (`linity://oauth/google`), a Settings management section, and Edit/Delete actions for standalone fixed blocks.

**Tech Stack:** Rust (`axum`, `sqlx`/SQLite, `reqwest`, `sha2`, `chrono`, `tokio`, `uuid` — all already in workspace), Kotlin Multiplatform (`kotlinx.serialization`, `ktor`, Jetpack Compose Material 3 Expressive, Android `Intent.ACTION_VIEW` + `singleTop` deep link).

**Spec:** `docs/superpowers/specs/2027-01-01-google-calendar-sync-design.md`

## Global Constraints

- **No new heavy Rust dependencies:** reuse `reqwest`, `sha2`, `hex`, `url`, `rand`, `chrono`, `sqlx`, `tokio`, `uuid` already in `crates/routine-server/Cargo.toml`.
- **Backward-compatible wire formats:** do NOT change `TimeBlock` or `ScheduleOverview` JSON shapes; expose `read_only_block_ids` inside `GoogleCalendarStatus`.
- **No `ON DELETE CASCADE` on `google_event_links.block_id`:** `apply_schedule_with_changeset` runs `DELETE FROM time_blocks` on every reschedule.
- **No automatic `calendars.delete`:** switching `push_mode`, remapping projects, or disconnecting with `delete_pushed_events = true` deletes individual `linity_managed` events only.
- **Strict isolation per container:** all Google tokens, calendars, mappings, and sync state live inside each instance's SQLite DB; `GOOGLE_REDIRECT_URI` defaults to `{MCP_PUBLIC_BASE_URL}/oauth/google/callback` when unset.
- **Respect `auto_reschedule_enabled`:** pull-induced reschedules and `PATCH /api/v1/blocks/{id}` MUST go through `RoutineService::maybe_auto_reschedule`.
- **Graceful unconfigured experience:** when `GOOGLE_CLIENT_ID` / `GOOGLE_CLIENT_SECRET` / redirect URI are absent, onboarding and settings remain fully usable without errors.
- **UI copy in pt-BR** matching existing Linity tone and M3 Expressive components.

## Review Focus

1. **Reschedule UUID churn + link survival:** Running `reschedule()` wipes and reinserts `time_blocks`; `google_event_links` must survive and reconcile flexible `Task`/`Habit`/`Class`/`FixedRoutine` blocks in-place (`reconcile_key`) with 0 API calls when unchanged and `PATCH` (never delete+create) when moved → pinned in Task 2 & Task 4 tests.
2. **Offline edit/delete + conflict recovery on `origin = 'google'` blocks:** Editing or deleting a Google-origin block while Google API fails must persist `pending_remote_update` / `pending_remote_delete` and drain cleanly on the next sync (applying last-write-wins via `local_updated_at` vs remote `updated`) without resurrecting deleted events or silently losing edits → pinned in Task 4 tests.
3. **Pull/Push same-calendar anti-loop:** When a pulled calendar (e.g., `primary`) is also chosen as a push destination, events with `extendedProperties.private.linity_managed == "1"` must never be re-imported as duplicate locked Personal blocks → pinned in Task 4 tests.
4. **Read-only Google calendar guard:** `PATCH` or `DELETE` on a block pulled from a `reader`/`freeBusyReader` calendar must return `403 Forbidden` without mutating SQLite or queuing permanently failing remote retries → pinned in Task 5 tests.
5. **Mode switching (`per_project` → `single_calendar`) + explicit override preservation:** Switching back to `single_calendar` moves non-explicit auto-created project calendars' events back to `default_push_calendar_id`, preserves `is_explicit_override = 1` mappings, reuses prior `auto_created` calendar IDs if switched back to `per_project`, and never calls `calendars.delete` → pinned in Task 4 tests.

---

### Task 1: Core Models, SSE Event, and Server Config

**Files:**
- Create: `crates/routine-core/src/google_calendar.rs`
- Modify: `crates/routine-core/src/lib.rs:1-16`
- Modify: `crates/routine-core/src/api.rs:135-167`
- Modify: `crates/routine-desktop/src/app.rs` (exhaustive `SseEvent` match arm)
- Modify: `crates/routine-server/src/config.rs:1-218`
- Modify: `crates/routine-server/tests/*.rs` (any struct-literal `AppConfig` test builders)

**Interfaces:**
- Produces in `routine_core::google_calendar`:
  - `pub enum GooglePushMode { SingleCalendar, PerProject }` (`snake_case`, default `SingleCalendar`)
  - `pub struct GoogleCalendarEntry { pub calendar_id: String, pub summary: String, pub background_color: Option<String>, pub is_primary: bool, pub access_role: String, pub linity_owned: bool, pub pull_enabled: bool }`
  - `pub struct GoogleProjectCalendarMap { pub project_id: Uuid, pub google_calendar_id: String, pub auto_created: bool, pub is_explicit_override: bool }`
  - `pub struct GoogleCalendarSettings { pub enabled: bool, pub pull_enabled: bool, pub push_enabled: bool, pub push_mode: GooglePushMode, pub default_push_calendar_id: Option<String>, pub push_tasks: bool, pub push_courses: bool, pub push_habits: bool, pub push_fixed: bool, pub push_sleep: bool }`
  - `pub struct GoogleCalendarStatus { pub configured_on_server: bool, pub connected: bool, pub account_email: Option<String>, pub settings: GoogleCalendarSettings, pub calendars: Vec<GoogleCalendarEntry>, pub project_maps: Vec<GoogleProjectCalendarMap>, pub read_only_block_ids: Vec<Uuid>, pub last_sync_at: Option<DateTime<Utc>>, pub last_sync_error: Option<String> }`
  - `pub struct ProjectCalendarAssignment { pub project_id: Uuid, pub google_calendar_id: Option<String> }` (`None` clears explicit override; `Some("__auto__")` requests auto-created `"Linity · <Projeto>"` with `is_explicit_override = true`; other `Some(id)` maps to existing calendar with `is_explicit_override = true`)
  - `pub struct UpdateGoogleCalendarSettingsRequest` (all optional fields + `pull_calendar_ids: Option<Vec<String>>`, `project_maps: Option<Vec<ProjectCalendarAssignment>>`)
  - `pub struct GoogleSyncSummary { pub pulled_upserted: u32, pub pulled_deleted: u32, pub pushed_created: u32, pub pushed_updated: u32, pub pushed_deleted: u32, pub calendar_count: u32, pub synced_at: DateTime<Utc> }`
  - `pub struct UpdateTimeBlockRequest { pub title: Option<String>, pub date_local: Option<String>, pub start_hhmm: Option<String>, pub end_hhmm: Option<String>, pub kind: Option<BlockKind> }`
  - `pub fn is_writable_access_role(access_role: &str) -> bool` (`matches!(role, "owner" | "writer")`)
  - `pub fn google_color_id_for_block(kind: BlockKind, color_token: Option<&str>) -> &'static str` (deterministic `"1"`..=`"11"`)
  - `pub fn compute_reconcile_key(block: &TimeBlock, occurrence_index: usize, tz_offset_minutes: i32) -> String`
- Produces in `routine_core::api::SseEvent`:
  - `GoogleCalendarUpdated { connected: bool, account_email: Option<String>, last_sync_at: Option<DateTime<Utc>>, last_sync_error: Option<String> }`
- Produces in `routine_server::config::AppConfig`:
  - Fields: `google_client_id: String`, `google_client_secret: String`, `google_redirect_uri: Option<String>`, `google_sync_interval_secs: u64`, `google_sync_past_days: i64`, `google_sync_future_days: i64`
  - Methods: `pub fn resolved_google_redirect_uri(&self) -> Option<String>`, `pub fn is_google_calendar_configured(&self) -> bool`

- [ ] **Step 1: Write failing unit tests in `crates/routine-core/src/google_calendar.rs` and `crates/routine-server/src/config.rs`**

```rust
// crates/routine-core/src/google_calendar.rs (tests)
#[test]
fn defaults_match_spec() {
    let s = GoogleCalendarSettings::default();
    assert!(s.enabled && s.pull_enabled && s.push_enabled);
    assert_eq!(s.push_mode, GooglePushMode::SingleCalendar);
    assert!(s.push_tasks && s.push_courses && s.push_habits && s.push_fixed);
    assert!(!s.push_sleep);
}

#[test]
fn writable_access_roles_exclude_reader() {
    assert!(is_writable_access_role("owner"));
    assert!(is_writable_access_role("writer"));
    assert!(!is_writable_access_role("reader"));
    assert!(!is_writable_access_role("freeBusyReader"));
}

#[test]
fn reconcile_key_is_stable_for_each_block_kind() {
    // fixed (ref_id=None) -> "fixed:{block.id}"
    // task -> "task:{ref_id}:{index}"
    // habit -> "habit:{ref_id}:{iso_year}-W{iso_week:02}:{index}"
    // class -> "class:{ref_id}:{start_at.to_rfc3339()}"
    // routine (Work/Sleep/Personal with ref_id) -> "routine:{ref_id}:{local_date}"
}
```

```rust
// crates/routine-server/src/config.rs (tests)
#[test]
fn google_redirect_uri_falls_back_to_mcp_public_base_url() {
    let mut cfg = sample_config("ntfy", "", "");
    cfg.mcp_public_base_url = Some("https://box.tail.ts.net:8443".into());
    cfg.google_client_id = "cid".into();
    cfg.google_client_secret = "csec".into();
    assert_eq!(
        cfg.resolved_google_redirect_uri().as_deref(),
        Some("https://box.tail.ts.net:8443/oauth/google/callback")
    );
    assert!(cfg.is_google_calendar_configured());
}
```

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test -p routine-core google_calendar && cargo test -p routine-server config::tests`
Expected: FAIL (module/fields not defined).

- [ ] **Step 3: Implement `google_calendar.rs`, `SseEvent::GoogleCalendarUpdated`, desktop match arm, and `AppConfig` fields**

- Export `pub mod google_calendar; pub use google_calendar::*;` in `crates/routine-core/src/lib.rs`.
- Add `SseEvent::GoogleCalendarUpdated` in `crates/routine-core/src/api.rs` and handle it in `crates/routine-desktop/src/app.rs` (ignore or trigger overview refresh if connected).
- Parse `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `GOOGLE_REDIRECT_URI`, `GOOGLE_SYNC_INTERVAL_SECONDS` (default `180`, `.max(30)`), `GOOGLE_SYNC_PAST_DAYS` (default `7`, `.clamp(1, 90)`), `GOOGLE_SYNC_FUTURE_DAYS` (default `30`, `.clamp(1, 180)`) in `AppConfig::from_env()`.
- Update any struct literals of `AppConfig` in `crates/routine-server/tests/*.rs`.

- [ ] **Step 4: Run workspace tests to verify compilation and pass**

Run: `cargo test -p routine-core && cargo test -p routine-desktop && cargo test -p routine-server config::tests`
Expected: PASS, 0 warnings.

- [ ] **Step 5: Commit**

```bash
git add crates/routine-core crates/routine-desktop crates/routine-server/src/config.rs crates/routine-server/tests
git commit -m "feat(core,config): add Google Calendar models, SSE event and server config"
```

---

### Task 2: SQLite Migration `0008_google_calendar.sql` & DB Layer

**Files:**
- Create: `crates/routine-server/migrations/0008_google_calendar.sql`
- Create: `crates/routine-server/src/db/google_calendar.rs`
- Modify: `crates/routine-server/src/db/mod.rs` (declare `mod google_calendar;`, add `get_time_block` / `update_time_block`)

**Interfaces:**
- Consumes: `routine_core::google_calendar::*`, `routine_core::{BlockKind, TimeBlock}`
- Produces on `Database`:
  - `pub struct GoogleAccountRow { pub account_email: String, pub access_token: String, pub refresh_token: String, pub token_expires_at: DateTime<Utc>, pub settings: GoogleCalendarSettings, pub last_sync_at: Option<DateTime<Utc>>, pub last_sync_error: Option<String>, pub updated_at: DateTime<Utc> }`
  - `pub struct GoogleCalendarRow { pub entry: GoogleCalendarEntry, pub sync_token: Option<String> }`
  - `pub struct GoogleEventLinkRow { pub id: Uuid, pub block_id: Option<Uuid>, pub origin: String, pub reconcile_key: Option<String>, pub google_calendar_id: String, pub google_event_id: String, pub google_etag: Option<String>, pub google_updated_at: Option<DateTime<Utc>>, pub local_payload_hash: String, pub local_updated_at: Option<DateTime<Utc>>, pub pending_remote_update: bool, pub pending_remote_delete: bool, pub last_synced_at: DateTime<Utc> }`
  - `pub async fn get_time_block(&self, block_id: Uuid) -> Result<Option<TimeBlock>>`
  - `pub async fn update_time_block(&self, block: &TimeBlock) -> Result<bool>`
  - `pub async fn create_google_oauth_state(&self, state: &str, expires_at: DateTime<Utc>) -> Result<()>`
  - `pub async fn consume_google_oauth_state(&self, state: &str, now: DateTime<Utc>) -> Result<bool>`
  - `pub async fn get_google_account(&self) -> Result<Option<GoogleAccountRow>>`
  - `pub async fn upsert_google_account_tokens(&self, email: &str, access_token: &str, refresh_token: &str, token_expires_at: DateTime<Utc>) -> Result<GoogleAccountRow>`
  - `pub async fn update_google_access_token(&self, access_token: &str, refresh_token: Option<&str>, token_expires_at: DateTime<Utc>) -> Result<()>`
  - `pub async fn update_google_sync_state(&self, last_sync_at: Option<DateTime<Utc>>, last_sync_error: Option<&str>) -> Result<()>`
  - `pub async fn update_google_calendar_settings(&self, req: &UpdateGoogleCalendarSettingsRequest) -> Result<Option<GoogleAccountRow>>`
  - `pub async fn set_google_default_push_calendar(&self, calendar_id: &str) -> Result<()>`
  - `pub async fn upsert_google_calendars(&self, entries: &[GoogleCalendarEntry], default_select_primary: bool) -> Result<()>`
  - `pub async fn list_google_calendars(&self) -> Result<Vec<GoogleCalendarRow>>`
  - `pub async fn set_google_pull_calendars(&self, pull_calendar_ids: &[String]) -> Result<Vec<String>>` (returns calendar IDs that were **deselected**)
  - `pub async fn set_google_calendar_sync_token(&self, calendar_id: &str, sync_token: Option<&str>) -> Result<()>`
  - `pub async fn list_google_project_maps(&self) -> Result<Vec<GoogleProjectCalendarMap>>`
  - `pub async fn upsert_google_project_map(&self, map: &GoogleProjectCalendarMap) -> Result<()>`
  - `pub async fn delete_google_project_map(&self, project_id: Uuid) -> Result<()>`
  - `pub async fn list_google_event_links(&self) -> Result<Vec<GoogleEventLinkRow>>`
  - `pub async fn find_google_link_by_block_id(&self, block_id: Uuid) -> Result<Option<GoogleEventLinkRow>>`
  - `pub async fn find_google_link_by_remote(&self, calendar_id: &str, event_id: &str) -> Result<Option<GoogleEventLinkRow>>`
  - `pub async fn upsert_google_event_link(&self, link: &GoogleEventLinkRow) -> Result<()>`
  - `pub async fn mark_google_link_pending_update(&self, block_id: Uuid, local_updated_at: DateTime<Utc>) -> Result<bool>`
  - `pub async fn mark_google_link_pending_delete(&self, block_id: Uuid) -> Result<Option<GoogleEventLinkRow>>`
  - `pub async fn delete_google_event_link(&self, link_id: Uuid) -> Result<()>`
  - `pub async fn purge_local_pulled_calendar_data(&self, calendar_id: &str, from_utc: DateTime<Utc>) -> Result<u32>` (deletes future `origin = 'google'` `time_blocks` + all `origin = 'google'` links for `calendar_id` and clears its `sync_token`, WITHOUT setting `pending_remote_delete`)
  - `pub async fn is_block_from_read_only_google_calendar(&self, block_id: Uuid) -> Result<bool>`
  - `pub async fn list_read_only_google_block_ids(&self) -> Result<Vec<Uuid>>`
  - `pub async fn clear_google_calendar_connection(&self, remove_future_pulled_blocks: bool, now: DateTime<Utc>) -> Result<()>`

- [ ] **Step 1: Write failing DB tests in `crates/routine-server/src/db/google_calendar.rs`**

```rust
#[tokio::test]
async fn google_event_links_survive_apply_schedule_with_changeset() {
    // Insert locked TimeBlock + google_event_links row.
    // Call db.apply_schedule_with_changeset("test", "replan", &[block]).await.
    // Assert find_google_link_by_block_id(block.id) is STILL Some(_).
}

#[tokio::test]
async fn oauth_state_is_single_use_and_rejects_expired() {
    // create valid state -> first consume true, second consume false.
    // create expired state -> consume false.
}

#[tokio::test]
async fn purge_local_pulled_calendar_removes_future_blocks_without_remote_delete_tombstone() {
    // Insert past + future google-origin blocks & links for cal_a + future block for cal_b.
    // Call purge_local_pulled_calendar_data("cal_a", now).
    // Assert future cal_a block deleted, past cal_a block preserved, cal_b untouched,
    // no cal_a links left with pending_remote_delete, cal_a sync_token cleared.
}
```

- [ ] **Step 2: Run DB tests to verify failure**

Run: `cargo test -p routine-server db::google_calendar`
Expected: FAIL (module not defined).

- [ ] **Step 3: Create `0008_google_calendar.sql` and implement `db/google_calendar.rs` + `get_time_block`/`update_time_block`**

- Copy the exact 5-table schema from Spec §4.3 (ensuring `google_event_links.block_id` has NO `FOREIGN KEY ... ON DELETE CASCADE`, and `google_project_calendar_maps` includes `is_explicit_override INTEGER NOT NULL DEFAULT 0`).
- In `set_google_pull_calendars`, wrap updates in a transaction: never allow `linity_owned = 1` calendars to be marked `pull_enabled = 1`; clear `sync_token` for newly enabled calendars; return IDs of newly deselected calendars so the caller can invoke `purge_local_pulled_calendar_data`.
- In `update_google_calendar_settings`, use atomic transactional `COALESCE` updates (matching `db/settings.rs` pattern).

- [ ] **Step 4: Run DB tests to verify pass**

Run: `cargo test -p routine-server db::google_calendar`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/routine-server/migrations/0008_google_calendar.sql crates/routine-server/src/db
git commit -m "feat(server): add SQLite migration and DB layer for Google Calendar sync"
```

---

### Task 3: Google Calendar API Client Trait & Reqwest Implementation

**Files:**
- Create: `crates/routine-server/src/google_calendar/mod.rs`
- Create: `crates/routine-server/src/google_calendar/client.rs`
- Modify: `crates/routine-server/src/lib.rs` (add `pub mod google_calendar;`)

**Interfaces:**
- Produces in `crate::google_calendar::client`:
  - `pub enum GoogleApiError { Unauthorized(String), InvalidGrant(String), Gone410, NotFound404, Forbidden403(String), Other(String) }`
  - `pub struct OAuthTokenResponse { pub access_token: String, pub refresh_token: Option<String>, pub expires_in: i64 }`
  - `pub struct RemoteCalendar { pub id: String, pub summary: String, pub background_color: Option<String>, pub primary: bool, pub access_role: String }`
  - `pub struct RemoteEvent { pub id: String, pub status: String, pub summary: Option<String>, pub start_dt: Option<DateTime<Utc>>, pub end_dt: Option<DateTime<Utc>>, pub is_all_day: bool, pub etag: Option<String>, pub updated: Option<DateTime<Utc>>, pub linity_managed: bool, pub linity_origin: Option<String>, pub linity_block_id: Option<String> }`
  - `pub struct RemoteEventsPage { pub events: Vec<RemoteEvent>, pub next_sync_token: Option<String> }`
  - `pub struct UpsertRemoteEventRequest { pub summary: String, pub start_at: DateTime<Utc>, pub end_at: DateTime<Utc>, pub color_id: Option<String>, pub linity_managed: bool, pub linity_origin: Option<String>, pub linity_block_id: Option<Uuid> }`
  - `pub struct ListEventsQuery { pub time_min: Option<DateTime<Utc>>, pub time_max: Option<DateTime<Utc>>, pub sync_token: Option<String> }`
  - `#[async_trait] pub trait GoogleCalendarApi: Send + Sync` with methods:
    - `exchange_code(&self, client_id: &str, client_secret: &str, redirect_uri: &str, code: &str) -> Result<OAuthTokenResponse, GoogleApiError>`
    - `refresh_access_token(&self, client_id: &str, client_secret: &str, refresh_token: &str) -> Result<OAuthTokenResponse, GoogleApiError>`
    - `get_userinfo_email(&self, access_token: &str) -> Result<String, GoogleApiError>`
    - `list_calendars(&self, access_token: &str) -> Result<Vec<RemoteCalendar>, GoogleApiError>`
    - `create_calendar(&self, access_token: &str, summary: &str, time_zone: &str) -> Result<RemoteCalendar, GoogleApiError>`
    - `list_events(&self, access_token: &str, calendar_id: &str, query: &ListEventsQuery) -> Result<RemoteEventsPage, GoogleApiError>` (handles pagination via `pageToken` internally!)
    - `get_event(&self, access_token: &str, calendar_id: &str, event_id: &str) -> Result<RemoteEvent, GoogleApiError>`
    - `create_event(&self, access_token: &str, calendar_id: &str, req: &UpsertRemoteEventRequest) -> Result<RemoteEvent, GoogleApiError>`
    - `patch_event(&self, access_token: &str, calendar_id: &str, event_id: &str, req: &UpsertRemoteEventRequest) -> Result<RemoteEvent, GoogleApiError>`
    - `delete_event(&self, access_token: &str, calendar_id: &str, event_id: &str) -> Result<(), GoogleApiError>`
  - `pub struct ReqwestGoogleCalendarClient` implementing `GoogleCalendarApi`
  - `pub fn build_google_oauth_url(client_id: &str, redirect_uri: &str, state: &str) -> Result<String>`

- [ ] **Step 1: Write failing unit tests in `crates/routine-server/src/google_calendar/client.rs`**

```rust
#[test]
fn oauth_url_includes_offline_consent_and_calendar_scope() {
    let url = build_google_oauth_url("cid-123", "https://h.ts.net/oauth/google/callback", "st-1").unwrap();
    assert!(url.contains("access_type=offline"));
    assert!(url.contains("prompt=consent"));
    assert!(url.contains("state=st-1"));
    assert!(url.contains("calendar"));
}

#[test]
fn parses_all_day_vs_timed_and_extended_properties() {
    // JSON with start.date -> is_all_day == true, start_dt == None
    // JSON with start.dateTime + extendedProperties.private.linity_managed = "1" -> is_all_day == false, linity_managed == true
}

#[test]
fn maps_google_http_error_statuses_precisely() {
    // 410 -> Gone410, 404 -> NotFound404, 403 -> Forbidden403, 400 + "invalid_grant" -> InvalidGrant
}
```

- [ ] **Step 2: Run client tests to verify failure**

Run: `cargo test -p routine-server google_calendar::client`
Expected: FAIL (module not found).

- [ ] **Step 3: Implement `google_calendar/mod.rs` and `google_calendar/client.rs`**

- Use `url::Url::parse_with_params` for OAuth URL and URL-encode `calendar_id` / `event_id` path segments (Google calendar IDs contain `@` and `#`, e.g. `user@gmail.com` or `pt.brazilian#holiday@group.v.calendar.google.com`!).
- Loop `pageToken` inside `list_events` until all pages are accumulated and capture the final `nextSyncToken`.
- Pass `singleEvents=true` ONLY on full-window queries (never combined with `syncToken`, since Google Calendar API remembers `singleEvents=true` inside the `syncToken` and rejects conflicting params).
- When building `patch_event` payload for `origin = 'google'` events (`linity_managed == false`), do NOT attach `extendedProperties.private.linity_managed = "1"` so the event stays recognized as Google-origin.

- [ ] **Step 4: Run client tests to verify pass**

Run: `cargo test -p routine-server google_calendar::client`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/routine-server/src/lib.rs crates/routine-server/src/google_calendar
git commit -m "feat(server): add Google Calendar API v3 client trait and Reqwest implementation"
```

---

### Task 4: Bidirectional Sync Engine (`GoogleCalendarSyncer`)

**Files:**
- Create: `crates/routine-server/src/google_calendar/sync.rs`
- Modify: `crates/routine-server/src/google_calendar/mod.rs` (export `sync` & `GoogleCalendarSyncer`)

**Interfaces:**
- Consumes: `crate::db::Database`, `crate::service::RoutineService`, `crate::google_calendar::client::*`, `routine_core::google_calendar::*`
- Produces: `pub struct GoogleCalendarSyncer` (`Clone`) with:
  - `pub fn new(service: RoutineService, api: Arc<dyn GoogleCalendarApi>) -> Self`
  - `pub async fn status(&self) -> Result<GoogleCalendarStatus>`
  - `pub async fn create_auth_url(&self) -> Result<(String, String)>`
  - `pub async fn complete_oauth_callback(&self, code: &str, state: &str) -> Result<GoogleCalendarStatus>`
  - `pub async fn refresh_calendars(&self) -> Result<GoogleCalendarStatus>`
  - `pub async fn update_settings(&self, req: UpdateGoogleCalendarSettingsRequest) -> Result<GoogleCalendarStatus>`
  - `pub async fn sync_now(&self) -> Result<(GoogleSyncSummary, GoogleCalendarStatus)>`
  - `pub async fn sync_block_updated(&self, block_id: Uuid) -> Result<()>`
  - `pub async fn sync_block_deleted(&self, block_id: Uuid) -> Result<()>`
  - `pub fn notify_background_push(&self)`
  - `pub async fn push_only_serialized(&self) -> Result<GoogleSyncSummary>`
  - `pub async fn disconnect(&self, delete_pushed_events: bool, remove_pulled_blocks: bool) -> Result<GoogleCalendarStatus>`
  - `pub fn spawn_background_workers(&self)` (periodic full sync ticker using `config.google_sync_interval_secs` + debounced `Notify` push worker with ~1.5s coalesce window)

- [ ] **Step 1: Write failing sync engine tests in `crates/routine-server/src/google_calendar/sync.rs` with an in-memory `MockGoogleCalendarApi`**

Cover all 7 critical behaviors (including all 4 Review Focus engine items):
1. `pull_creates_locked_blocks_ignores_all_day_and_handles_410_gone`: timed event creates locked `Personal` block; all-day event skipped; `410 Gone` clears `sync_token` and falls back to full sync; `maybe_auto_reschedule` called only when `auto_reschedule_enabled == true`.
2. `anti_loop_never_reimports_linity_managed_events_on_same_calendar`: pull + push both target `primary`; pushed `Task` has `linity_managed = "1"`; subsequent pull imports 0 duplicate blocks.
3. `reschedule_uuid_churn_reconciles_in_place_without_delete_create`: push a Task block, run `service.reschedule()` (new UUID, same slot → 0 API calls; shifted slot → 1 `patch_event`, 0 `delete_event`, 0 `create_event`).
4. `push_mode_per_project_vs_single_calendar_preserves_explicit_overrides_and_never_deletes_calendars`: in `PerProject`, auto-creates `"Linity · Projeto A"` & `"Linity · Projeto B"`; add explicit override for Projeto B; switch to `SingleCalendar` → Projeto A's event moves to `"Linity"`, Projeto B stays in its explicit calendar; switch back to `PerProject` → reuses Projeto A's stored calendar ID (no duplicate calendar created); `delete_calendar` does not exist / never called.
5. `offline_edit_and_delete_on_google_origin_block_drain_with_last_write_wins`:
   - Delete while mock returns network error → `pending_remote_delete = 1`; next pull does NOT resurrect block; when mock recovers, Phase 0 deletes remotely and clears link.
   - Edit while mock fails → `pending_remote_update = 1`; when mock recovers with older `remote.updated`, Phase 0 pushes local edit; when mock recovers with newer `remote.updated`, Phase 0 clears pending flag and Phase 1 applies remote's newer version.
6. `deselecting_pull_calendar_purges_local_future_blocks_without_touching_google`: uncheck `cal_work` in `update_settings` → future local blocks removed, 0 `delete_event` calls on mock; toggling global `pull_enabled = false` keeps existing blocks.
7. `invalid_grant_sets_last_sync_error_and_emits_sse`: mock returns `InvalidGrant` on refresh → `last_sync_error` populated in PT-BR, no panic, `GoogleCalendarUpdated` SSE emitted.

- [ ] **Step 2: Run sync tests to verify failure**

Run: `cargo test -p routine-server google_calendar::sync`
Expected: FAIL (module not defined).

- [ ] **Step 3: Implement `GoogleCalendarSyncer` in `crates/routine-server/src/google_calendar/sync.rs`**

- Serialize all remote sync operations with `sync_lock: Arc<tokio::sync::Mutex<()>>`.
- Compute `local_payload_hash` using `sha2::Sha256` hex over `(calendar_id, title, start_at.timestamp(), end_at.timestamp(), color_id, status)`.
- Handle `ProjectCalendarAssignment`: `google_calendar_id == None` deletes explicit override (or marks `is_explicit_override = false` while retaining `auto_created` calendar ID if any); `Some("__auto__")` creates `"Linity · {project.name}"` if not yet created and sets `is_explicit_override = true`; `Some(existing_id)` sets `auto_created = false, is_explicit_override = true`.
- In `complete_oauth_callback`: save tokens, fetch calendars, pre-check primary for pull if no calendars were previously configured, do NOT run outbound push yet (let onboarding/user confirm settings first), emit `SseEvent::GoogleCalendarUpdated`.
- In `disconnect`: if `delete_pushed_events == true`, delete all `origin = 'linity'` linked events from Google (ignoring 404/410) before clearing DB tables; never delete Google calendars.

- [ ] **Step 4: Run sync tests to verify pass**

Run: `cargo test -p routine-server google_calendar::sync`
Expected: PASS (all 7 tests green).

- [ ] **Step 5: Commit**

```bash
git add crates/routine-server/src/google_calendar
git commit -m "feat(server): implement bidirectional Google Calendar sync engine"
```

---

### Task 5: HTTP Routes, Block `PATCH`, Agent/MCP Tool, Daemon Wiring & Deploy Docs

**Files:**
- Create: `crates/routine-server/src/http/google_calendar.rs`
- Modify: `crates/routine-server/src/http/mod.rs` (`AppState.google_sync`, mount `/integrations/google`, `/oauth/google/callback`, add `PATCH /blocks/{id}`, wire read-only guard + sync hooks on `POST /blocks/fixed`, `DELETE /blocks/{id}`, `POST /reschedule`, `POST /undo`)
- Modify: `crates/routine-server/src/service.rs` (helper or notification hook on `reschedule`/`undo_last`)
- Modify: `crates/routine-server/src/agent/mod.rs` (add `update_fixed_event` tool, wire `delete_fixed_event` & `schedule_fixed_event` to `GoogleCalendarSyncer` + read-only guard)
- Modify: `crates/routine-server/src/main.rs` (instantiate `ReqwestGoogleCalendarClient` + `GoogleCalendarSyncer`, call `spawn_background_workers`)
- Modify: `.env.example`, `.env.p2.example`, `docs/deployment-home-server.md`
- Create: `crates/routine-server/tests/google_calendar_integration_test.rs`

**Interfaces:**
- Consumes: `GoogleCalendarSyncer`, `UpdateTimeBlockRequest`, `UpdateGoogleCalendarSettingsRequest`
- Produces HTTP endpoints:
  - `GET /api/v1/integrations/google/status`
  - `POST /api/v1/integrations/google/auth-url`
  - `PATCH /api/v1/integrations/google/settings`
  - `POST /api/v1/integrations/google/calendars/refresh`
  - `POST /api/v1/integrations/google/sync`
  - `POST /api/v1/integrations/google/disconnect`
  - `GET /oauth/google/callback` (public under `/oauth`)
  - `PATCH /api/v1/blocks/{id}` (400 if `ref_id.is_some()`, 403 if read-only Google calendar, 404 if missing)
  - `DELETE /api/v1/blocks/{id}` (403 if read-only Google calendar; tombstones & deletes remote link)
- Produces MCP/Agent tool: `update_fixed_event(block_id, title?, date_local?, start_hhmm?, end_hhmm?, kind?)`

- [ ] **Step 1: Write failing integration tests in `crates/routine-server/tests/google_calendar_integration_test.rs`**

Cover:
1. `status_returns_unconfigured_when_env_missing_and_auth_url_returns_400`
2. `oauth_auth_url_and_callback_connects_account_and_renders_deep_link_html` (also asserts replayed `state` returns 400)
3. `patch_and_delete_block_propagate_to_google_and_enforce_standalone_and_readonly_guards`:
   - `PATCH /api/v1/blocks/{task_block_id}` (`ref_id.is_some()`) → `400 Bad Request`
   - `PATCH` and `DELETE` on block from `access_role = "reader"` calendar → `403 Forbidden`, DB untouched, 0 remote calls
   - `PATCH` on writable Google-origin block → `200`, updates DB and calls `patch_event` on mock
   - `DELETE` on writable Google-origin block → `200`, deletes DB block and calls `delete_event` on mock
4. `settings_patch_and_manual_sync_endpoint_end_to_end` (update pull calendars + `per_project` mode + `POST /sync` returns accurate `GoogleSyncSummary`)
5. `disconnect_with_delete_pushed_events_clears_remote_events_and_account`
6. `agent_update_fixed_event_tool_updates_google_block`

- [ ] **Step 2: Run integration tests to verify failure**

Run: `cargo test -p routine-server --test google_calendar_integration_test`
Expected: FAIL (routes/fields not defined).

- [ ] **Step 3: Implement HTTP routes, `PATCH /blocks/{id}`, `update_fixed_event`, `main.rs` wiring, and update `.env` templates & deployment guide**

- Add optional `google_sync: Option<GoogleCalendarSyncer>` (or always-present `GoogleCalendarSyncer` with `ReqwestGoogleCalendarClient` in prod and mockable constructor for tests) on `AppState` and `PersonalAgent` so existing integration tests require minimal/clean wiring.
- In `GET /oauth/google/callback`: render self-contained HTML page redirecting to `linity://oauth/google?status=ok` (or `?status=error&reason=...`) with a visible fallback button and PT-BR copy.
- Document Google Cloud Console OAuth setup (1 shared credential, 2 redirect URIs `:443` and `:8443`, Production mode tip to avoid 7-day token expiry) in `docs/deployment-home-server.md`, `.env.example`, and `.env.p2.example`.

- [ ] **Step 4: Run full Rust workspace test suite**

Run: `cargo test --workspace`
Expected: ALL tests pass (including all 6 new integration tests), 0 warnings.

- [ ] **Step 5: Commit**

```bash
git add crates/routine-server .env.example .env.p2.example docs/deployment-home-server.md
git commit -m "feat(server): expose Google Calendar HTTP/OAuth routes, PATCH blocks, MCP tool and docs"
```

---

### Task 6: Mobile Shared Layer (`mobile-kmp/shared`) — Models, API Client, Repository & SSE

**Files:**
- Create: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/GoogleCalendarModels.kt`
- Modify: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/Models.kt` (add `SseEvent.GoogleCalendarUpdated`)
- Modify: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/network/RoutineApiClient.kt`
- Modify: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/state/RoutineRepository.kt`
- Create: `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/GoogleCalendarModelsTest.kt`

**Interfaces:**
- Produces in `com.pedro.routine.model`:
  - `enum class GooglePushMode { SINGLE_CALENDAR, PER_PROJECT }` (`@SerialName("single_calendar")` / `"per_project"`)
  - `data class GoogleCalendarEntry`, `GoogleProjectCalendarMap`, `GoogleCalendarSettings`, `GoogleCalendarStatus`, `ProjectCalendarAssignment`, `UpdateGoogleCalendarSettingsRequest`, `GoogleAuthUrlResponse`, `GoogleSyncSummary`, `DisconnectGoogleCalendarRequest`, `UpdateTimeBlockRequest`
  - `fun TimeBlock.canEditOrDeleteDirectly(readOnlyBlockIds: Set<String>): Boolean` (`refId == null && id !in readOnlyBlockIds`)
  - `fun TimeBlock.isGoogleReadOnly(readOnlyBlockIds: Set<String>): Boolean` (`id in readOnlyBlockIds`)
  - `fun List<GoogleCalendarEntry>.pullableCalendars(): List<GoogleCalendarEntry>` (`filter { !it.linityOwned }`)
  - `fun List<GoogleCalendarEntry>.writableCalendars(): List<GoogleCalendarEntry>` (`filter { it.accessRole == "owner" || it.accessRole == "writer" }`)
- Produces on `RoutineApiClient`:
  - `suspend fun googleCalendarStatus(): GoogleCalendarStatus`
  - `suspend fun createGoogleAuthUrl(): GoogleAuthUrlResponse`
  - `suspend fun updateGoogleCalendarSettings(req: UpdateGoogleCalendarSettingsRequest): GoogleCalendarStatus`
  - `suspend fun refreshGoogleCalendars(): GoogleCalendarStatus`
  - `suspend fun syncGoogleCalendarNow(): GoogleSyncSummary`
  - `suspend fun disconnectGoogleCalendar(req: DisconnectGoogleCalendarRequest): GoogleCalendarStatus`
  - `suspend fun updateTimeBlock(blockId: String, req: UpdateTimeBlockRequest): TimeBlock`
  - `suspend fun deleteTimeBlock(blockId: String)`
- Produces on `RoutineUiState` & `RoutineStore`:
  - `googleCalendarStatus: GoogleCalendarStatus? = null`, `isSyncingGoogleCalendar: Boolean = false`
  - `refreshGoogleCalendarStatus()`, `requestGoogleAuthUrl(onUrlReady: (String) -> Unit)`, `updateGoogleCalendarSettings(req, syncAfter = false)`, `refreshGoogleCalendars()`, `syncGoogleCalendarNow()`, `disconnectGoogleCalendar(deletePushedEvents, removePulledBlocks)`, `updateFixedBlock(blockId, title, dateLocal, startHhmm, endHhmm)`, `deleteFixedBlock(blockId)`

- [ ] **Step 1: Write failing unit tests in `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/GoogleCalendarModelsTest.kt`**

```kotlin
@Test
fun deserializesStatusAndFiltersPullableWritableCalendars() {
    // Parse GoogleCalendarStatus JSON with linity_owned, owner, reader calendars + read_only_block_ids.
    // Assert pullableCalendars excludes linity_owned; writableCalendars excludes reader.
}

@Test
fun canEditOrDeleteDirectlyAllowsStandaloneWritableAndBlocksReadOnlyOrLinkedBlocks() {
    // refId=null & not in readOnly -> true
    // refId=null & in readOnly -> false
    // refId="task-1" -> false
}

@Test
fun parsesGoogleCalendarUpdatedSseEvent() {
    // Verify SseEvent.GoogleCalendarUpdated deserializes cleanly from backend JSON shape.
}
```

- [ ] **Step 2: Run shared JVM tests to verify failure**

Run: `cd mobile-kmp && ./gradlew :shared:jvmTest` *(needs `BypassSandbox: true` due to `~/.gradle` lock)*
Expected: FAIL (classes not found).

- [ ] **Step 3: Implement `GoogleCalendarModels.kt`, `SseEvent.GoogleCalendarUpdated`, `RoutineApiClient` methods, and `RoutineStore` state/actions**

- Keep `refreshAll()` resilient: fetch `googleCalendarStatus()` inside `runCatching` so older servers without the endpoint don't break app startup.
- On `SseEvent.GoogleCalendarUpdated`, refresh `googleCalendarStatus` and overview in `RoutineStore`.
- Handle `403`/`400` server error bodies cleanly in `banner` feedback.

- [ ] **Step 4: Run shared JVM tests to verify pass**

Run: `cd mobile-kmp && ./gradlew :shared:jvmTest`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add mobile-kmp/shared
git commit -m "feat(mobile-shared): add Google Calendar models, API client, store actions and SSE"
```

---

### Task 7: Mobile Onboarding Step 4 ("Google Agenda") & Android Deep-Link OAuth Flow

**Files:**
- Modify: `mobile-kmp/androidApp/src/main/AndroidManifest.xml` (add `linity://oauth/google` intent-filter on `MainActivity`)
- Modify: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/MainActivity.kt` (consume `linity://oauth/google` deep link + provide `onOpenExternalUrl`)
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt` (plumb `onOpenExternalUrl` and Google Calendar callbacks to `WelcomeOnboardingScreen`)
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WelcomeOnboardingScreen.kt` (expand from 4 to 5 steps, adding Step 4: **Google Agenda**)

**Interfaces:**
- Consumes: `RoutineUiState.googleCalendarStatus`, `RoutineStore.requestGoogleAuthUrl`, `updateGoogleCalendarSettings`, `syncGoogleCalendarNow`, `refreshGoogleCalendarStatus`
- Produces:
  - Android deep link handler for `linity://oauth/google?status=ok|error&reason=...` triggering `store.refreshGoogleCalendarStatus()` (and showing feedback banner on error)
  - 5-step `WelcomeOnboardingScreen`: `0=Servidor`, `1=Aparência`, `2=Funções & Agenda`, `3=Google Agenda`, `4=Notificações & Resumo`

- [ ] **Step 1: Verify existing Android unit tests & inspect onboarding step count**

Run: `cd mobile-kmp && ./gradlew :androidApp:testDebugUnitTest`
Expected: PASS baseline.

- [ ] **Step 2: Add `linity://oauth/google` intent-filter and deep-link/browser launcher in Android**

- In `AndroidManifest.xml`, add `<intent-filter>` inside `MainActivity` with `ACTION_VIEW`, `CATEGORY_DEFAULT`, `CATEGORY_BROWSABLE`, `<data android:scheme="linity" android:host="oauth" android:pathPrefix="/google" />`.
- In `MainActivity.kt`, handle `linity://oauth/google` in both `onCreate` and `onNewIntent`: call `store.refreshGoogleCalendarStatus()` (and `store.refreshAll()`), and if `status == "error"` surface `reason` as an error banner.
- Pass `onOpenExternalUrl = { url -> startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url))) }` to `RoutineApp`.

- [ ] **Step 3: Implement Step 4 ("Google Agenda") in `WelcomeOnboardingScreen.kt`**

- Update progress bar to 5 steps.
- When transitioning into Step 4 (if server was connected/probed), refresh `googleCalendarStatus`.
- Render the 4 clean states from Spec §4.7:
  1. Server skipped in Step 1 → friendly info card (*"Conecte seu servidor depois em Ajustes para ativar o Google Agenda"*) + **Próximo**.
  2. `!status.configuredOnServer` → friendly info card (*"Credenciais do Google não configuradas no servidor ainda"*) + **Próximo**.
  3. `!status.connected` → M3 Expressive hero card asking *"Deseja conectar seu Google Agenda?"* explaining two-way sync, primary CTA **"Conectar Google Agenda"** (calls `onConnectGoogleCalendar`), secondary **"Configurar depois"** (advances to Step 5).
  4. `status.connected` → connected badge with `accountEmail`, pull calendar checkboxes (`pullableCalendars()`), `SegmentedPillTabs` for `Calendário único ("Linity")` vs `Um por projeto`, block-type switches (Tarefas, Aulas, Hábitos, Compromissos, Sono), and **"Salvar e sincronizar"** / **"Próximo"** button that persists selected settings and runs initial sync.
- Update Step 5 Summary card to display Google Agenda status (*"Conectado · email"* or *"Configurar depois"*).

- [ ] **Step 4: Build & test Android app**

Run: `cd mobile-kmp && ./gradlew :shared:jvmTest :androidApp:testDebugUnitTest :androidApp:assembleDebug`
Expected: BUILD SUCCESSFUL, 0 warnings.

- [ ] **Step 5: Commit**

```bash
git add mobile-kmp/androidApp mobile-kmp/composeApp
git commit -m "feat(mobile): add Google Calendar step to onboarding and Android OAuth deep link"
```

---

### Task 8: Mobile Settings Google Calendar Section & Fixed-Block Edit/Delete UI

**Files:**
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/SettingsScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/theme/RoutineWidgets.kt` (`BlockDetailBottomSheet` + `EditFixedBlockDialog`)
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/TodayScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WeekScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt`

**Interfaces:**
- Consumes: `RoutineUiState.googleCalendarStatus`, `RoutineUiState.isSyncingGoogleCalendar`, `RoutineStore` Google Calendar & fixed-block edit/delete methods, `canEditOrDeleteDirectly`, `isGoogleReadOnly`
- Produces:
  - Settings **Google Agenda** section: status/email/last sync/error banner, **Conectar / Sincronizar agora / Atualizar calendários / Desconectar** (confirmation dialog with checkboxes `Apagar eventos criados pelo Linity no Google` and `Remover blocos futuros puxados do Google`), pulled calendars switches with color dots, `Calendário único ("Linity")` vs `Um calendário por projeto` segmented selector, default destination calendar selector, per-project mapping selector (*Padrão* / *Criar "Linity · Projeto"* / existing writable calendars), and block-type push switches (Tarefas, Aulas, Hábitos, Compromissos, Sono).
  - `BlockDetailBottomSheet` Edit & Delete buttons for standalone fixed blocks (`canEditOrDeleteDirectly`), read-only chip (*"Somente leitura no Google"*) for `isGoogleReadOnly`, and `EditFixedBlockDialog` (título, data `YYYY-MM-DD`, início `HH:MM`, fim `HH:MM`).

- [ ] **Step 1: Add Google Calendar management section to `SettingsScreen.kt`**

- Wire through `RoutineApp.kt` using `state.googleCalendarStatus`, `state.overview?.projects`, `state.isSyncingGoogleCalendar`, and `store` callbacks.
- Ensure per-project mapping dropdown/picker lists only `writableCalendars()` plus *"Padrão"* (`null`) and *"Calendário próprio (Linity · Projeto)"* (`"__auto__"`).
- Ensure Disconnect opens an `AlertDialog` with the two opt-in checkboxes (both `false` by default) before calling `disconnectGoogleCalendar`.

- [ ] **Step 2: Add Edit & Delete actions for standalone fixed blocks in `BlockDetailBottomSheet` (`RoutineWidgets.kt`), `TodayScreen.kt`, `WeekScreen.kt`, and `RoutineApp.kt`**

- Pass `readOnlyBlockIds = state.googleCalendarStatus?.readOnlyBlockIds?.toSet().orEmpty()`, `onEditFixedBlock`, and `onDeleteFixedBlock` into `TodayScreen` and `WeekScreen`.
- Inside `BlockDetailBottomSheet`:
  - If `block.isGoogleReadOnly(readOnlyBlockIds)`: show subtle badge *"Somente leitura no Google"* and hide Edit/Delete.
  - Else if `block.canEditOrDeleteDirectly(readOnlyBlockIds)`: show **Editar** (opens `EditFixedBlockDialog` pre-filled with current title, local date, start/end `HH:MM`) and **Excluir** (with quick confirmation) actions.

- [ ] **Step 3: Run full verification across Rust + KMP/Android**

Run:
- `cargo test --workspace`
- `cd mobile-kmp && ./gradlew :shared:jvmTest :androidApp:testDebugUnitTest :androidApp:assembleDebug`
Expected: ALL tests pass, BUILD SUCCESSFUL, 0 warnings.

- [ ] **Step 4: Commit**

```bash
git add mobile-kmp/composeApp
git commit -m "feat(mobile): add Google Calendar settings section and fixed block edit/delete UI"
```

---

## Self-Review Checklist (verified against spec)

1. **Spec coverage:**
   - Server config (`GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`, `GOOGLE_REDIRECT_URI` fallback, intervals/window) → Task 1 & 5.
   - 5 SQLite tables + no cascade on `block_id` + `is_explicit_override` + `pending_remote_update/delete` → Task 2.
   - OAuth 2.0 flow + `/oauth/google/callback` reusing Funnel + deep link `linity://oauth/google` → Task 3, 5, 7.
   - Incremental `syncToken` pull + `410 Gone` + all-day ignore + anti-loop + read-only guard + local-only purge on calendar deselect → Task 2, 4, 5.
   - Configurable push (`single_calendar` vs `per_project` + explicit per-project overrides + block-type toggles + `reconcile_key` in-place matching + never `calendars.delete`) → Task 1, 4, 8.
   - Bidirectional edit/delete (`PATCH /api/v1/blocks/{id}`, `DELETE /api/v1/blocks/{id}`, `update_fixed_event` MCP tool, mobile `BlockDetailBottomSheet` Edit/Delete) → Task 4, 5, 6, 8.
   - Onboarding Step 4 ("Google Agenda") + Settings section → Task 7, 8.
   - 2-person deploy docs & `.env` templates → Task 5.
2. **Type consistency:** `GooglePushMode`, `GoogleCalendarSettings`, `GoogleCalendarStatus`, `UpdateGoogleCalendarSettingsRequest`, `ProjectCalendarAssignment`, `GoogleSyncSummary`, `UpdateTimeBlockRequest`, `read_only_block_ids`, `SseEvent::GoogleCalendarUpdated` match identically across Rust and Kotlin tasks.
3. **Review Focus coverage:** All 5 failure modes explicitly pinned to tests in Tasks 2, 4, and 5.
