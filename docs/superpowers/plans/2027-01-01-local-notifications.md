# Local Android Notifications & ntfy/UnifiedPush Removal Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Remove `ntfy` and UnifiedPush completely from Docker, `routine-server`, docs, and Android, and replace them with offline-capable local Android notifications powered by a pure Kotlin planner (`shared`), `AlarmManager`, periodic `WorkManager` sync, quick actions, and updated Settings/Onboarding UI.

**Architecture:** A pure deterministic planner in `mobile-kmp/shared` computes up to 36 hours of upcoming alerts (blocks, morning briefing, evening check-in, and smart hydration) from existing API payloads plus a device-local `lastHydrationFiredAtEpochMs` anchor. `mobile-kmp/androidApp` schedules those alerts with `AlarmManager` (graceful exact-alarm fallback), syncs server changes every 30 min via `WorkManager`, runs a 3s best-effort freshness pre-check at fire time, supports `+cup` and `Concluir` quick actions, and exposes unified controls in Settings and Onboarding. On the server side, `ntfy`/`unifiedpush` code and Docker service are deleted while keeping `0005_push_subscriptions.sql` intact for existing SQLite databases and preserving `SseEvent::Reminder` and optional legacy `waha`.

**Tech Stack:** Rust (`axum`, `sqlx`, `chrono`), Docker Compose, Kotlin Multiplatform (`kotlinx-datetime`, `kotlinx-serialization`), Android (`AlarmManager`, `WorkManager`, `NotificationCompat`, `BroadcastReceiver`), Jetpack Compose Material 3.

**Spec:** `docs/superpowers/specs/2027-01-01-local-notifications-design.md`

## Global Constraints

- Keep `crates/routine-server/migrations/0005_push_subscriptions.sql` untouched on disk so existing SQLite databases keep valid `sqlx` migration checksums.
- Keep `SseEvent::Reminder` emission in `crates/routine-server/src/daemon/mod.rs` active even when `NOTIFICATION_PROVIDER=none`, and keep optional legacy `waha` support intact.
- Never require `SCHEDULE_EXACT_ALARM` to be granted for local notifications to work; always fall back to `setAndAllowWhileIdle` on API 31+ if `!canScheduleExactAlarms()` or `SecurityException`.
- Never declare `USE_EXACT_ALARM`.
- All internal Android `BroadcastReceiver`s (`NotificationAlarmReceiver`, `NotificationActionReceiver`) MUST set `android:exported="false"`. `NotificationBootReceiver` MUST validate `intent.action` against an explicit allowlist.
- Never cache `POST_NOTIFICATIONS` permission state; always query dynamically and implement the 3-state permission flow (check → rationale dialog → contract / permanent denial Settings redirect).
- `hydration.settings.enabled` (server) is the single source of truth for enabling/disabling hydration reminders; do not add a duplicate independent hydration toggle in `LocalNotificationPrefs`.
- Non-Android targets in `composeApp` must continue compiling cleanly when `localNotificationUiState == null`.

## Review Focus

1. **Hydration stability across repeated 30-min syncs and clock skew:** `planLocalNotifications` must ignore server `hydration.nextReminderAt` and step on a deterministic grid from `max(lastLoggedAtToday, lastHydrationFiredAtToday)` or `windowStartToday` so periodic sync neither starves the first alarm nor spams immediate alarms. *(Pinned in Task 2)*
2. **Stale alert suppression at fire time vs offline fallback:** When a block was completed/skipped/moved (>5 min) or water was logged on Desktop/MCP before the alarm fires, pre-fire freshness logic cancels silently and triggers reschedule; when offline/timed out, it still shows the cached alert. *(Pinned in Task 2 & Task 4)*
3. **Android 12–16 exact-alarm denial / runtime revocation:** `LocalNotificationScheduler` must check `canScheduleExactAlarms()` and catch `SecurityException`, falling back to `setAndAllowWhileIdle` without crashing or dropping alarms. *(Pinned in Task 3)*
4. **Seamless one-time upgrade from UnifiedPush:** First initialization of `LocalNotificationStore` auto-enables local notifications if legacy `routine_unifiedpush_prefs.enabled == true` and `POST_NOTIFICATIONS` is granted, then clears legacy prefs; fresh/disabled installs remain disabled. *(Pinned in Task 3)*
5. **No orphan or duplicate alarms on diff/disable/server change:** Rescheduling cancels removed/changed `PendingIntent`s and skips `fired_ids` (pruned after 48h); disabling or clearing server config cancels all tracked alarms and cancels periodic `WorkManager` sync. *(Pinned in Task 3)*

---

### Task 1: Remove `ntfy` and UnifiedPush from Rust Server, Docker Compose, Env Templates & Docs

**Files:**
- Delete: `crates/routine-server/src/messaging/ntfy.rs`
- Delete: `crates/routine-server/src/messaging/unifiedpush.rs`
- Delete: `crates/routine-server/src/db/push.rs`
- Keep untouched: `crates/routine-server/migrations/0005_push_subscriptions.sql`
- Modify: `crates/routine-server/src/config.rs`
- Modify: `crates/routine-server/src/messaging/mod.rs`
- Modify: `crates/routine-server/src/db/mod.rs`
- Modify: `crates/routine-server/src/http/mod.rs`
- Modify: `crates/routine-server/src/daemon/mod.rs`
- Modify: `crates/routine-server/tests/google_calendar_integration_test.rs`
- Modify: `crates/routine-server/tests/hydration_integration_test.rs`
- Modify: `crates/routine-server/tests/integration_test.rs`
- Modify: `crates/routine-server/tests/mcp_oauth_test.rs`
- Modify: `crates/routine-server/tests/media_integration_test.rs`
- Modify: `crates/routine-server/tests/settings_integration_test.rs`
- Modify: `crates/routine-server/tests/workouts_integration_test.rs`
- Modify: `docker-compose.yml`
- Modify: `.env.example`
- Modify: `.env.p2.example`
- Modify: `docs/deployment-home-server.md`

**Interfaces:**
- Produces:
  - `AppConfig` without `ntfy_base_url`, `ntfy_public_base_url`, `ntfy_topic`, `ntfy_token`; `notification_provider` defaults to `"waha"` when `WHATSAPP_PRIMARY_CHAT_ID` is non-empty, else `"none"`.
  - `AppConfig::primary_notification_target(&self) -> &str` returns `&self.whatsapp_primary_chat_id` for `"waha"`, else `""`.
  - `build_messaging_channel(&AppConfig)` returns `WahaClient` for `"waha"`, `NoopMessenger` otherwise.
  - `/api/v1/push/*` routes removed from `build_router`.

- [ ] **Step 1: Write failing tests for `none`-provider defaults, SSE reminder emission without push, and `/api/v1/push/register` returning 404**

In `crates/routine-server/src/config.rs` (unit test `resolves_primary_notification_target_by_provider`): assert `"none"` and unknown values return `""` and `"waha"` returns `whatsapp_primary_chat_id`, without any `ntfy_*` fields.

In `crates/routine-server/tests/integration_test.rs`, add test `daemon_emits_sse_reminder_with_notification_provider_none_and_push_routes_are_removed`:
- Builds app with `notification_provider = "none"` and empty `whatsapp_primary_chat_id`.
- Asserts `POST /api/v1/push/register` returns `404 Not Found`.
- Subscribes to `service.subscribe()`, inserts a planned `TimeBlock` starting in 10 minutes, calls `tick_once(&service, &NoopMessenger)`, and asserts an `SseEvent::Reminder` for that `block.id` is received.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p routine-server daemon_emits_sse_reminder_with_notification_provider_none_and_push_routes_are_removed`
Expected: FAIL (compile error / 200 or 422 instead of 404 because push routes and `ntfy_*` fields still exist).

- [ ] **Step 3: Remove `ntfy` and `unifiedpush` modules, DB layer, HTTP routes, config fields, and daemon push dispatch**

1. Delete `crates/routine-server/src/messaging/ntfy.rs`, `crates/routine-server/src/messaging/unifiedpush.rs`, `crates/routine-server/src/db/push.rs`.
2. Update `crates/routine-server/src/db/mod.rs`: remove `mod push;`.
3. Update `crates/routine-server/src/messaging/mod.rs`: remove `pub mod ntfy;` and `pub mod unifiedpush;`; map `"waha"` to `WahaClient` and everything else to `NoopMessenger`.
4. Update `crates/routine-server/src/config.rs`: remove the 4 `ntfy_*` fields and env parsing; default `notification_provider` to `"waha"` if `!whatsapp_primary_chat_id.is_empty()` else `"none"`; simplify `primary_notification_target()`.
5. Update `crates/routine-server/src/http/mod.rs`: remove `/push/subscriptions`, `/push/register`, `/push/test` routes and handlers (`get_push_subscriptions`, `post_register_push`, `delete_register_push`, `post_test_push`, request structs).
6. Update `crates/routine-server/src/daemon/mod.rs`: remove `unifiedpush` imports, `has_up_subs`, and `unifiedpush::dispatch_to_all` blocks; `can_deliver_push = !primary_target.is_empty()`; keep `service.emit(SseEvent::Reminder { ... })` unconditional whenever a planned non-sleep block enters the lead window.
7. Update `AppConfig` test builders across all 7 integration test files (removing `ntfy_*` fields; in `hydration_integration_test.rs` and `settings_integration_test.rs`, set `notification_provider: "waha".into()` and `whatsapp_primary_chat_id: "test-chat@c.us".into()` so existing daemon mock-messenger tests continue validating hydration & module gating).
8. Update `docker-compose.yml` (remove `ntfy` service and `depends_on: [ntfy]` from `routine-server` and `routine-server-2`), `.env.example`, `.env.p2.example` (remove `NTFY_*`, set `NOTIFICATION_PROVIDER=none`), and `docs/deployment-home-server.md` (replace ntfy/UnifiedPush instructions with Android local notifications section).

- [ ] **Step 4: Run full Rust workspace tests to verify everything passes with 0 warnings**

Run: `cargo test --workspace`
Expected: PASS (0 failures, 0 warnings).

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "refactor(server,docker): remove ntfy and UnifiedPush in favor of local notifications"
```

---

### Task 2: Local Notification Models, Pure Planner & Freshness Decision Helpers in `mobile-kmp/shared`

**Files:**
- Delete: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/PushModels.kt`
- Delete: `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/PushPayloadTest.kt`
- Modify: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/network/RoutineApiClient.kt`
- Create: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/notifications/LocalNotificationModels.kt`
- Create: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/notifications/LocalNotificationPlanner.kt`
- Test: `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/notifications/LocalNotificationPlannerTest.kt`

**Interfaces:**
- Consumes: `ScheduleOverview`, `TimeBlock`, `BlockKind`, `BlockStatus`, `FeatureModules`, `HydrationStatus`, `WorkoutDashboardResponse`, `parseInstantOrNull` from `com.pedro.routine.model`.
- Produces (package `com.pedro.routine.notifications`):
  - `enum class LocalNotificationKind { BLOCK_REMINDER, MORNING_BRIEFING, EVENING_CHECKIN, HYDRATION, TEST }`
  - `@Serializable data class LocalNotificationPrefs(val enabled: Boolean = false, val blockRemindersEnabled: Boolean = true, val blockLeadMinutes: Int = 15, val morningBriefingEnabled: Boolean = true, val morningBriefingTime: String = "07:30", val eveningCheckinEnabled: Boolean = true, val eveningCheckinTime: String = "21:30")`
  - `@Serializable data class PlannedNotification(val id: String, val requestCode: Int, val kind: LocalNotificationKind, val fireAtEpochMs: Long, val title: String, val body: String, val blockId: String? = null, val blockKind: BlockKind? = null, val blockStartEpochMs: Long? = null, val blockDurationMinutes: Int? = null, val taskId: String? = null, val hydrationCupMl: Int? = null, val priority: Int = 3)`
  - `sealed interface PreFireDecision { data class Fire(val notification: PlannedNotification) : PreFireDecision; data class SkipAndReschedule(val reason: String) : PreFireDecision }`
  - `fun parseHhMmOrDefault(raw: String, fallbackHour: Int, fallbackMinute: Int): Pair<Int, Int>`
  - `fun isValidHhMm(raw: String): Boolean`
  - `fun deterministicRequestCode(id: String, usedCodes: MutableSet<Int>): Int`
  - `fun planLocalNotifications(nowEpochMs: Long, timeZone: TimeZone, prefs: LocalNotificationPrefs, modules: FeatureModules, overview: ScheduleOverview?, hydration: HydrationStatus?, workoutDashboard: WorkoutDashboardResponse?, lastHydrationFiredAtEpochMs: Long? = null, horizonHours: Int = 36, maxAlarms: Int = 64): List<PlannedNotification>`
  - `fun evaluateBlockPreFire(planned: PlannedNotification, nowEpochMs: Long, timeZone: TimeZone, freshOverview: ScheduleOverview, freshWorkouts: WorkoutDashboardResponse?, modules: FeatureModules): PreFireDecision`
  - `fun evaluateHydrationPreFire(planned: PlannedNotification, nowEpochMs: Long, freshHydration: HydrationStatus, freshOverview: ScheduleOverview?, modules: FeatureModules): PreFireDecision`
  - `fun refreshMorningBriefingCopy(planned: PlannedNotification, timeZone: TimeZone, freshOverview: ScheduleOverview, freshWorkouts: WorkoutDashboardResponse?, modules: FeatureModules): PlannedNotification`

- [ ] **Step 1: Write failing unit tests in `LocalNotificationPlannerTest.kt`**

Write focused tests covering every rule in Spec §4.2 and Review Focus #1 & #2:
1. `returns_empty_when_master_enabled_is_false`
2. `plans_block_reminders_skipping_sleep_completed_skipped_and_trained_today_gym_habit` (verifies `taskId`, `blockDurationMinutes`, `fireAt = start - lead`, next-workout text on linked gym habit when `trainedToday = false`, skipped when `trainedToday = true`)
3. `plans_morning_briefing_and_evening_checkin_within_36h_with_invalid_time_fallback` (verifies today/tomorrow summaries + fallback to `07:30`/`21:30` when time string invalid)
4. `hydration_grid_is_stable_across_repeated_syncs_and_ignores_stale_server_next_reminder` (Review Focus #1: server `nextReminderAt` set to `now + 1s` or past is ignored; two syncs 30 min apart with no log/fire produce the exact same next slot; after `lastHydrationFiredAtEpochMs` or `lastLoggedAt` updates, next slot shifts by `intervalMinutes`)
5. `hydration_skips_sleep_blocks_and_schedules_tomorrow_when_today_goal_reached`
6. `hydration_disabled_when_module_off_or_server_setting_off`
7. `respects_max_alarms_and_assigns_unique_positive_request_codes`
8. `block_and_hydration_freshness_decisions_skip_stale_and_fire_when_valid` (Review Focus #2: `evaluateBlockPreFire` skips when block completed, missing, skipped, moved >5 min, or gym habit trained today; fires when still planned within 5 min; `evaluateHydrationPreFire` skips when goal reached, disabled, sleeping, or logged within interval; fires with updated `todayTotalMl / dailyGoalMl` copy otherwise)

- [ ] **Step 2: Run shared JVM tests to verify they fail**

Run: `cd mobile-kmp && ./gradlew :shared:jvmTest`
Expected: FAIL (unresolved `com.pedro.routine.notifications.*`).

- [ ] **Step 3: Delete legacy `PushModels.kt`/`PushPayloadTest.kt`, clean `RoutineApiClient.kt`, and implement `LocalNotificationModels.kt` & `LocalNotificationPlanner.kt`**

1. Delete `PushModels.kt` and `PushPayloadTest.kt`.
2. Remove `registerPushEndpoint`, `unregisterPushEndpoint`, `sendTestPush`, `RegisterPushBody`, `UnregisterPushBody`, `TestPushBody`, and unused `PushTestResponse` import from `RoutineApiClient.kt`.
3. Implement `LocalNotificationModels.kt` with exact signatures above.
4. Implement `LocalNotificationPlanner.kt` following Spec §4.2 rules (FNV-1a 32-bit hash for `deterministicRequestCode` masked to `1..0x7FFFFFFE` with linear probing against `usedCodes`; deterministic hydration grid anchored on `maxOfNotNull(lastLoggedAtToday, lastHydrationFiredAtToday)` or `windowStartToday`, jumping past active `BlockKind.SLEEP` blocks when `respectSleepBlocks == true`; exact pt-BR copy matching the spec).

- [ ] **Step 4: Run shared JVM tests to verify all pass**

Run: `cd mobile-kmp && ./gradlew :shared:jvmTest`
Expected: PASS (0 failures, 0 warnings).

- [ ] **Step 5: Commit**

```bash
git add mobile-kmp/shared
git commit -m "feat(mobile-shared): add pure local notification planner and remove UnifiedPush models"
```

---

### Task 3: Android Local Notification Store, Coordinator & Upgrade Migration

**Files:**
- Create: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/notifications/LocalNotificationStore.kt`
- Test: `mobile-kmp/androidApp/src/test/kotlin/com/pedro/routine/android/notifications/LocalNotificationCoordinatorTest.kt`

**Interfaces:**
- Consumes: `LocalNotificationPrefs`, `PlannedNotification`, `LocalNotificationKind`, `planLocalNotifications` from Task 2; `ScheduleOverview`, `HydrationStatus`, `WorkoutDashboardResponse`, `FeatureModules`.
- Produces (package `com.pedro.routine.android.notifications`):
  - `data class LocalNotificationRuntimeState(val prefs: LocalNotificationPrefs = LocalNotificationPrefs(), val activeAlarms: List<PlannedNotification> = emptyList(), val lastHydrationFiredAtEpochMs: Long? = null, val lastSyncEpochMs: Long? = null, val lastSyncError: String? = null, val statusMessage: String? = null)`
  - `data class CachedNotificationData(val overview: ScheduleOverview? = null, val hydration: HydrationStatus? = null, val workoutDashboard: WorkoutDashboardResponse? = null, val modules: FeatureModules = FeatureModules())`
  - `interface AlarmBackend { fun canScheduleExact(): Boolean; fun scheduleExact(requestCode: Int, notificationId: String, fireAtEpochMs: Long); fun scheduleInexact(requestCode: Int, notificationId: String, fireAtEpochMs: Long); fun cancel(requestCode: Int, notificationId: String) }`
  - `interface NotificationPersistence { fun loadState(): LocalNotificationRuntimeState; fun saveState(state: LocalNotificationRuntimeState); fun loadCachedSnapshot(): CachedNotificationData; fun saveCachedSnapshot(data: CachedNotificationData); fun loadFiredIds(): Map<String, Long>; fun saveFiredIds(fired: Map<String, Long>); fun hasInitializedPrefs(): Boolean; fun consumeLegacyUnifiedPushEnabled(): Boolean }`
  - `class SharedPrefsNotificationPersistence(context: Context) : NotificationPersistence`
  - `class LocalNotificationCoordinator(persistence: NotificationPersistence, alarmBackend: AlarmBackend, hasNotificationPermission: () -> Boolean, clockMs: () -> Long, timeZone: () -> TimeZone)` with:
    - `fun migrateLegacyIfNeeded(): Boolean`
    - `fun rescheduleFromData(overview: ScheduleOverview?, hydration: HydrationStatus?, workoutDashboard: WorkoutDashboardResponse?, modules: FeatureModules, syncedNow: Boolean = false): LocalNotificationRuntimeState`
    - `fun rescheduleFromCache(): LocalNotificationRuntimeState`
    - `fun updatePrefs(transform: (LocalNotificationPrefs) -> LocalNotificationPrefs): LocalNotificationRuntimeState`
    - `fun cancelAll(clearCache: Boolean = false): LocalNotificationRuntimeState`
    - `fun markFired(notificationId: String, kind: LocalNotificationKind)`
    - `fun isAlreadyFired(notificationId: String): Boolean`
    - `fun findActiveAlarm(notificationId: String): PlannedNotification?`
    - `fun recordSyncError(message: String?): LocalNotificationRuntimeState`
  - `object LocalNotificationStateBus { val state: StateFlow<LocalNotificationRuntimeState>; fun emit(state: LocalNotificationRuntimeState); fun refreshFrom(context: Context) }`

- [ ] **Step 1: Write failing unit tests in `LocalNotificationCoordinatorTest.kt`**

Using in-memory fake `NotificationPersistence` and fake `AlarmBackend` (no Robolectric needed; fast JVM unit tests under `:androidApp:testDebugUnitTest`):
1. `store_migrates_legacy_unifiedpush_only_when_enabled_and_permission_granted` (Review Focus #4: verifies auto-enable when legacy `enabled == true` + permission granted; stays disabled when permission denied or legacy false; runs only once).
2. `scheduler_falls_back_to_inexact_alarm_when_exact_denied_or_throws_security_exception` (Review Focus #3: tests both `canScheduleExact() == false` and `scheduleExact()` throwing `SecurityException`, asserting `scheduleInexact()` is called and active alarms are persisted).
3. `reschedule_cancels_removed_alarms_skips_fired_ids_and_cancel_all_clears_everything` (Review Focus #5: schedules 2 alarms, marks 1 fired, reschedules with 1 removed + 1 new → verifies removed alarm cancelled, fired ID not rescheduled, then `cancelAll()` cancels all remaining alarms; also verifies fired IDs older than 48h are pruned).
4. `mark_fired_for_hydration_updates_last_hydration_fired_anchor_for_next_plan`

- [ ] **Step 2: Run Android unit tests to verify they fail**

Run: `cd mobile-kmp && ./gradlew :androidApp:testDebugUnitTest`
Expected: FAIL (unresolved `LocalNotificationCoordinator` and related types).

- [ ] **Step 3: Implement `LocalNotificationStore.kt`**

Implement `LocalNotificationRuntimeState`, `CachedNotificationData`, `AlarmBackend`, `NotificationPersistence`, `SharedPrefsNotificationPersistence` (backing `SharedPreferences("linity_local_notifications")` and one-time upgrade check/clear of `SharedPreferences("routine_unifiedpush_prefs")`), `LocalNotificationCoordinator` (diff-based cancel+schedule, exact-alarm check + `SecurityException` fallback to `scheduleInexact`, 48h `fired_ids` pruning, `lastHydrationFiredAtEpochMs` tracking), and `LocalNotificationStateBus`.

*(Note: legacy `push/*.kt` and `unifiedpush` gradle dependency remain untouched until Task 5 switches `MainActivity.kt` over so every intermediate commit compiles cleanly.)*

- [ ] **Step 4: Run `:shared:jvmTest` and `:androidApp:testDebugUnitTest`**

Run: `cd mobile-kmp && ./gradlew :shared:jvmTest :androidApp:testDebugUnitTest`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/notifications/LocalNotificationStore.kt mobile-kmp/androidApp/src/test/kotlin/com/pedro/routine/android/notifications/LocalNotificationCoordinatorTest.kt
git commit -m "feat(mobile-android): add local notification store, coordinator and UnifiedPush upgrade migration"
```

---

### Task 4: Android Alarm Scheduler, `WorkManager` Sync, Notification Helper (Quick Actions) & Receivers

**Files:**
- Create: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/notifications/LinityNotificationHelper.kt`
- Create: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/notifications/LocalNotificationScheduler.kt`
- Create: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/notifications/NotificationSyncWorker.kt`
- Create: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/notifications/NotificationAlarmReceiver.kt`
- Create: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/notifications/NotificationActionReceiver.kt`
- Create: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/notifications/NotificationBootReceiver.kt`
- Modify: `mobile-kmp/androidApp/src/main/AndroidManifest.xml`
- Test: `mobile-kmp/androidApp/src/test/kotlin/com/pedro/routine/android/notifications/NotificationReceiversTest.kt`

**Interfaces:**
- Consumes: `LocalNotificationCoordinator`, `LocalNotificationStateBus`, `SharedPrefsNotificationPersistence`, `AlarmBackend`, `CachedNotificationData` from Task 3; `evaluateBlockPreFire`, `evaluateHydrationPreFire`, `refreshMorningBriefingCopy`, `PlannedNotification` from Task 2; `RoutineApiClient`, `shouldCompleteWholeTask`, `SharedPrefsWidgetCacheStore`, `LinityTasksWidget`.
- Produces:
  - `LinityNotificationHelper.ensureChannels(context)`, `hasNotificationPermission(context)`, `showPlannedNotification(context, planned)`, `showTestNotification(context)`, `showActionErrorNotification(context, message)`.
  - `LocalNotificationScheduler.rescheduleFromData(...)`, `rescheduleFromCache(context)`, `updatePrefs(context, transform)`, `cancelAll(context, clearCache)`, `canScheduleExactAlarms(context)`, `ensurePeriodicSync(context)`, `syncNow(context): Boolean`, `migrateLegacyIfNeeded(context): Boolean`.
  - `NotificationActionExecutor` (testable class invoked by `NotificationActionReceiver`): `handleLogWater(cupMl): ActionOutcome`, `handleCompleteBlock(blockId, blockKind, taskId, durationMinutes): ActionOutcome`.
  - `NotificationBootReceiver.isAllowedBootAction(action: String?): Boolean`.

- [ ] **Step 1: Write failing tests in `NotificationReceiversTest.kt`**

Write focused unit tests covering:
1. `boot_receiver_allowlists_only_expected_system_actions` (accepts `BOOT_COMPLETED`, `TIME_SET`, `TIMEZONE_CHANGED`, `MY_PACKAGE_REPLACED`, `ACTION_SCHEDULE_EXACT_ALARM_PERMISSION_STATE_CHANGED`; rejects `null`, empty, arbitrary custom actions).
2. `action_executor_logs_water_refreshes_hydration_and_reschedules` (verifies `logWater(250)` called, hydration refreshed, reschedule triggered, returns `Success`).
3. `action_executor_completes_task_block_and_reports_task_progress_with_auto_reschedule` (verifies `setBlockStatus(blockId, COMPLETED)` + `reportTaskProgress(taskId, addActualMinutes = duration, markDone = true/false, autoReschedule = ...)` + reschedule; also tests non-TASK block only calls `setBlockStatus` without `reportTaskProgress`).
4. `action_executor_returns_error_message_on_network_failure` (Review Focus #2 companion: offline quick action returns user-visible error message rather than silent success).

- [ ] **Step 2: Run Android unit tests to verify they fail**

Run: `cd mobile-kmp && ./gradlew :androidApp:testDebugUnitTest`
Expected: FAIL (unresolved `NotificationActionExecutor` / `NotificationBootReceiver`).

- [ ] **Step 3: Implement Notification Helper, Scheduler, Sync Worker, Alarm/Action/Boot Receivers & Manifest declarations**

1. Create `com.pedro.routine.android.notifications.LinityNotificationHelper`:
   - Preserves the 3 channels (`linity_reminders`, `linity_briefings`, `linity_hydration`).
   - `showPlannedNotification(context, planned)`: checks `hasNotificationPermission(context)` dynamically, attaches tap `PendingIntent` (`MainActivity` with `EXTRA_OPEN_HYDRATION` for `HYDRATION`), attaches explicit `FLAG_IMMUTABLE` action `PendingIntent` to `NotificationActionReceiver` (`"+${cupMl} ml"` for `HYDRATION` when `hydrationCupMl != null`, `"Concluir"` for `BLOCK_REMINDER` when `blockId != null`), catches `SecurityException`.
   - `showTestNotification(context)`: posts immediate local test notification on `CHANNEL_REMINDERS`.
   - `showActionErrorNotification(context, message)`: posts low-priority feedback notification if a background quick action fails offline.
2. Create `LocalNotificationScheduler.kt` & `NotificationSyncWorker.kt` (30-min periodic sync with `NetworkType.CONNECTED`, 10s fetch timeout, updates local cache + reschedules alarms + updates widget cache).
3. Create `NotificationAlarmReceiver.kt` (`goAsync()`, 4s overall timeout / 3s server pre-check timeout using `evaluateBlockPreFire`, `evaluateHydrationPreFire`, `refreshMorningBriefingCopy`; on `SkipAndReschedule` calls `rescheduleFromData`; on network error/timeout fires cached notification; marks `fired_ids` and `lastHydrationFiredAtEpochMs`).
4. Create `NotificationActionReceiver.kt` + `NotificationActionExecutor` (`goAsync()`, 8s timeout; immediately cancels notification ID on tray, executes API mutation + refresh + reschedule + widget refresh, or posts `showActionErrorNotification` on failure).
5. Create `NotificationBootReceiver.kt` (validates `isAllowedBootAction(intent?.action)`, calls `migrateLegacyIfNeeded`, `rescheduleFromCache`, `ensurePeriodicSync`, and enqueues one-time immediate `NotificationSyncWorker` on `MY_PACKAGE_REPLACED` when enabled).
6. Update `AndroidManifest.xml`: add `RECEIVE_BOOT_COMPLETED` and `SCHEDULE_EXACT_ALARM`; register `NotificationAlarmReceiver` (`exported="false"`), `NotificationActionReceiver` (`exported="false"`), and `NotificationBootReceiver` (`exported="true"` with the 5 system intent-filter actions).

- [ ] **Step 4: Run tests to verify all pass**

Run: `cd mobile-kmp && ./gradlew :shared:jvmTest :androidApp:testDebugUnitTest`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/notifications mobile-kmp/androidApp/src/main/AndroidManifest.xml mobile-kmp/androidApp/src/test/kotlin/com/pedro/routine/android/notifications/NotificationReceiversTest.kt
git commit -m "feat(mobile-android): add AlarmManager scheduler, WorkManager sync, quick actions and receivers"
```

---

### Task 5: Replace UnifiedPush UI with Local Notifications in Settings, Onboarding, Hydration & `MainActivity`, and Delete Legacy Push Files

**Files:**
- Delete: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/push/LinityPushService.kt`
- Delete: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/push/UnifiedPushManager.kt`
- Delete: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/push/UnifiedPushPrefs.kt`
- Delete: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/push/LinityNotificationHelper.kt`
- Modify: `mobile-kmp/gradle/libs.versions.toml`
- Modify: `mobile-kmp/androidApp/build.gradle.kts`
- Modify: `mobile-kmp/androidApp/src/main/AndroidManifest.xml` (remove `LinityPushService`)
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/SettingsScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WelcomeOnboardingScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/HydrationScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/TodayScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt`
- Modify: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/MainActivity.kt`

**Interfaces:**
- Consumes: `LocalNotificationPrefs`, `isValidHhMm` from Task 2; `LocalNotificationScheduler`, `LocalNotificationStateBus`, `LinityNotificationHelper` from Tasks 3–4.
- Produces:
  - `data class LocalNotificationUiState(val prefs: LocalNotificationPrefs = LocalNotificationPrefs(), val hasNotificationPermission: Boolean = true, val canScheduleExactAlarms: Boolean = true, val scheduledCount: Int = 0, val nextHydrationReminderEpochMs: Long? = null, val lastSyncEpochMs: Long? = null, val isSyncing: Boolean = false, val statusMessage: String? = null, val errorMessage: String? = null)` in `SettingsScreen.kt`.
  - Clean `RoutineApp` parameters replacing `pushUiState`/`onToggleUnifiedPush`/`onSendTestPush` with `localNotificationUiState: LocalNotificationUiState? = null`, `onToggleLocalNotifications: (Boolean) -> Unit = {}`, `onUpdateLocalNotificationPrefs: ((LocalNotificationPrefs) -> LocalNotificationPrefs) -> Unit = {}`, `onSendTestNotification: () -> Unit = {}`, `onSyncNotificationsNow: () -> Unit = {}`, `onOpenNotificationSettings: () -> Unit = {}`, `onOpenExactAlarmSettings: () -> Unit = {}`.

- [ ] **Step 1: Verify zero remaining `UnifiedPush` / `ntfy` references plan & update Compose UI contracts**

1. Replace `UnifiedPushUiState` with `LocalNotificationUiState` in `SettingsScreen.kt`:
   - Build `LocalNotificationSettingsCard`:
     - Header `"Notificações Locais"` + badge (`"Ativo (N)"` / `"Sem permissão"` / `"Desativado"`).
     - Master switch `"Ativar notificações neste aparelho"`.
     - `!hasNotificationPermission` warning row + `"Abrir ajustes"`.
     - `prefs.enabled && !canScheduleExactAlarms` subtle row + `"Permitir exato"`.
     - When `prefs.enabled`:
       - `"Lembretes de blocos"` switch + lead-time chips (`5 min`, `10 min`, `15 min`, `30 min`).
       - `"Briefing matinal"` switch + clickable time pill (`07:30`) opening a compact `AlertDialog` with preset chips (`06:30`, `07:00`, `07:30`, `08:00`, `08:30`) and validated `HH:MM` text field.
       - `"Check-in noturno"` switch + clickable time pill (`21:30`) opening the same `HH:MM` dialog with presets (`20:30`, `21:00`, `21:30`, `22:00`).
       - `"Lembretes de hidratação"` switch wired directly to `store.updateHydrationSettings(enabled = ...)` (`hydration.settings.enabled`) when `modules.hydration` is ON (showing interval/window subtitle), or disabled note when `modules.hydration` is OFF.
       - Status summary line (`"N alertas agendados · Último sync: HH:MM"` formatted in local device timezone).
       - Action buttons: `"Testar notificação"` and `"Sincronizar agora"`.
2. Update `WelcomeOnboardingScreen.kt` Step 5 (`OnboardingFinishStep`):
   - Replace UnifiedPush card with clean **Notificações Locais** switch (`"Ativar lembretes neste aparelho"`, subtitle explaining no external app needed, permission warning + `"Abrir ajustes"` if blocked).
3. Update `HydrationScreen.kt` & `TodayScreen.kt` (`HydrationTodayCard`):
   - Accept `localNotificationUiState: LocalNotificationUiState? = null` (or `nextLocalHydrationReminderEpochMs: Long?` + `localNotificationsDisabled: Boolean`).
   - Update line 1169 copy from `"Dispara via UnifiedPush/ntfy quando passar o intervalo sem beber."` to `"Dispara uma notificação local neste aparelho quando passar o intervalo sem beber."`.
   - When on Android (`localNotificationUiState != null`): display `"Próximo lembrete às HH:MM"` from `nextHydrationReminderEpochMs` (formatted in local timezone), and if `!localNotificationUiState.prefs.enabled`, show a subtle note `"Notificações locais desativadas nos Ajustes"` instead of a stale server timestamp.
4. Update `RoutineApp.kt` to wire `localNotificationUiState` and all callbacks into `SettingsScreen`, `WelcomeOnboardingScreen`, `HydrationScreen`, and `TodayScreen`.
5. Update `MainActivity.kt`:
   - Switch imports from `.push.*` to `.notifications.*`.
   - On `onCreate`: call `LinityNotificationHelper.ensureChannels`, `LocalNotificationScheduler.migrateLegacyIfNeeded`, `LocalNotificationStateBus.refreshFrom`, and `LocalNotificationScheduler.ensurePeriodicSync` if enabled.
   - Implement 3-state `POST_NOTIFICATIONS` permission flow (`hasNotificationPermission` checked dynamically → `shouldShowRequestPermissionRationale` Compose `AlertDialog` → `ActivityResultContracts.RequestPermission()` → permanent denial redirects/guides to `Settings.ACTION_APP_NOTIFICATION_SETTINGS`).
   - Add `openExactAlarmSettings()` (`Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM` on API 31+, fallback to app details settings).
   - Add debounced `LaunchedEffect` (400 ms) observing `state.overview`, `state.hydration`, `state.workoutDashboard`, `state.effectiveModules`, `localNotifState.prefs` to call `LocalNotificationScheduler.rescheduleFromData(...)` on `Dispatchers.IO` when `prefs.enabled && state.config.isConfigured`.
   - When server URL changes or becomes unconfigured, call `LocalNotificationScheduler.cancelAll(applicationContext, clearCache = true)`.
   - Refresh `hasNotificationPermission`, `canScheduleExactAlarms`, and `LocalNotificationStateBus` in `onResume()`.
6. Delete all 4 files under `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/push/`, remove `<service android:name=".push.LinityPushService" ... />` from `AndroidManifest.xml`, and remove `unifiedpush` from `libs.versions.toml` and `androidApp/build.gradle.kts`.

- [ ] **Step 2: Run full verification across Rust and Android (unit tests + debug APK build + grep audit)**

Run:
1. `cargo test --workspace`
2. `cd mobile-kmp && ./gradlew :shared:jvmTest :androidApp:testDebugUnitTest :androidApp:assembleDebug`
3. `git grep -i "ntfy\|unifiedpush" -- . ':!docs/superpowers' ':!crates/routine-server/migrations/0005_push_subscriptions.sql'`
Expected:
- `cargo test --workspace`: PASS, 0 failures, 0 warnings.
- Gradle tests + `:androidApp:assembleDebug`: BUILD SUCCESSFUL, 0 warnings.
- `git grep`: 0 matches outside `docs/superpowers/`, `migrations/0005_push_subscriptions.sql`, `.gitignore`, and the single one-time legacy migration key `"routine_unifiedpush_prefs"` in `LocalNotificationStore.kt`.

- [ ] **Step 3: Commit**

```bash
git add -A
git commit -m "feat(mobile): wire local notifications UI, permissions and remove UnifiedPush"
```
