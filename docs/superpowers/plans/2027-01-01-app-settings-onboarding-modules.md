# Preferências do App, Auto-Reorganização, Módulos Opcionais e Tela de Boas-Vindas — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add server-synced app settings (`auto_reschedule_enabled` + 7 toggleable feature modules), enforce `auto_reschedule_enabled == false` across all automatic reschedule triggers (server HTTP, service proposals, agent/MCP tools, desktop, mobile), surface disabled modules with an inline *"Deseja ativar essa função?"* activation gate while hiding their `Today`/`QuickAdd` clutter, and introduce a 4-step M3 Expressive Welcome/Onboarding flow on first launch.

**Architecture:** Persist a singleton `app_settings` row in SQLite (`0007_app_settings.sql`) exposed via `GET/PATCH /api/v1/settings` and broadcast via `SseEvent::SettingsUpdated`. Route all automatic rescheduling through `RoutineService::maybe_auto_reschedule(...)` while keeping explicit manual rescheduling unconditional. Mirror `AppSettings` and `FeatureModules` into `mobile-kmp/shared` with local `SharedPreferences` caching, existing-install migration, and offline-onboarding pending sync; wire `ModuleDisabledGate`, `WelcomeOnboardingScreen`, and `SettingsScreen` controls across `composeApp`.

**Tech Stack:** Rust (`routine-core`, `routine-server` Axum/SQLx/SQLite, `routine-desktop` Iced), Kotlin Multiplatform (`mobile-kmp/shared` Ktor/Kotlinx Serialization, `mobile-kmp/composeApp` Compose Multiplatform + M3 Expressive `ExpressiveSprings`, `mobile-kmp/androidApp` SharedPreferences).

**Spec:** [docs/superpowers/specs/2027-01-01-app-settings-onboarding-modules-design.md](file:///home/pedro/projetos/tasks/docs/superpowers/specs/2027-01-01-app-settings-onboarding-modules-design.md)

## Global Constraints

- All defaults are `true` (`auto_reschedule_enabled = true`, all 7 modules `true`) so existing instances stay 100% backward-compatible.
- Do NOT alter `ScheduleOverview` wire schema; serve settings via dedicated `GET/PATCH /api/v1/settings` (matching `/api/v1/hydration`).
- Disabling any module is strictly non-destructive: never delete SQLite rows, never remove scheduled blocks from `Today`/`Week` timeline, and never disable `/api/v1/chat`, `/webhooks/waha`, or `/mcp` when `modules.agent == false`.
- Manual rescheduling (`POST /api/v1/reschedule`, agent `reschedule_horizon` / `replanejar`, `MajorReschedule` proposal approval, desktop manual reschedule button) ALWAYS executes regardless of `auto_reschedule_enabled`.
- Only the 8 agent tools that already call `self.service.reschedule(...)` switch to `maybe_auto_reschedule`; do NOT add rescheduling to `create_tasks_batch`, `upsert_recurring_habit`, or `report_task_progress`.
- All user-facing copy is in Portuguese (pt-BR), using exact prompt copy **"Deseja ativar essa função?"** and button label **"Ativar função"** on disabled module screens.
- Do not commit `mobile-kmp/.kotlin/` or unrelated untracked build artifacts.

## Review Focus

1. **Partial PATCH isolation:** `PATCH /api/v1/settings` with a single module field (e.g. `{"modules":{"hydration":false}}`) must preserve `auto_reschedule_enabled` and all 6 other module flags unchanged. *(Pinned in Task 1 & Task 2 tests.)*
2. **Existing-install onboarding migration:** An Android install with a non-blank `authToken` and no `onboarding_completed` key in `SharedPreferences` must resolve `onboardingCompleted = true` (skip forced onboarding), whereas a fresh install with blank `authToken` resolves `false`. *(Pinned in Task 4 tests.)*
3. **Returning-user onboarding Step 1 auto-probe:** Leaving Step 1 with valid URL + token without tapping *"Testar conexão"* must still probe `GET /api/v1/settings` and pre-fill Steps 2–3 before completion so existing server preferences are not overwritten by wizard defaults. *(Pinned in Task 4 & Task 6.)*
4. **Offline onboarding pending sync:** Finishing onboarding via *"Configurar depois"* persists `pendingSettingsSync = true`; the first subsequent successful server connection pushes those local choices via `PATCH /api/v1/settings` and clears the flag, after which server settings win on `refreshAll()`. *(Pinned in Task 4 tests.)*
5. **All 7 modules disabled simultaneously:** `TodayScreen` Bento row must render Today's completion card full-width without empty gaps, `QuickAddSheet` must never throw `IndexOutOfBoundsException` when zero quick-add tabs are enabled, and every disabled screen must keep its drawer menu button reachable. *(Pinned in Task 4 pure tab helper tests & Task 5 UI guards.)*

---

### Task 1: Core `AppSettings` & `FeatureModules` Models (`crates/routine-core`)

**Files:**
- Create: `crates/routine-core/src/settings.rs`
- Modify: `crates/routine-core/src/lib.rs:1-14`
- Modify: `crates/routine-core/src/api.rs:140-164`
- Test: `crates/routine-core/src/settings.rs` (inline `#[cfg(test)]`)

**Interfaces:**
- Consumes: `chrono::{DateTime, Utc}`, `serde::{Deserialize, Serialize}`
- Produces:
  - `routine_core::settings::{FeatureModules, AppSettings, UpdateFeatureModules, UpdateAppSettingsRequest}` (re-exported from `routine_core`)
  - `AppSettings::apply_update(&mut self, req: &UpdateAppSettingsRequest, now: DateTime<Utc>)`
  - `FeatureModules::disabled_labels_pt(&self) -> Vec<&'static str>`
  - `routine_core::api::SseEvent::SettingsUpdated { settings: AppSettings }`

- [ ] **Step 1: Write failing unit tests in `crates/routine-core/src/settings.rs`**

Create `crates/routine-core/src/settings.rs` containing tests for:
- `default_app_settings_has_everything_enabled`: `AppSettings::default()` has `auto_reschedule_enabled == true` and all 7 fields of `FeatureModules` `true`.
- `partial_patch_preserves_untouched_fields`: applying `UpdateAppSettingsRequest { auto_reschedule_enabled: None, modules: Some(UpdateFeatureModules { hydration: Some(false), ..Default::default() }) }` flips only `modules.hydration` to `false` while preserving `auto_reschedule_enabled` and the other 6 flags.
- `serde_roundtrip_and_missing_fields_default_true`: deserializing `{}` into `FeatureModules` yields all `true`, and `SseEvent::SettingsUpdated { settings }` serializes with `"event": "settings_updated"`.
- `disabled_labels_pt_lists_only_off_modules`: returns Portuguese names only for `false` modules.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p routine-core settings`
Expected: FAIL (module not exported / structs not defined yet).

- [ ] **Step 3: Implement `settings.rs`, export in `lib.rs`, and add `SseEvent::SettingsUpdated` in `api.rs`**

- Implement `FeatureModules`, `AppSettings`, `UpdateFeatureModules`, `UpdateAppSettingsRequest`, `Default` impls, `AppSettings::apply_update(&mut self, req: &UpdateAppSettingsRequest, now: DateTime<Utc>)`, and `FeatureModules::disabled_labels_pt(&self) -> Vec<&'static str>` in `crates/routine-core/src/settings.rs`.
- Export `pub mod settings;` and `pub use settings::*;` in `crates/routine-core/src/lib.rs`.
- Add `SettingsUpdated { settings: crate::settings::AppSettings }` variant to `SseEvent` in `crates/routine-core/src/api.rs`.

- [ ] **Step 4: Run `routine-core` tests**

Run: `cargo test -p routine-core`
Expected: PASS (all existing + new settings tests green).

---

### Task 2: Server Persistence, HTTP Endpoints, Auto-Reschedule Gate, Daemon & Agent/MCP (`crates/routine-server`)

**Files:**
- Create: `crates/routine-server/migrations/0007_app_settings.sql`
- Create: `crates/routine-server/src/db/settings.rs`
- Modify: `crates/routine-server/src/db/mod.rs:1-12`
- Modify: `crates/routine-server/src/service.rs:45-260`
- Modify: `crates/routine-server/src/http/mod.rs:48-85,295-530`
- Modify: `crates/routine-server/src/daemon/mod.rs:25-312`
- Modify: `crates/routine-server/src/agent/mod.rs:490-610,755-1140`
- Modify: `crates/routine-server/src/mcp/mod.rs:70-85`
- Test: `crates/routine-server/tests/settings_integration_test.rs`

**Interfaces:**
- Consumes: `routine_core::settings::*`, `SseEvent::SettingsUpdated` (from Task 1)
- Produces:
  - `Database::get_app_settings(&self) -> Result<AppSettings>`
  - `Database::update_app_settings(&self, req: &UpdateAppSettingsRequest) -> Result<AppSettings>`
  - `RoutineService::app_settings(&self) -> Result<AppSettings>`
  - `RoutineService::update_app_settings(&self, req: UpdateAppSettingsRequest) -> Result<AppSettings>`
  - `RoutineService::maybe_auto_reschedule(&self, source: &str, horizon_days: u32) -> Result<Option<(ChangeSet, Option<PendingProposal>, SchedulerOutput)>>`
  - HTTP `GET /api/v1/settings` -> `200 JSON AppSettings`
  - HTTP `PATCH /api/v1/settings` -> `200 JSON AppSettings`

- [ ] **Step 1: Create migration `0007_app_settings.sql` and failing integration test `crates/routine-server/tests/settings_integration_test.rs`**

Write `crates/routine-server/migrations/0007_app_settings.sql` with singleton `app_settings` table (`id INTEGER PRIMARY KEY CHECK (id = 1)`), columns `auto_reschedule_enabled`, `module_agent`, `module_projects`, `module_habits`, `module_courses`, `module_workouts`, `module_lists`, `module_hydration` (all `INTEGER NOT NULL DEFAULT 1`), `updated_at TEXT NOT NULL`, plus `INSERT OR IGNORE` seed row.

Write `crates/routine-server/tests/settings_integration_test.rs` (following `hydration_integration_test.rs` test harness pattern) with tests:
1. `settings_http_get_and_partial_patch_persist`: verifies `GET /api/v1/settings` returns all-`true` defaults, `PATCH /api/v1/settings` with `{"auto_reschedule_enabled":false}` preserves all 7 modules `true`, and a second `PATCH` with `{"modules":{"hydration":false,"courses":false}}` preserves `auto_reschedule_enabled == false` and the other 5 modules `true`.
2. `auto_reschedule_disabled_blocks_automatic_reschedules_but_allows_manual`:
   - Disables `auto_reschedule_enabled` via `PATCH /api/v1/settings`.
   - Creates a project + task; asserts `POST /api/v1/tasks/{id}/progress`, `POST /api/v1/blocks/fixed`, `DELETE /api/v1/blocks/{id}`, and `DELETE /api/v1/tasks/{id}` return `auto_rescheduled: false` and create zero new changesets.
   - Executes agent tool `schedule_fixed_event` via `PersonalAgent::execute_tool_value(...)` and asserts `changeset_id` is `None` and `auto_rescheduled == false`.
   - Calls `POST /api/v1/reschedule` and asserts it **does** execute and creates a changeset.
3. `approve_proposal_respects_auto_reschedule_flag`: verifies `PdfImport` approval imports courses without creating a reschedule changeset when `auto_reschedule_enabled == false`, whereas `MajorReschedule` still reschedules.
4. `daemon_respects_hydration_and_workouts_module_flags`: with `modules.hydration == false`, `daemon::tick_once` does NOT send a water notification or set `last_reminded_at` even when inside the active hydration window; with `modules.hydration == true`, it sends normally.

- [ ] **Step 2: Run integration test to verify it fails**

Run: `cargo test -p routine-server --test settings_integration_test`
Expected: FAIL (missing endpoints / `Database::get_app_settings` / `maybe_auto_reschedule`).

- [ ] **Step 3: Implement `db/settings.rs` and `service.rs` methods**

- Create `crates/routine-server/src/db/settings.rs` implementing `get_app_settings` and `update_app_settings` (using `AppSettings::apply_update`). Wire `mod settings;` in `db/mod.rs`.
- In `crates/routine-server/src/service.rs`:
  - Add `app_settings()`, `update_app_settings(req)` (emits `SseEvent::SettingsUpdated { settings }`), and `maybe_auto_reschedule(source, horizon_days)`.
  - In `approve_proposal`: switch `ClassSkip` and `PdfImport` branches to `self.maybe_auto_reschedule(source, 14).await?`, keeping `MajorReschedule` on `self.reschedule(source, 14).await?`.

- [ ] **Step 4: Wire HTTP routes, Daemon guards, Agent tools/prompt, and MCP instructions**

- `crates/routine-server/src/http/mod.rs`:
  - Add `.route("/settings", get(get_settings).patch(patch_settings))` inside `api_routes`.
  - Update `post_task_progress`, `post_fixed_event`, `delete_block_route`, and `delete_task_route` to use `maybe_auto_reschedule` and include `"auto_rescheduled": bool` (with `changeset_id: Option<Uuid>`).
- `crates/routine-server/src/daemon/mod.rs`:
  - Load `app_settings = service.app_settings().await.unwrap_or_default()`.
  - Skip workout snippet in Steps 1–2 when `!app_settings.modules.workouts`.
  - Guard Step 4 (hydration reminders) with `if can_deliver_push && app_settings.modules.hydration`.
- `crates/routine-server/src/agent/mod.rs`:
  - Replace `self.service.reschedule(source, 14)` with `self.service.maybe_auto_reschedule(source, 14)` in **only the 8 existing mutation tools**: `upsert_fixed_routine`, `delete_fixed_routine`, `update_course_sessions`, `delete_course`, `schedule_fixed_event`, `delete_fixed_event`, `delete_task`, and `import_timetable` (`auto_confirm = true`). Keep `reschedule_horizon` and quick command `replanejar` unconditional.
  - In `build_system_prompt()`: read `self.service.app_settings().await`, inject a short `"PREFERÊNCIAS DO USUÁRIO"` block stating whether `auto_reschedule_enabled` is ON/OFF (when OFF, instruct LLM NOT to call `reschedule_horizon` unless explicitly asked) and listing disabled modules from `settings.modules.disabled_labels_pt()`.
- `crates/routine-server/src/mcp/mod.rs`:
  - Append guidance to `instructions` noting that if the user has disabled automatic rescheduling, only invoke `reschedule_horizon` when explicitly requested.

- [ ] **Step 5: Run server tests**

Run: `cargo test -p routine-server`
Expected: PASS (all unit + integration tests including `settings_integration_test`).

---

### Task 3: Desktop Client & Auto-Reschedule Sync (`crates/routine-desktop`)

**Files:**
- Modify: `crates/routine-desktop/src/client/mod.rs:70-120`
- Modify: `crates/routine-desktop/src/app.rs` (state struct, `Message::SettingsLoaded`, `UpdateProjectPriority`, `SubmitTask`, `SubmitHabit`, `SseEvent::SettingsUpdated`)

**Interfaces:**
- Consumes: `GET /api/v1/settings`, `routine_core::settings::AppSettings`, `SseEvent::SettingsUpdated` (Tasks 1–2)
- Produces:
  - `RoutineClient::app_settings(&self) -> Result<AppSettings>`
  - `routine-desktop` respects `app_settings.auto_reschedule_enabled` on automatic mutations

- [ ] **Step 1: Add `RoutineClient::app_settings()` in `crates/routine-desktop/src/client/mod.rs`**

Add `pub async fn app_settings(&self) -> Result<AppSettings>` calling `GET {base_url}/api/v1/settings` with bearer auth.

- [ ] **Step 2: Wire `app_settings` + `SseEvent::SettingsUpdated` + auto-reschedule guard in `crates/routine-desktop/src/app.rs`**

- Add `app_settings: AppSettings` (initialized to `AppSettings::default()`) to the app struct and `Message::SettingsLoaded(Result<AppSettings, String>)`.
- Fetch `app_settings` alongside initial/refresh `overview` loads.
- Handle `SseEvent::SettingsUpdated { settings }` in the SSE match arm by updating `self.app_settings = settings.clone()` and setting a concise status banner.
- In `UpdateProjectPriority`, `SubmitTask`, and `SubmitHabit`: capture `let auto_reschedule = self.app_settings.auto_reschedule_enabled;` before the async block and only call `client.reschedule(14).await` when `auto_reschedule` is `true`. Keep the manual reschedule action untouched.

- [ ] **Step 3: Run full Rust workspace tests**

Run: `cargo test --workspace`
Expected: PASS (0 failures, 0 warnings).

---

### Task 4: Mobile Shared Models, Config Migration, API Client & Store (`mobile-kmp/shared` + `androidApp`)

**Files:**
- Create: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/AppSettingsModels.kt`
- Modify: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/Models.kt:480-525`
- Modify: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/state/RoutineConfig.kt`
- Modify: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/network/RoutineApiClient.kt`
- Modify: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/state/RoutineRepository.kt`
- Modify: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/AndroidConfigStorage.kt`
- Test: `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/AppSettingsModelsTest.kt`

**Interfaces:**
- Consumes: `GET/PATCH /api/v1/settings`, `SseEvent::SettingsUpdated` (Tasks 1–2)
- Produces:
  - `AppModule` enum (`PROJECTS`, `HABITS`, `COURSES`, `WORKOUTS`, `LISTS`, `HYDRATION`, `AGENT`) with `key`, `titlePt`, `shortDescriptionPt`
  - `FeatureModules` with `isEnabled(AppModule)`, `withModule(AppModule, Boolean)`, `anyPlanSubmoduleEnabled`, `enabledCount`
  - `AppSettings`, `UpdateFeatureModules`, `UpdateAppSettingsRequest`
  - `QuickAddTab` enum (`TASK`, `LIST`, `AGENT`, `MORE`) + `visibleQuickAddTabs(modules: FeatureModules, hasFocusBlock: Boolean): List<QuickAddTab>`
  - `resolveOnboardingCompleted(storedFlag: Boolean?, authToken: String): Boolean`
  - `RoutineAppConfig(..., onboardingCompleted: Boolean = false, autoRescheduleEnabled: Boolean = true, modules: FeatureModules = FeatureModules(), pendingSettingsSync: Boolean = false)`
  - `RoutineUiState.appSettings: AppSettings?`, `effectiveAutoReschedule: Boolean`, `effectiveModules: FeatureModules`
  - `RoutineStore`: `setAutoRescheduleEnabled(Boolean)`, `setModuleEnabled(AppModule, Boolean)`, `probeOnboardingConnection(serverUrl, authToken, onResult)`, `completeOnboarding(serverUrl, authToken, darkTheme, hideSleepInWeek, autoRescheduleEnabled, modules)`

- [ ] **Step 1: Write failing KMP unit tests in `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/AppSettingsModelsTest.kt`**

Write tests covering:
- `decodesAppSettingsAndDefaultsMissingModulesToTrue`: decodes server JSON and partial JSON into `AppSettings`.
- `decodesSettingsUpdatedSseEvent`: decodes `{"event":"settings_updated","data":{"settings":{...}}}` into `SseEvent.SettingsUpdated`.
- `featureModulesTogglePreservesOtherFlags`: `FeatureModules().withModule(AppModule.HYDRATION, false)` flips only hydration.
- `resolveOnboardingCompletedSkipsForExistingConfiguredInstalls`: `(null, "secret-token") -> true`, `(null, "") -> false`, `(false, "secret-token") -> false`, `(true, "") -> true`.
- `visibleQuickAddTabsHandlesAllDisabledCleanly`: when all 7 modules are `false` and `hasFocusBlock == false`, returns empty list; when `hasFocusBlock == true`, returns `[QuickAddTab.MORE]`; when only `lists` is enabled, returns `[QuickAddTab.LIST]`.

- [ ] **Step 2: Run JVM test to verify it fails**

Run: `cd mobile-kmp && ./gradlew :shared:jvmTest --tests "com.pedro.routine.AppSettingsModelsTest"`
Expected: FAIL (unresolved references).

- [ ] **Step 3: Implement `AppSettingsModels.kt`, `Models.kt` SSE decoding, `RoutineConfig.kt`, and `AndroidConfigStorage.kt`**

- Create `AppSettingsModels.kt` with `AppModule`, `FeatureModules`, `AppSettings`, `UpdateFeatureModules`, `UpdateAppSettingsRequest`, `QuickAddTab`, `visibleQuickAddTabs`, `resolveOnboardingCompleted`, and `OnboardingProbeResult`.
- Add `SseEvent.SettingsUpdated(val settings: AppSettings)` in `Models.kt` and decode `"settings_updated"` in `SseEvent.decode`.
- Extend `RoutineAppConfig` with `onboardingCompleted`, `autoRescheduleEnabled`, `modules`, `pendingSettingsSync`.
- Persist all new fields in `AndroidConfigStorage.kt`, using `prefs.contains(KEY_ONBOARDING_COMPLETED)` + `resolveOnboardingCompleted(...)` on `load()`.

- [ ] **Step 4: Implement `RoutineApiClient.kt` endpoints and `RoutineRepository.kt` store logic**

- Add `appSettings()`, `updateAppSettings(UpdateAppSettingsRequest)` in `RoutineApiClient.kt`.
- In `RoutineStore`:
  - Add `appSettings: AppSettings?` to `RoutineUiState`, plus `effectiveAutoReschedule` and `effectiveModules` computed properties.
  - In `refreshAll()`: if `config.pendingSettingsSync` is `true`, first push `PATCH /api/v1/settings` with `config.autoRescheduleEnabled` + `config.modules` and clear `pendingSettingsSync = false` on success; otherwise `GET /api/v1/settings` and sync local cache in `storage`.
  - Gate `client.reschedule(14)` in `createTask()` and `createHabit()` by `state.value.effectiveAutoReschedule` (updating banner text accordingly).
  - Pass `autoReschedule = state.value.effectiveAutoReschedule` in `completeBlockSession`, `saveTaskPartialFocus`, `reportTaskDone`, `reportTaskDelay` (updating banner text when `false`).
  - Add `setAutoRescheduleEnabled(Boolean)`, `setModuleEnabled(AppModule, Boolean)` (optimistic update + local save + `PATCH /api/v1/settings` + refresh module data on re-enable), `probeOnboardingConnection(serverUrl, authToken)` (`suspend` returning `OnboardingProbeResult` with `health` + fetched `AppSettings?`), and `completeOnboarding(...)`.
  - Handle `SseEvent.SettingsUpdated` in SSE collector to update `state.appSettings` and local cache.

- [ ] **Step 5: Run KMP shared tests**

Run: `cd mobile-kmp && ./gradlew :shared:jvmTest`
Expected: PASS.

---

### Task 5: `ModuleDisabledGate`, Modular UI Wiring & Settings Controls (`mobile-kmp/composeApp`)

**Files:**
- Create: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/components/ModuleDisabledGate.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/TodayScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/components/QuickAddSheet.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/ProjectsAndCoursesScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WorkoutsScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/MediaListsScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/HydrationScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/AgentChatScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/components/FloatingDock.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/SettingsScreen.kt`

**Interfaces:**
- Consumes: `AppModule`, `FeatureModules`, `visibleQuickAddTabs`, `RoutineUiState.effectiveModules`, `RoutineUiState.effectiveAutoReschedule`, `RoutineStore.setModuleEnabled`, `RoutineStore.setAutoRescheduleEnabled` (Task 4)
- Produces:
  - `ModuleDisabledGate(module: AppModule, onEnable: () -> Unit, modifier: Modifier = Modifier)`
  - `ModuleDisabledScreenShell(module: AppModule, onOpenDrawer: () -> Unit, onEnable: () -> Unit)`
  - Helper `appModuleIcon(module: AppModule): ImageVector` (reused by `ModuleDisabledGate`, `SettingsScreen`, and Task 6 `WelcomeOnboardingScreen`)

- [ ] **Step 1: Create `ModuleDisabledGate.kt`**

Implement:
- `appModuleIcon(module: AppModule): ImageVector` mapping each of the 7 modules to `RoutineIcons`.
- `ModuleDisabledGate(module: AppModule, onEnable: () -> Unit, modifier: Modifier = Modifier)`: tactile centered card with icon badge, `module.titlePt`, `module.shortDescriptionPt`, bold heading `"Deseja ativar essa função?"`, and primary `ExpressiveActionButton` `"Ativar função"`.
- `ModuleDisabledScreenShell(module: AppModule, onOpenDrawer: () -> Unit, onEnable: () -> Unit)`: top bar with `RoutineIcons.Menu` button + `module.titlePt` and centered `ModuleDisabledGate` so navigation is never trapped.

- [ ] **Step 2: Hide disabled modules from `TodayScreen` and `QuickAddSheet`**

- `TodayScreen`:
  - Read `val modules = state.effectiveModules`.
  - Gate Active Workout banner & `Próximo Treino` card on `modules.workouts`.
  - Gate `Listas` card on `modules.lists`, and its `"Indicar"` AI pill on `modules.agent`.
  - Gate `HydrationTodayCard` on `modules.hydration`.
  - Gate `Projetos ativos` strip on `modules.projects`.
  - In Bento row: compute `showRightTile` using only enabled sources (`modules.habits && primaryHabitProgress != null`, `modules.courses && tightestCourse != null`, or `modules.projects`); when `showRightTile == false`, Today's completion tile takes `fillMaxWidth()`.
- `QuickAddSheet`:
  - Accept `modules: FeatureModules` and `onOpenSettings: () -> Unit`.
  - Use `visibleQuickAddTabs(modules, currentFocusBlock != null)` so `selectedTab` always indexes safely into the visible tabs.
  - Inside `Mais` tab, gate project creation on `modules.projects`, habit creation on `modules.habits`, and PDF timetable import on `modules.courses`.
  - If `visibleTabs.isEmpty()`, render a clean empty prompt with button `"Abrir Ajustes"`.

- [ ] **Step 3: Wire `ModuleDisabledGate` in `ProjectsAndCoursesScreen`, `Workouts`, `Lists`, `Hydration`, `Agent`, `FloatingDock`, and `RoutineDrawerMenu`**

- `ProjectsAndCoursesScreen`: keep all 3 tabs (`Projetos`, `Hábitos`, `Aulas`); render `ModuleDisabledGate` when the selected tab's module (`PROJECTS` / `HABITS` / `COURSES`) is disabled; hide `"Quebrar com agente"` in `ProjectsTab` when `!modules.agent`.
- `RoutineApp`: wrap `AppDestination.WORKOUTS`, `LISTS`, `HYDRATION`, `AGENT` with `AnimatedContent(targetState = modules.isEnabled(...))` showing `ModuleDisabledScreenShell` when `false` and the live screen when `true`. Also hide AI recommendation action in `MediaListsScreen` when `!modules.agent`.
- `RoutineDrawerMenu`: dim disabled area rows (`alpha = 0.55f`) and show `"Off"` badge; adapt `Planos` subtitle to list enabled sub-modules or `"Off"` if all 3 are disabled.
- `FloatingDockBar`: accept `agentEnabled: Boolean = true`; dim `DockDestination.AGENT` (`alpha = 0.55f`) when `false` while keeping it clickable to open `ModuleDisabledScreenShell`.
- Clean up the existing harmless redundant-conversion warning at `HydrationScreen.kt:793` while touching `HydrationScreen` if applicable.

- [ ] **Step 4: Update `SettingsScreen.kt` with Auto-Reschedule + 7 Module Switches**

- In *Aparência e agenda* card: add `"Reorganizar agenda automaticamente"` switch bound to `state.effectiveAutoReschedule` / `onSetAutoReschedule`.
- Add new `"Funções do app"` card listing all 7 `AppModule.entries` with `appModuleIcon(module)`, `titlePt`, `shortDescriptionPt`, and `Switch` bound to `state.effectiveModules.isEnabled(module)` / `onToggleModule(module, enabled)`.

- [ ] **Step 5: Verify mobile compilation and tests**

Run: `cd mobile-kmp && ./gradlew :shared:jvmTest :androidApp:testDebugUnitTest :androidApp:assembleDebug`
Expected: BUILD SUCCESSFUL.

---

### Task 6: 4-Step M3 Expressive Welcome / Onboarding Wizard (`WelcomeOnboardingScreen.kt`)

**Files:**
- Create: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WelcomeOnboardingScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/SettingsScreen.kt`

**Interfaces:**
- Consumes: `RoutineStore.probeOnboardingConnection`, `RoutineStore.completeOnboarding`, `RoutineStore.setDarkTheme`, `appModuleIcon`, `UnifiedPushUiState` (Tasks 4–5)
- Produces:
  - `WelcomeOnboardingScreen(...)` full-screen 4-step wizard
  - Automatic first-launch display (`!state.config.onboardingCompleted`) + `"Reabrir tela de boas-vindas"` action in `SettingsScreen`

- [ ] **Step 1: Implement `WelcomeOnboardingScreen.kt`**

Build a 4-step M3 Expressive onboarding flow using `AnimatedContent` with `ExpressiveSprings.defaultSpatial()`, segmented 4-step progress indicator, back button, and tactile cards:
- **Step 1 (Boas-vindas e Servidor):** Welcome hero, `URL do servidor` + `API Bearer Token` fields (show/hide toggle), `"Testar conexão"` button with inline status pill (`Online` / `Conectando` / `Erro`), `"Configurar depois"` skip action, and `"Próximo"`. If `"Próximo"` is tapped with URL + token filled in and not yet probed for those values, auto-probe `onProbeConnection(url, token)` first and pre-fill Steps 2–3 from the returned `AppSettings` if available.
- **Step 2 (Escolha suas funções):** Interactive selectable cards for all 7 `AppModule` entries (shape-morphing corner radius + tonal highlight + checkmark), plus note *"Funções desativadas somem da tela Hoje, mas podem ser reativadas com 1 toque quando você quiser."*
- **Step 3 (Agenda e Estilo):** Live `SegmentedPillTabs` for `Escuro` / `Claro` (calls `onPreviewDarkTheme` immediately so the screen previews live!), switch **"Reorganizar agenda automaticamente"** with clear explanation, and switch **"Ocultar blocos de sono"**.
- **Step 4 (Notificações e Começar):** UnifiedPush setup card when `pushUiState != null` (reusing `onToggleUnifiedPush` / `onOpenNotificationSettings`), compact summary of selected configuration (server status, active modules count, auto-reschedule mode), and primary CTA **"Começar a usar"**.

- [ ] **Step 2: Wire `WelcomeOnboardingScreen` into `RoutineApp.kt` and reopen button in `SettingsScreen.kt`**

- In `RoutineApp.kt`: show `WelcomeOnboardingScreen` as top-level layer whenever `!state.config.onboardingCompleted || showOnboarding` (suppressing drawer/dock while active; allow closing via back when reopened from Settings).
- In `SettingsScreen.kt`: add a clean `"Assistente de boas-vindas"` card/button `"Reabrir tela de boas-vindas"` at the bottom calling `onReopenOnboarding`.

- [ ] **Step 3: Run full end-to-end verification across Rust and Mobile KMP**

Run:
1. `cargo test --workspace` (sandboxed)
2. `cd mobile-kmp && ./gradlew :shared:jvmTest :androidApp:testDebugUnitTest :androidApp:assembleDebug`
Expected: All Rust workspace tests pass (0 failures, 0 warnings) and Gradle JVM tests + Android debug unit tests + APK debug assemble succeed cleanly.
