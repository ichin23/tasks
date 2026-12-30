# Media Lists (Ler / Ouvir / Assistir) & Scaled Perspective Drawer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a lean personal consumption queue (`Ler` / `Ouvir` / `Assistir` with required reason, optional link/tags, and `queued`/`in_progress`/`done` lifecycle) across backend REST + Agent/WhatsApp + MCP and Mobile KMP, alongside a scaled perspective slide-out drawer separating `Planos`, `Academia`, and `Listas` with a lean 3-tab bottom dock (`Hoje`, `Semana`, `Agente` + `+`).

**Architecture:** The backend mirrors the existing modular `workouts` vertical (`routine-core/src/media.rs` → `migrations/0004_media_items.sql` + `db/media.rs` → `media.rs` service methods → `http/media.rs` + shared tools in `agent/mod.rs` / `mcp/mod.rs`). Mobile KMP adds `MediaModels.kt`, API/store integration in `shared`, a dedicated `MediaListsScreen` + `MediaItemSheet` + `QuickAddSheet` `Lista` tab, a dedicated `WorkoutsScreen` extracted from `Planos`, a `Hoje` Listas reference card, and a custom `PerspectiveDrawerScaffold` in `commonMain` driven by M3 Expressive spring physics.

**Tech Stack:** Rust 2024 (`routine-core`, `routine-server`), Axum 0.8, SQLx 0.8 (SQLite WAL), Tokio, Kotlin Multiplatform (`mobile-kmp/shared`, `mobile-kmp/composeApp`, `mobile-kmp/androidApp`), Compose Multiplatform `1.10.3`, Material3, Ktor, `kotlinx.serialization`.

**Spec:** [docs/superpowers/specs/2026-12-30-media-lists-and-drawer-design.md](../specs/2026-12-30-media-lists-and-drawer-design.md)

## Global Constraints

- **No Desktop UI changes:** `crates/routine-desktop` must keep compiling cleanly with zero breaking changes (`cargo check --workspace` must pass). Keep `ScheduleOverview` and `SseEvent` enum variants unchanged; emit `SseEvent::ScheduleUpdated { changeset_id: None, summary_pt }` on media mutations.
- **Mobile `commonMain` compatibility:** All new Kotlin models, networking, store logic, and Compose UI (including `PerspectiveDrawerScaffold`, `MediaListsScreen`, `MediaItemSheet`, `WorkoutsScreen`) must live in `commonMain` and compile for Android (`./gradlew :shared:testDebugUnitTest :androidApp:assembleDebug`).
- **Lean queue only:** Do NOT add author/creator, sub-types, star ratings, post-consumption review notes, Android `ACTION_SEND` intents, embeddings, URL scraping, or calendar `TimeBlock` scheduling.
- **PT-BR copy & Airy Tactile Bento styling:** All user-facing labels, errors, banners, and agent replies must be in natural Brazilian Portuguese, using `RoutineTheme`, `tactileCard`, `ExpressiveSprings`, `SegmentedPillTabs`, `RoutineIcons`, and full Dark (default) + Light parity.
- **Overlay layering invariant:** `SettingsScreen`, `FocusSessionScreen`, `WorkoutSessionScreen`, and `FeedbackBannerBar` MUST remain rendered above `PerspectiveDrawerScaffold` (with `FeedbackBannerBar` above all full-screen overlays), and drawer gestures must be disabled while any full-screen overlay is visible.

## Review Focus

1. **Whitespace-only `reason` or `title` rejected everywhere:** Creating or patching an item with blank/whitespace `title` or `reason` (REST `POST`/`PATCH` or Agent/MCP `add_media_item`/`update_media_item`) must fail cleanly (`400 Bad Request` / `isError: true`) and never store a reasonless item. *(Pinned in Tasks 1, 2, 3)*
2. **Partial `PATCH` URL semantics & scheme validation:** Omitting `url` (`None`) on a status-only update must preserve the existing URL; sending `url: Some("")` (or whitespace) must clear it to `None`; non-`http://`/`https://` URLs (e.g., `javascript:alert(1)`) must fail with `400 Bad Request`. *(Pinned in Tasks 1, 2, 3)*
3. **Portuguese diacritic- & case-insensitive search (`q` and mobile local filter):** Querying `"estetica"` or `"FILOSOFIA"` must match `"Estética"` or `"filosofia"` in `title`, `reason`, or `tags` on both backend and mobile. *(Pinned in Tasks 1, 4)*
4. **Status round-trip (`queued` → `in_progress` → `done` → `queued`) and `MediaCounts` accuracy:** Reopening a `done` item must clear `completed_at` and restore `total_active` + `active_<kind>`; moving `queued` → `in_progress` must increment `in_progress` without dropping `active_<kind>`. *(Pinned in Tasks 1, 2, 4)*
5. **Tag normalization & >20-item WhatsApp truncation:** Mixed-case/duplicate/blank tags (`[" Foco ", "foco", "", "TCC"]`) normalize to `["foco", "tcc"]` (max 10 tags, max 40 chars each); deterministic `listas` command with >20 active items truncates at 20 with an overflow note. *(Pinned in Tasks 1, 3, 4)*

---

## File Map

| Path | Action | Responsibility |
|---|---|---|
| `crates/routine-core/src/media.rs` | Create | `MediaKind`, `MediaStatus`, `MediaStatusFilter`, `MediaItem`, `MediaCounts`, `MediaListResponse`, `CreateMediaItemRequest`, `UpdateMediaItemRequest`, validation & normalization helpers, ASCII-fold search helper |
| `crates/routine-core/src/lib.rs` | Modify | Export `pub mod media; pub use media::*;` |
| `crates/routine-server/migrations/0004_media_items.sql` | Create | `media_items` SQLite table + composite index |
| `crates/routine-server/src/db/media.rs` | Create | SQLite CRUD, status-aware sorting, diacritic-insensitive query filtering, `compute_media_counts` |
| `crates/routine-server/src/db/mod.rs` | Modify | Wire `mod media;` |
| `crates/routine-server/src/media.rs` | Create | `RoutineService` media methods (`create_media_item`, `list_media_items`, `update_media_item`, `delete_media_item`, `media_counts`) + `MediaServiceError` + SSE broadcast |
| `crates/routine-server/src/lib.rs` | Modify | Export `pub mod media;` |
| `crates/routine-server/src/http/media.rs` | Create | Axum `/api/v1/media` router (`GET`, `POST`, `PATCH /{id}`, `DELETE /{id}`) |
| `crates/routine-server/src/http/mod.rs` | Modify | Nest `media::media_routes()` at `/media` |
| `crates/routine-server/src/agent/mod.rs` | Modify | 4 shared media tools, dispatch, Rule 10 + 1-line media summary in system prompt, deterministic `listas`/`fila` shortcut, `/ajuda` update |
| `crates/routine-server/src/mcp/mod.rs` | Modify | Mention media queue tools in `initialize` instructions |
| `crates/routine-server/tests/media_integration_test.rs` | Create | End-to-end REST, SSE, Agent, MCP JSON-RPC, and deterministic shortcut tests |
| `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/MediaModels.kt` | Create | Kotlin `@Serializable` media DTOs + pure filter/tag/home-summary helpers |
| `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/network/RoutineApiClient.kt` | Modify | `listMediaItems`, `createMediaItem`, `updateMediaItem`, `deleteMediaItem` |
| `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/state/RoutineRepository.kt` | Modify | `mediaItems`/`mediaCounts` in `RoutineUiState`, `refreshAll()`, CRUD store actions with `InFlightGuard` |
| `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/MediaHelpersTest.kt` | Create | Shared unit tests for serde, diacritic-insensitive filter, tag parser, home highlight |
| `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/theme/RoutineIcons.kt` | Modify | Add `Menu`, `lists(filled)`, `ReadBook`, `Headphones`, `ExternalLink`, `Edit` icons |
| `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/MediaListsScreen.kt` | Create | Dedicated `Listas` screen + `MediaItemSheet` create/edit modal |
| `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/components/QuickAddSheet.kt` | Modify | Add `Lista` tab (`Tarefa`, `Lista`, `Agente`, `Mais`) |
| `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/components/PerspectiveDrawerScaffold.kt` | Create | Scaled backdrop slide-out drawer with interactive swipe + M3 Expressive spring |
| `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/components/FloatingDock.kt` | Modify | Lean 3-tab `DockDestination` (`Hoje`, `Semana`, `Agente`) + nullable `selected` |
| `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WorkoutsScreen.kt` | Create | Dedicated `Academia` screen wrapping `WorkoutsTabContent` with `☰` header |
| `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/ProjectsAndCoursesScreen.kt` | Modify | Return `Planos` to 3 tabs (`Projetos`, `Hábitos`, `Aulas`) + `☰` header |
| `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/TodayScreen.kt` | Modify | Add `☰` header, compact `Listas` reference card, route workout card to `Academia` |
| `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WeekScreen.kt` | Modify | Add `☰` menu button in header |
| `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/AgentChatScreen.kt` | Modify | Add `☰` menu button in header |
| `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt` | Modify | Wire `AppDestination`, `DockDestination`, `PerspectiveDrawerScaffold`, `WorkoutsScreen`, `MediaListsScreen`, overlay layering |

---

### Task 1: Core Media Models, Validation & SQLite Repository

**Files:**
- Create: `crates/routine-core/src/media.rs`
- Modify: `crates/routine-core/src/lib.rs`
- Create: `crates/routine-server/migrations/0004_media_items.sql`
- Create: `crates/routine-server/src/db/media.rs`
- Modify: `crates/routine-server/src/db/mod.rs`

**Interfaces:**
- Consumes: `crate::db::Database` (`pool`, `parse_uuid`, `parse_dt`, `parse_opt_dt` in `crates/routine-server/src/db/mod.rs`)
- Produces:
  - `routine_core::media`:
    - `MediaKind { Read, Listen, Watch }` (`as_str`, `from_str_opt`, `label_pt`)
    - `MediaStatus { Queued, InProgress, Done }` (`as_str`, `from_str_opt`, `label_pt`)
    - `MediaStatusFilter { Active, Queued, InProgress, Done, All }` (`from_str_opt`)
    - `MediaItem`, `MediaCounts { total_active, in_progress, active_read, active_listen, active_watch, done }`, `MediaListResponse { items, counts }`
    - `CreateMediaItemRequest`, `UpdateMediaItemRequest`
    - `validate_and_normalize_title(&str) -> Result<String, String>`
    - `validate_and_normalize_reason(&str) -> Result<String, String>`
    - `validate_and_normalize_url(Option<&str>) -> Result<Option<String>, String>`
    - `normalize_tags(&[String]) -> Vec<String>`
    - `fold_search_text(&str) -> String`
  - `Database` methods in `crates/routine-server/src/db/media.rs`:
    - `pub async fn insert_media_item(&self, item: &MediaItem) -> Result<()>`
    - `pub async fn get_media_item(&self, id: Uuid) -> Result<Option<MediaItem>>`
    - `pub async fn list_media_items(&self, kind: Option<MediaKind>, status_filter: MediaStatusFilter, query: Option<&str>, limit: Option<usize>) -> Result<Vec<MediaItem>>`
    - `pub async fn compute_media_counts(&self) -> Result<MediaCounts>`
    - `pub async fn update_media_item(&self, item: &MediaItem) -> Result<bool>`
    - `pub async fn delete_media_item(&self, id: Uuid) -> Result<bool>`

- [ ] **Step 1: Write failing unit tests in `crates/routine-core/src/media.rs`**

Create `crates/routine-core/src/media.rs` with stub declarations or add the `#[cfg(test)] mod tests` asserting:
- `test_serde_snake_case_enums`: `MediaKind::Read`/`Listen`/`Watch` serialize to `"read"`/`"listen"`/`"watch"`; `MediaStatus::Queued`/`InProgress`/`Done` serialize to `"queued"`/`"in_progress"`/`"done"`.
- `test_validation_rejects_blank_title_and_reason`: `"   "` fails for both `validate_and_normalize_title` and `validate_and_normalize_reason`; lengths >200 (title) and >2000 (reason) fail; valid strings return trimmed text.
- `test_url_validation_and_clearing`: `None` and `Some("   ")` normalize to `Ok(None)`; `Some("https://example.com/a")` returns `Ok(Some(...))`; `Some("javascript:alert(1)")` and `Some("ftp://host")` return `Err(_)`.
- `test_tag_normalization`: `["  Foco ", "foco", "", "TCC", "  "]` normalizes to `vec!["foco", "tcc"]`; 12 distinct tags truncate to 10; tags >40 chars truncate/clip cleanly to 40 chars.
- `test_fold_search_text_pt_br`: `fold_search_text("Estética & Filosofia — Ação")` matches `"estetica"` and `"acao"`.

- [ ] **Step 2: Run `routine-core` test to verify it fails**

Run: `cargo test -p routine-core media`
Expected: FAIL (module not exported or `todo!()` panics).

- [ ] **Step 3: Implement `crates/routine-core/src/media.rs` and export in `crates/routine-core/src/lib.rs`**

Implement all types, `MediaKind`/`MediaStatus`/`MediaStatusFilter` helpers, validation functions (using char counts `.chars().count()` for Unicode safety in PT-BR), and `fold_search_text` folding Portuguese diacritics (`áàâãäéèêëíìîïóòôõöúùûüçñ` → ASCII lowercase). Export `pub mod media; pub use media::*;` in `crates/routine-core/src/lib.rs`.

- [ ] **Step 4: Run `routine-core` tests to verify pass**

Run: `cargo test -p routine-core media`
Expected: PASS (all 5 unit tests green).

- [ ] **Step 5: Create migration `crates/routine-server/migrations/0004_media_items.sql` and failing DB tests in `crates/routine-server/src/db/media.rs`**

Create `0004_media_items.sql` per Spec Section 5.2. Create `crates/routine-server/src/db/media.rs` and wire `mod media;` in `crates/routine-server/src/db/mod.rs`. Add `#[cfg(test)] mod tests` using `Database::connect("sqlite::memory:")`:
- `test_media_db_ordering_and_counts`: insert 1 `read` (`queued`, older), 1 `read` (`in_progress`, older), 1 `listen` (`queued`, newer), 1 `watch` (`done`); verify `list_media_items(None, MediaStatusFilter::Active, None, None)` returns `[in_progress read, newer queued listen, older queued read]`; verify `compute_media_counts()` returns `MediaCounts { total_active: 3, in_progress: 1, active_read: 2, active_listen: 1, active_watch: 0, done: 1 }`.
- `test_media_db_diacritic_search_and_delete`: verify `list_media_items(None, MediaStatusFilter::All, Some("estetica"), None)` matches item with reason `"Estética e design"` and `delete_media_item` returns `true` then `false`.

- [ ] **Step 6: Run DB tests to verify failure, implement `crates/routine-server/src/db/media.rs`, and re-run**

Run: `cargo test -p routine-server db::media` (initially fails if stubbed, then implement SQL queries + Rust-side `fold_search_text` query filter & limit slicing so SQLite ASCII `LOWER()` never drops PT-BR diacritics, then re-run).
Expected: PASS.

- [ ] **Step 7: Commit Task 1**

```bash
git add crates/routine-core/src/media.rs crates/routine-core/src/lib.rs crates/routine-server/migrations/0004_media_items.sql crates/routine-server/src/db/media.rs crates/routine-server/src/db/mod.rs
git commit -m "feat(media): add core models, validation, sqlite migration, and repository"
```

---

### Task 2: Backend Service Layer, REST API (`/api/v1/media`) & SSE Sync

**Files:**
- Create: `crates/routine-server/src/media.rs`
- Modify: `crates/routine-server/src/lib.rs`
- Create: `crates/routine-server/src/http/media.rs`
- Modify: `crates/routine-server/src/http/mod.rs`
- Test: `crates/routine-server/tests/media_integration_test.rs`

**Interfaces:**
- Consumes: `routine_core::media::*`, `Database` media methods from Task 1, `RoutineService::emit`, `SseEvent::ScheduleUpdated`
- Produces:
  - `MediaServiceError { Validation(String), NotFound(String), Internal(anyhow::Error) }`
  - `RoutineService` methods in `crates/routine-server/src/media.rs`:
    - `pub async fn create_media_item(&self, req: CreateMediaItemRequest) -> Result<MediaItem, MediaServiceError>`
    - `pub async fn list_media_items(&self, kind: Option<MediaKind>, status_filter: MediaStatusFilter, query: Option<&str>, limit: Option<usize>) -> Result<MediaListResponse, MediaServiceError>`
    - `pub async fn update_media_item(&self, id: Uuid, req: UpdateMediaItemRequest) -> Result<MediaItem, MediaServiceError>`
    - `pub async fn delete_media_item(&self, id: Uuid) -> Result<bool, MediaServiceError>`
    - `pub async fn media_counts(&self) -> Result<MediaCounts, MediaServiceError>`
  - `crates/routine-server/src/http/media.rs`: `pub fn media_routes() -> Router<AppState>` mounted at `/api/v1/media`.

- [ ] **Step 1: Write failing integration tests in `crates/routine-server/tests/media_integration_test.rs`**

Follow the exact `MockLlm`/`MockMessenger`/`build_router` test harness pattern from `crates/routine-server/tests/workouts_integration_test.rs`. Add tests:
- `test_media_rest_crud_status_roundtrip_and_url_clear`:
  - `POST /api/v1/media` without bearer token → `401 Unauthorized`.
  - `POST /api/v1/media` with valid `read` item (`url: Some("https://example.com/book")`, `tags: [" Foco ", "foco", "TCC"]`) → `200 OK`, `status == queued`, `completed_at == None`, `tags == ["foco", "tcc"]`, SSE receiver receives `SseEvent::ScheduleUpdated`.
  - `PATCH /api/v1/media/{id}` with `{ "status": "in_progress" }` (omitting `url`) → preserves `url == Some("https://example.com/book")`, `counts.in_progress == 1`, `counts.active_read == 1`.
  - `PATCH /api/v1/media/{id}` with `{ "status": "done", "url": "" }` → clears `url == None`, sets `completed_at.is_some()`, `counts.total_active == 0`, `counts.done == 1`.
  - `PATCH /api/v1/media/{id}` with `{ "status": "queued" }` → clears `completed_at == None`, restores `counts.total_active == 1`, `counts.active_read == 1`.
  - `GET /api/v1/media?kind=read&status=active&q=foco` → returns the item + accurate global `counts`.
  - `DELETE /api/v1/media/{id}` → `{ "deleted": true }`; subsequent `PATCH` → `404 Not Found`.
- `test_media_rest_validation_errors`:
  - Blank `reason: "   "` → `400 Bad Request`.
  - Blank `title: ""` → `400 Bad Request`.
  - Invalid URL `url: "javascript:alert(1)"` → `400 Bad Request`.
  - Invalid query `kind=invalid` or `status=invalid` → `400 Bad Request`.
  - `PATCH` with `reason: "   "` → `400 Bad Request`.

- [ ] **Step 2: Run integration test to verify it fails**

Run: `cargo test -p routine-server --test media_integration_test`
Expected: FAIL (404 route not mounted / module missing).

- [ ] **Step 3: Implement `crates/routine-server/src/media.rs`, `crates/routine-server/src/http/media.rs`, and wire `lib.rs` + `http/mod.rs`**

- `crates/routine-server/src/media.rs`: validate inputs with `routine_core::media` validators, manage `created_at`/`updated_at`/`completed_at` per Spec Section 5.1, emit `SseEvent::ScheduleUpdated { changeset_id: None, summary_pt }` on create, update, and successful delete.
- `crates/routine-server/src/http/media.rs`:
  - `GET /` with `Query<ListMediaQuery>` (`kind`, `status` defaulting to `"all"`, `q`, `limit` clamped `1..=500`; reject unknown `kind`/`status` with `400 Bad Request`).
  - `POST /`, `PATCH /{id}`, `DELETE /{id}` mapping `MediaServiceError::Validation` → `400`, `NotFound` → `404`, `Internal` → `500`.
- Export `pub mod media;` in `crates/routine-server/src/lib.rs` and nest `.nest("/media", media::media_routes())` in `crates/routine-server/src/http/mod.rs`.

- [ ] **Step 4: Run tests to verify pass**

Run: `cargo test -p routine-server --test media_integration_test`
Expected: PASS.

- [ ] **Step 5: Commit Task 2**

```bash
git add crates/routine-server/src/media.rs crates/routine-server/src/lib.rs crates/routine-server/src/http/media.rs crates/routine-server/src/http/mod.rs crates/routine-server/tests/media_integration_test.rs
git commit -m "feat(media): add RoutineService media logic, REST API, and SSE sync"
```

---

### Task 3: Agent, WhatsApp & MCP Tools + Deterministic Shortcut

**Files:**
- Modify: `crates/routine-server/src/agent/mod.rs`
- Modify: `crates/routine-server/src/mcp/mod.rs`
- Test: `crates/routine-server/tests/media_integration_test.rs`

**Interfaces:**
- Consumes: `RoutineService` media methods from Task 2
- Produces:
  - 4 shared tool specs in `build_tool_specs()` (exposed automatically to in-app Agent, WhatsApp, and `/mcp`):
    - `add_media_item(kind, title, reason, url?, tags?, status?)`
    - `list_media_items(kind?, status?, query?, limit?)` (default `status = "active"`, `limit = 100`)
    - `update_media_item(item_id, kind?, title?, reason?, url?, tags?, status?)`
    - `delete_media_item(item_id)`
  - Deterministic command `listas | /listas | lista | /lista | fila | /fila` in `PersonalAgent::try_handle_deterministic_command`
  - System prompt Rule 10 + 1-line `Listas (Ler/Ouvir/Assistir): ...` summary
  - Updated MCP `initialize` instructions string

- [ ] **Step 1: Add failing Agent, MCP & deterministic shortcut tests to `crates/routine-server/tests/media_integration_test.rs`**

Add tests:
- `test_mcp_tools_list_and_media_lifecycle`:
  - Send JSON-RPC `tools/list` to `/mcp` (with `Authorization: Bearer test-mcp-secret`) → verify `add_media_item`, `list_media_items`, `update_media_item`, `delete_media_item` are present, and `list_media_items` description instructs leaving `query` empty for semantic topic recommendations.
  - Send JSON-RPC `tools/call` for `add_media_item` with blank `reason: "  "` → `result.isError == true`.
  - Send JSON-RPC `tools/call` for `add_media_item` (valid book + valid podcast), then `list_media_items` with `{ "kind": "read" }` (no `query`) → returns only the active book with full `reason` and `counts`.
  - Send `update_media_item` marking it `done` and clearing `url: ""`, verify `list_media_items` with default `status` (`active`) excludes it while `status: "done"` returns it.
  - Send `delete_media_item` → `deleted: true`.
- `test_deterministic_listas_command_and_truncation`:
  - `agent.handle_message("agent_whatsapp", "listas")` on empty DB → friendly PT-BR empty message (no LLM call needed).
  - Seed 23 active items, call `agent.handle_message("agent_whatsapp", "/fila")` → lists 20 items with `[Ler]`/`[Ouvir]`/`[Assistir]` + reason snippet + overflow line noting `+3` more items.

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test -p routine-server --test media_integration_test`
Expected: FAIL (unknown tools / deterministic command falls through to MockLlm).

- [ ] **Step 3: Implement tools, prompt rule, deterministic shortcut, and MCP instructions**

- In `crates/routine-server/src/agent/mod.rs`:
  - Add the 4 `ToolSpec` entries to `build_tool_specs()` matching Spec Section 5.5 verbatim (including the semantic recommendation instruction on `list_media_items`).
  - Add dispatch arms in `dispatch_tool()` calling `self.service.create_media_item`, `list_media_items`, `update_media_item`, `delete_media_item` (returning `Err` on invalid kind/status/UUID/validation so MCP surfaces `isError: true`).
  - In `build_system_prompt()`: fetch `self.service.media_counts().await?`, add Rule 10, and append the 1-line summary `Listas (Ler/Ouvir/Assistir): {} ativos ({} em andamento — Ler: {}, Ouvir: {}, Assistir: {})`.
  - In `try_handle_deterministic_command()`: handle `listas | /listas | lista | /lista | fila | /fila` (fetch active items, display up to 20 with kind + status tag if `in_progress` + title + reason truncated at 90 chars, append `"... e mais N item(ns) no app."` if >20) and mention `listas` in `/ajuda`.
- In `crates/routine-server/src/mcp/mod.rs`: update `initialize` `instructions` string to document the media queue tools.

- [ ] **Step 4: Run full Rust workspace tests and desktop check**

Run: `cargo test --workspace && cargo check --workspace`
Expected: PASS (all unit + integration tests pass, `routine-desktop` compiles cleanly).

- [ ] **Step 5: Commit Task 3**

```bash
git add crates/routine-server/src/agent/mod.rs crates/routine-server/src/mcp/mod.rs crates/routine-server/tests/media_integration_test.rs
git commit -m "feat(media): expose media list tools to Agent, WhatsApp, and MCP"
```

---

### Task 4: Mobile KMP Shared Models, API Client, Store & Pure Helpers

**Files:**
- Create: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/MediaModels.kt`
- Modify: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/network/RoutineApiClient.kt`
- Modify: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/state/RoutineRepository.kt`
- Test: `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/MediaHelpersTest.kt`

**Interfaces:**
- Consumes: `/api/v1/media` JSON wire contract from Tasks 1–2
- Produces:
  - `com.pedro.routine.model`:
    - `enum class MediaKind(val wire: String, val labelPt: String)` (`READ`, `LISTEN`, `WATCH`)
    - `enum class MediaStatus(val wire: String, val labelPt: String)` (`QUEUED`, `IN_PROGRESS`, `DONE`)
    - `@Serializable data class MediaItem(id, kind, title, reason, url, tags, status, createdAt, updatedAt, completedAt)`
    - `@Serializable data class MediaCounts(totalActive, inProgress, activeRead, activeListen, activeWatch, done)`
    - `@Serializable data class MediaListResponse(items, counts)`
    - `@Serializable data class CreateMediaItemRequest(kind, title, reason, url, tags, status)`
    - `@Serializable data class UpdateMediaItemRequest(kind, title, reason, url, tags, status)`
    - `data class MediaHomeSummary(totalActive: Int, inProgressItems: List<MediaItem>, latestQueuedItem: MediaItem?, activeRead: Int, activeListen: Int, activeWatch: Int)`
    - `fun filterMediaItems(items: List<MediaItem>, kindFilter: MediaKind?, showDone: Boolean, query: String): List<MediaItem>`
    - `fun parseTagsInput(raw: String): List<String>`
    - `fun formatTagsInput(tags: List<String>): String`
    - `fun buildMediaHomeHighlight(items: List<MediaItem>, counts: MediaCounts): MediaHomeSummary`
  - `RoutineApiClient`: `listMediaItems`, `createMediaItem`, `updateMediaItem`, `deleteMediaItem`
  - `RoutineUiState`: `mediaItems: List<MediaItem> = emptyList()`, `mediaCounts: MediaCounts = MediaCounts()`
  - `RoutineStore`: `createMediaItem(...)`, `updateMediaItem(...)`, `setMediaItemStatus(id, status)`, `deleteMediaItem(id)`

- [ ] **Step 1: Write failing unit tests in `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/MediaHelpersTest.kt`**

Assert:
- `testMediaListResponseDeserialization`: decodes sample backend JSON with `in_progress`, `active_read`, nullable `url` & `completed_at`.
- `testFilterMediaItemsDiacriticsAndStatus`: filters `showDone = false` (keeps `IN_PROGRESS` + `QUEUED`, excludes `DONE`), filters by `MediaKind.READ`, and matches `"estetica"` against reason `"Estética e foco"`.
- `testParseTagsInputNormalizesDedupesAndCaps`: `"  Foco , foco, , TCC "` → `listOf("foco", "tcc")`; 12 tags capped to 10; `formatTagsInput` joins with `", "`.
- `testBuildMediaHomeHighlight`: verifies `inProgressItems` capped at 2 when items are in progress; falls back to `latestQueuedItem` when none in progress; handles empty list cleanly.

- [ ] **Step 2: Run shared tests to verify failure**

Run: `cd mobile-kmp && ./gradlew :shared:testDebugUnitTest`
Expected: FAIL (unresolved `MediaModels` symbols).

- [ ] **Step 3: Implement `MediaModels.kt`, API client methods, and `RoutineStore` actions**

- `MediaModels.kt`: define models with `@SerialName` snake_case keys matching `routine-core::media` exactly; implement PT-BR diacritic folding helper for `filterMediaItems`, tag normalization, and `buildMediaHomeHighlight`.
- `RoutineApiClient.kt`: add `listMediaItems`, `createMediaItem`, `updateMediaItem`, `deleteMediaItem` following the exact Ktor client pattern used by `workoutDashboard` / `createProject` (note: on `UpdateMediaItemRequest`, ensure explicit empty string `""` for `url` serializes when clearing a URL while `null` omits it via `encodeDefaults = false` / explicit nullable field).
- `RoutineRepository.kt`: add `mediaItems` & `mediaCounts` to `RoutineUiState`; fetch `client.listMediaItems(status = "all")` inside `refreshAll()` with `runCatching`; add `inFlightMedia = InFlightGuard()` and `createMediaItem`, `updateMediaItem`, `setMediaItemStatus`, `deleteMediaItem` updating state immediately + refreshing counts and showing PT-BR `BannerFeedback`.

- [ ] **Step 4: Run shared tests to verify pass**

Run: `cd mobile-kmp && ./gradlew :shared:testDebugUnitTest`
Expected: PASS (all existing + new `MediaHelpersTest` tests pass).

- [ ] **Step 5: Commit Task 4**

```bash
git add mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/MediaModels.kt mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/network/RoutineApiClient.kt mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/state/RoutineRepository.kt mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/MediaHelpersTest.kt
git commit -m "feat(mobile-shared): add media list models, API client, store actions, and helpers"
```

---

### Task 5: Mobile Icons, `MediaListsScreen`, `MediaItemSheet` & `QuickAddSheet` (`Lista` Tab)

**Files:**
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/theme/RoutineIcons.kt`
- Create: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/MediaListsScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/components/QuickAddSheet.kt`

**Interfaces:**
- Consumes: `MediaKind`, `MediaStatus`, `MediaItem`, `MediaCounts`, `filterMediaItems`, `parseTagsInput`, `formatTagsInput`, `RoutineUiState` from Task 4
- Produces:
  - `RoutineIcons`: `val Menu`, `fun lists(filled: Boolean)`, `val ReadBook`, `val Headphones`, `val ExternalLink`, `val Edit`
  - `MediaListsScreen(state: RoutineUiState, onOpenDrawer: () -> Unit, onCreateItem: (MediaKind, String, String, String?, List<String>) -> Unit, onUpdateItem: (String, MediaKind, String, String, String?, List<String>, MediaStatus) -> Unit, onSetStatus: (String, MediaStatus) -> Unit, onDeleteItem: (String) -> Unit, onAskRecommendation: (String) -> Unit)`
  - `MediaItemSheet(...)` (internal/public composable for create + edit + delete confirmation)
  - Updated `QuickAddSheet` accepting `onCreateMediaItem: (MediaKind, String, String, String?, List<String>) -> Unit = { _, _, _, _, _ -> }` with 4 tabs (`Tarefa`, `Lista`, `Agente`, `Mais`)

- [ ] **Step 1: Add icons to `RoutineIcons.kt`**

Add clean geometric 24dp vector icons (`strokeWidth = 1.9f`, `StrokeCap.Round`) matching the existing icon set:
- `Menu` (3 staggered/clean rounded horizontal bars)
- `lists(filled: Boolean)` (bookmark/queue card icon with filled & outlined variants)
- `ReadBook` (open book), `Headphones` (headphones), `ExternalLink` (arrow-out-of-box), `Edit` (pencil).

- [ ] **Step 2: Create `MediaListsScreen.kt` (including `MediaItemSheet`)**

Implement per Spec Section 6.5:
- Header row: `TactileCircleIconButton(RoutineIcons.Menu)` + `"Listas"` (`headlineSmall`) + `"Indicar"` pill chip (triggers `onAskRecommendation("Baseado na minha lista de coisas para ler, ouvir e assistir, me recomende algo sobre: ")`) + `TactileCircleIconButton(RoutineIcons.Add)` opening `MediaItemSheet` in create mode.
- Horizontally scrollable category filter pills: `Todos (${counts.totalActive})`, `Ler (${counts.activeRead})`, `Ouvir (${counts.activeListen})`, `Assistir (${counts.activeWatch})`.
- Status toggle (`SegmentedPillTabs(listOf("Ativos", "Concluídos"), ...)`) + compact search `OutlinedTextField` (`"Buscar por título, motivo ou tag..."`) with clear button when non-empty.
- Item cards (`tactileCard(RoundedCornerShape(RoutineRadius.XL))`):
  - Category badge (`Ler` → `cs.primary`, `Ouvir` → `cs.secondary`, `Assistir` → `cs.tertiary`) + status pill (`Em andamento` highlighted; `Concluído` in `ext.success`) + edit button.
  - Title + highlighted recessed reason callout box (`bodyMedium`, max 4 lines; tap card to open full view/edit in `MediaItemSheet`).
  - Optional clickable `"Abrir link"` pill (`LocalUriHandler.current.openUri` wrapped in `runCatching`) + compact tag pills.
  - Quick progression buttons: `QUEUED` → `"Começar"` / `"Concluir"`; `IN_PROGRESS` → `"Concluir"` / `"Na fila"`; `DONE` → `"Reabrir"`.
- `MediaItemSheet` (`ModalBottomSheet`): category selector, required `Título`, required multi-line `Por que você salvou?` (button disabled while either is blank), optional `Link`, optional `Tags (separadas por vírgula)`, plus in edit mode: status selector and 2-step `"Excluir"` confirmation (`"Confirmar exclusão?"`).

- [ ] **Step 3: Add `Lista` tab to `QuickAddSheet.kt`**

Update `SegmentedPillTabs` labels to `listOf("Tarefa", "Lista", "Agente", "Mais")`. Wire tab index `1` (`Lista`) with lean inline capture (Ler/Ouvir/Assistir selector, Título, Por que salvou?, Link opcional, Tags opcionais, `"Salvar na lista"` button calling `onCreateMediaItem` and dismissing), shifting `Agente` to index `2` and `Mais` to index `3`. Default parameter on `onCreateMediaItem` keeps `RoutineApp.kt` compiling cleanly before Task 6.

- [ ] **Step 4: Compile Android debug build to verify**

Run: `cd mobile-kmp && ./gradlew :androidApp:assembleDebug`
Expected: BUILD SUCCESSFUL.

- [ ] **Step 5: Commit Task 5**

```bash
git add mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/theme/RoutineIcons.kt mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/MediaListsScreen.kt mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/components/QuickAddSheet.kt
git commit -m "feat(mobile-ui): add MediaListsScreen, MediaItemSheet, and QuickAdd Lista tab"
```

---

### Task 6: Scaled Perspective Drawer, Lean 3-Tab Dock, Dedicated `WorkoutsScreen` & `TodayScreen` Integration

**Files:**
- Create: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/components/PerspectiveDrawerScaffold.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/components/FloatingDock.kt`
- Create: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WorkoutsScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/ProjectsAndCoursesScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/TodayScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WeekScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/AgentChatScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt`

**Interfaces:**
- Consumes: `MediaListsScreen`, `QuickAddSheet` (`onCreateMediaItem`), `RoutineIcons.Menu`, `RoutineIcons.lists`, `RoutineIcons.Dumbbell`, `buildMediaHomeHighlight` from Tasks 4–5
- Produces:
  - `enum class AppDestination(val label: String)` (`TODAY`, `WEEK`, `AGENT`, `PLANS`, `WORKOUTS`, `LISTS`)
  - `enum class DockDestination(val label: String, val destination: AppDestination)` (`TODAY`, `WEEK`, `AGENT`)
  - `PerspectiveDrawerScaffold(isOpen: Boolean, gesturesEnabled: Boolean, onOpenChange: (Boolean) -> Unit, drawerContent: @Composable BoxScope.() -> Unit, content: @Composable () -> Unit)`
  - `WorkoutsScreen(state, platformBackHandler, onOpenDrawer, ...)`
  - Complete wired navigation in `RoutineApp.kt`

- [ ] **Step 1: Create `PerspectiveDrawerScaffold.kt`**

Implement per Spec Section 6.2:
- `BoxWithConstraints(modifier = Modifier.fillMaxSize())` with deeper tonal backdrop (`cs.surfaceContainerLowest` in dark theme / `cs.surfaceContainerHigh` in light theme) holding `drawerContent` on the left (`width = min(maxWidth * 0.66f, 280.dp)`).
- `Animatable(if (isOpen) 1f else 0f)` synced with `isOpen` via `animateTo(..., animationSpec = ExpressiveSprings.defaultSpatial())`.
- Foreground container with:
  - `graphicsLayer`: `transformOrigin = TransformOrigin(0f, 0.5f)`, `translationX = progress * targetOffsetPx` (`min(maxWidthPx * 0.66f, 290.dp.toPx())`), `scaleX = lerp(1f, 0.84f, progress)`, `scaleY = lerp(1f, 0.84f, progress)`, `shape = RoundedCornerShape((28f * progress).dp)`, `clip = progress > 0.005f`, `shadowElevation = (24f * progress).dp.toPx()`.
  - Subtle `1.dp` border (`ext.cardBorder.copy(alpha = progress)`) matching `RoundedCornerShape((28f * progress).dp)` when `progress > 0.01f`.
- Interactive gestures (only active when `gesturesEnabled` is true):
  - Edge-drag zone on the left `28.dp` when closed (dragging right scrubs `progress`, snapping open if `progress > 0.35f` or rightward drag).
  - When `progress > 0.05f`, overlay scrim over the scaled foreground intercepts taps (closes drawer) and leftward horizontal drags (scrubs closed), preventing accidental clicks on shrunk content.

- [ ] **Step 2: Update `FloatingDock.kt` to 3 lean tabs + nullable selection**

Change `FloatingDockBar` to iterate over `DockDestination.entries` (`Hoje`, `Semana`, `Agente`) accepting `selected: DockDestination?` and `onSelect: (DockDestination) -> Unit`. When `selected == null`, all 3 tabs render in unselected neutral styling. Keep the detached `+` quick-add circle button intact.

- [ ] **Step 3: Create `WorkoutsScreen.kt` and simplify `ProjectsAndCoursesScreen.kt` back to 3 tabs**

- Create `WorkoutsScreen.kt` with top header (`TactileCircleIconButton(RoutineIcons.Menu, "Abrir menu", onOpenDrawer)` + `"Academia"` title) and `WorkoutsTabContent` directly below.
- Update `ProjectsAndCoursesScreen.kt`: add `onOpenDrawer: () -> Unit` and `☰` button next to `"Planos"`; change `SegmentedPillTabs` back to `listOf("Projetos", "Hábitos", "Aulas")` (`initialTab.coerceIn(0, 2)`); remove workout callback params and the `WorkoutsTabContent` branch.

- [ ] **Step 4: Update `TodayScreen.kt`, `WeekScreen.kt`, and `AgentChatScreen.kt`**

- Add `onOpenDrawer: () -> Unit` and a top-left `TactileCircleIconButton(RoutineIcons.Menu, "Abrir menu", onOpenDrawer)` to `TodayScreen`, `WeekScreen`, and `AgentChatScreen`.
- In `TodayScreen.kt`:
  - Remove the top-right Settings gear icon (Settings lives cleanly in the drawer footer; keep the direct `onOpenSettings` button on the unconfigured setup card).
  - Add `onOpenWorkouts: () -> Unit`, `onOpenLists: () -> Unit`, `onAskMediaRecommendation: (String) -> Unit`.
  - Route the existing **Próximo Treino** card tap to `onOpenWorkouts` (instead of `onOpenPlansTab(3)`).
  - Add the compact **Listas** reference card (using `buildMediaHomeHighlight(state.mediaItems, state.mediaCounts)`): displays `"Listas"` + active count badge, up to 2 `Em andamento` rows or category breakdown (`X ler · Y ouvir · Z assistir`) + most recent queued item preview, tap to open `Listas`, and compact `"Indicar"` chip opening `Agente`.

- [ ] **Step 5: Wire everything in `RoutineApp.kt`**

- Replace `MobileDestination` with `AppDestination` + `DockDestination` (`fun AppDestination.toDockOrNull(): DockDestination?`).
- Manage `var drawerOpen by remember { mutableStateOf(false) }`.
- Compute `val fullScreenOverlayVisible = showSettings || activeFocusSnapshot != null || workoutOverlayVisible`.
- Render `PerspectiveDrawerScaffold(isOpen = drawerOpen, gesturesEnabled = !fullScreenOverlayVisible, onOpenChange = { drawerOpen = it }, drawerContent = { RoutineDrawerMenu(...) })` wrapping the active screen (`TODAY`, `WEEK`, `AGENT`, `PLANS`, `WORKOUTS`, `LISTS`) + `FloatingDockBar`.
- Inside `RoutineDrawerMenu`: `"Routine"` header + live connection dot, `Hoje` item (with pending proposal badge), `"Áreas"` label, `Planos` (active projects count), `Academia` (next workout code if available), `Listas` (`"${state.mediaCounts.totalActive} ativos"`), bottom-pinned `Ajustes` button (sets `drawerOpen = false; showSettings = true`).
- Register `platformBackHandler(enabled = drawerOpen && !fullScreenOverlayVisible) { drawerOpen = false }` before overlay back handlers.
- Render `SettingsScreen`, `FocusSessionScreen`, `WorkoutSessionScreen`, `FeedbackBannerBar` (topmost!), and `QuickAddSheet` (now wiring `onCreateMediaItem = { kind, title, reason, url, tags -> store.createMediaItem(kind, title, reason, url, tags) }`) **outside/above** `PerspectiveDrawerScaffold`.

- [ ] **Step 6: Verify full mobile tests & Android APK build + Rust workspace**

Run:
```bash
cd mobile-kmp && ./gradlew :shared:testDebugUnitTest :androidApp:assembleDebug
```
and
```bash
cargo test --workspace && cargo check --workspace
```
Expected: Both pass with zero errors.

- [ ] **Step 7: Commit Task 6**

```bash
git add mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/
git commit -m "feat(mobile-ui): add scaled perspective drawer, lean 3-tab dock, dedicated Academia screen, and Home Listas card"
```
