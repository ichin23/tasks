# Linity Brand & "Radar de Tarefas" Widget Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rebrand the Android app to **Linity** with the approved Concept 3 interlocking prism Adaptive Icon and ship an interactive Jetpack Glance home screen widget ("Radar de Tarefas") that surfaces upcoming tasks prioritized by overdue/urgency status.

**Architecture:** All urgency classification, deadline inheritance, sorting, PT-BR badge formatting, and optimistic task removal live as pure Kotlin in `mobile-kmp/shared` (`commonMain`, fully unit-tested on JVM). The Android app module (`mobile-kmp/androidApp`) adds the lossless vector Adaptive Icon + Monochrome icon, shares existing `routine_mobile_prefs` credentials/theme with a local `linity_widget_cache` snapshot store, and renders a responsive Jetpack Glance `SizeMode.Exact` checklist widget synchronized from both in-app state updates and Glance background/action callbacks.

**Tech Stack:** Kotlin Multiplatform (`2.3.20`), Compose Multiplatform (`1.10.3`), Android AGP `9.1.1` (`minSdk 26`, `compileSdk 36`), Jetpack Glance (`androidx.glance:glance-appwidget` + `glance-material3`), `kotlinx-datetime`, `kotlinx-serialization`, Ktor (`RoutineApiClient`).

**Spec:** [docs/superpowers/specs/2026-12-29-linity-brand-and-widget-design.md](../specs/2026-12-29-linity-brand-and-widget-design.md)

## Global Constraints

- Zero backend (`crates/routine-server` / `crates/routine-core`) or Desktop (`crates/routine-desktop`) changes; `cargo test --workspace` must remain green.
- Preserve `applicationId = "com.pedro.routine.android"` in `mobile-kmp/androidApp/build.gradle.kts` so APK updates keep saved server URL and auth token.
- Jetpack Glance dependencies live **only** in `mobile-kmp/androidApp`; `mobile-kmp/shared` and `mobile-kmp/composeApp` `commonMain` must stay iOS-compatible.
- Glance canonical requirements: `override val sizeMode: SizeMode = SizeMode.Exact`, `@dimen/...` references in `appwidget-provider` XML, `<receiver>` registered in `AndroidManifest.xml` inside `<application>` after `<activity>`, `GlanceModifier.background(Color)` for solid colors and `androidx.glance.color.ColorProvider(day, night)` / `androidx.glance.unit.ColorProvider` for text/icon colors.
- All user-facing copy in natural PT-BR; date/deadline calculations use `TimeZone.currentSystemDefault()`.
- Widget reads `server_url`, `auth_token`, and `dark_theme` from existing `SharedPreferences("routine_mobile_prefs", Context.MODE_PRIVATE)`.

## Review Focus

1. **Project deadline inheritance:** A task with `task.deadlineAt == null` inside a project with an overdue or today `project.deadlineAt` must inherit `project.deadlineAt` (matching `crates/routine-core/src/scheduler.rs`) instead of looking unscheduled/non-urgent.
2. **Rescheduled past block false-positive:** A task with a past `PLANNED` block (`endAt < now`) that already has a future scheduled `TASK` block (`nextBlock != null`) must **not** be falsely marked `OVERDUE`; only an unrecovered past block (`nextBlock == null` and `remainingMinutes > 0`) triggers `"Bloco perdido"`.
3. **Archived/done projects & malformed timestamps:** Pending tasks under `ARCHIVED`/`DONE` projects must be excluded, and blank/invalid ISO strings in `deadlineAt` or `startAt` must never throw exceptions.
4. **Optimistic check-off rollback & duplicate taps:** Tapping a task's checkbox twice rapidly must not fire duplicate `reportTaskProgress` calls, and a network error must restore the task to the widget cache with `"Falha ao concluir · toque ↻"` instead of silently losing it.
5. **SingleTop `+` deep-link when app is already running:** Tapping `+` on the widget while `Linity` is already in memory must still trigger `QuickAddSheet` via `onNewIntent` (not only cold-start `onCreate`), and dismiss any open Settings/Focus overlay.

---

### Task 1: Shared Urgency Ranking Engine (`WidgetTaskRadar`)

**Files:**
- Create: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/WidgetTaskRadar.kt`
- Test: `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/WidgetTaskRadarTest.kt`

**Interfaces:**
- Consumes: `ScheduleOverview`, `Task`, `TaskStatus`, `Project`, `ProjectStatus`, `Priority`, `TimeBlock`, `BlockKind`, `BlockStatus`, `parseInstantOrNull`, `parseLocalDateTimeOrNull`, `formatDurationMinutes`, `formatLocalTime`, `formatShortDayMonth`, `weekdayShortPt` from `com.pedro.routine.model`.
- Produces:
  - `enum class UrgencyTier { OVERDUE, URGENT, UPCOMING }`
  - `data class WidgetTaskItem(val taskId: String, val title: String, val subtitle: String, val urgencyTier: UrgencyTier, val badgeText: String?, val effectivePriority: Priority, val nextBlockStartIso: String?, val effectiveDeadlineIso: String?)`
  - `data class WidgetTaskRadarSnapshot(val items: List<WidgetTaskItem>, val overdueCount: Int, val urgentCount: Int, val totalPendingCount: Int, val headerStatusText: String)`
  - `fun buildWidgetTaskRadar(overview: ScheduleOverview, now: Instant, timeZone: TimeZone = TimeZone.currentSystemDefault(), maxItems: Int = 20): WidgetTaskRadarSnapshot`
  - `fun removeTaskOptimistically(overview: ScheduleOverview, taskId: String): ScheduleOverview`

- [ ] **Step 1: Write the failing unit tests in `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/WidgetTaskRadarTest.kt`**

```kotlin
package com.pedro.routine

import com.pedro.routine.model.BlockKind
import com.pedro.routine.model.BlockStatus
import com.pedro.routine.model.Priority
import com.pedro.routine.model.Project
import com.pedro.routine.model.ProjectStatus
import com.pedro.routine.model.ScheduleOverview
import com.pedro.routine.model.Task
import com.pedro.routine.model.TaskStatus
import com.pedro.routine.model.TimeBlock
import com.pedro.routine.model.UrgencyTier
import com.pedro.routine.model.buildWidgetTaskRadar
import com.pedro.routine.model.removeTaskOptimistically
import kotlinx.datetime.Instant
import kotlinx.datetime.TimeZone
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class WidgetTaskRadarTest {
    private val tz = TimeZone.of("America/Sao_Paulo") // UTC-3
    private val now = Instant.parse("2026-12-29T18:00:00Z") // 15:00 local

    @Test
    fun ranksOverdueThenUrgentThenUpcomingAndFormatsPtBrHeader() {
        val projects = listOf(
            Project(id = "p-tcc", name = "TCC", priority = Priority.HIGH),
            Project(id = "p-fac", name = "Faculdade", priority = Priority.MEDIUM),
        )
        val tasks = listOf(
            Task(id = "t-up", projectId = "p-fac", title = "Estudar grafos", estimatedMinutes = 90),
            Task(id = "t-today", projectId = "p-fac", title = "Enviar lista", estimatedMinutes = 45, deadlineAt = "2026-12-29T21:00:00Z"),
            Task(id = "t-old", projectId = "p-tcc", title = "Entregar capítulo", estimatedMinutes = 60, deadlineAt = "2026-12-27T18:00:00Z"),
            Task(id = "t-done", projectId = "p-tcc", title = "Já concluída", estimatedMinutes = 30, status = TaskStatus.DONE),
        )
        val blocks = listOf(
            TimeBlock(id = "b1", kind = BlockKind.TASK, refId = "t-up", title = "Estudar grafos", startAt = "2026-12-29T22:30:00Z", endAt = "2026-12-30T00:00:00Z"),
        )
        val radar = buildWidgetTaskRadar(ScheduleOverview("2026-12-29T18:00:00Z", blocks, projects, tasks), now, tz)

        assertEquals(listOf("t-old", "t-today", "t-up"), radar.items.map { it.taskId })
        assertEquals(UrgencyTier.OVERDUE, radar.items[0].urgencyTier)
        assertEquals("Atrasada 2d", radar.items[0].badgeText)
        assertEquals(UrgencyTier.URGENT, radar.items[1].urgencyTier)
        assertEquals("Hoje 18:00", radar.items[1].badgeText)
        assertEquals(UrgencyTier.UPCOMING, radar.items[2].urgencyTier)
        assertTrue(radar.items[2].subtitle.contains("Hoje 19:30"))
        assertEquals(1, radar.overdueCount)
        assertEquals(1, radar.urgentCount)
        assertEquals(3, radar.totalPendingCount)
        assertEquals("1 atrasada", radar.headerStatusText)
    }

    @Test
    fun inheritsProjectDeadlineWhenTaskDeadlineIsNull() {
        val project = Project(id = "p1", name = "Sprint", priority = Priority.MEDIUM, deadlineAt = "2026-12-29T15:00:00Z")
        val task = Task(id = "t1", projectId = "p1", title = "Deploy", estimatedMinutes = 30, deadlineAt = null)
        val radar = buildWidgetTaskRadar(ScheduleOverview("2026-12-29T18:00:00Z", emptyList(), listOf(project), listOf(task)), now, tz)

        assertEquals(UrgencyTier.OVERDUE, radar.items.single().urgencyTier)
        assertEquals("Atrasada 3h", radar.items.single().badgeText)
    }

    @Test
    fun missedBlockOnlyMarksOverdueWhenNoFutureBlockExists() {
        val project = Project(id = "p1", name = "Estudo", priority = Priority.MEDIUM)
        val tUnrecovered = Task(id = "t1", projectId = "p1", title = "Sem replanejar", estimatedMinutes = 60, remainingMinutes = 60)
        val tRescheduled = Task(id = "t2", projectId = "p1", title = "Reagendada", estimatedMinutes = 60, remainingMinutes = 60)
        val blocks = listOf(
            TimeBlock(id = "b1", kind = BlockKind.TASK, refId = "t1", title = "Sem replanejar", startAt = "2026-12-29T12:00:00Z", endAt = "2026-12-29T13:00:00Z", status = BlockStatus.MISSED),
            TimeBlock(id = "b2", kind = BlockKind.TASK, refId = "t2", title = "Reagendada", startAt = "2026-12-29T12:00:00Z", endAt = "2026-12-29T13:00:00Z", status = BlockStatus.PLANNED),
            TimeBlock(id = "b3", kind = BlockKind.TASK, refId = "t2", title = "Reagendada", startAt = "2026-12-29T20:00:00Z", endAt = "2026-12-29T21:00:00Z", status = BlockStatus.PLANNED),
        )
        val radar = buildWidgetTaskRadar(ScheduleOverview("2026-12-29T18:00:00Z", blocks, listOf(project), listOf(tUnrecovered, tRescheduled)), now, tz)

        assertEquals(UrgencyTier.OVERDUE, radar.items.first { it.taskId == "t1" }.urgencyTier)
        assertEquals("Bloco perdido", radar.items.first { it.taskId == "t1" }.badgeText)
        assertEquals(UrgencyTier.UPCOMING, radar.items.first { it.taskId == "t2" }.urgencyTier)
    }

    @Test
    fun excludesArchivedAndDoneProjectsAndToleratesMalformedTimestamps() {
        val projects = listOf(
            Project(id = "p-arch", name = "Antigo", priority = Priority.CRITICAL, status = ProjectStatus.ARCHIVED),
            Project(id = "p-ok", name = "Atual", priority = Priority.LOW),
        )
        val tasks = listOf(
            Task(id = "t-arch", projectId = "p-arch", title = "Ignorar", estimatedMinutes = 30),
            Task(id = "t-bad", projectId = "p-ok", title = "Data inválida", estimatedMinutes = 30, deadlineAt = "not-a-date"),
        )
        val radar = buildWidgetTaskRadar(ScheduleOverview("2026-12-29T18:00:00Z", emptyList(), projects, tasks), now, tz)

        assertEquals(listOf("t-bad"), radar.items.map { it.taskId })
        assertEquals(UrgencyTier.UPCOMING, radar.items.single().urgencyTier)
        assertNull(radar.items.single().badgeText)
    }

    @Test
    fun emptyStateAndOptimisticRemovalWorkCleanly() {
        val project = Project(id = "p1", name = "Casa", priority = Priority.HIGH)
        val task = Task(id = "t1", projectId = "p1", title = "Pagar conta", estimatedMinutes = 15)
        val block = TimeBlock(id = "b1", kind = BlockKind.TASK, refId = "t1", title = "Pagar conta", startAt = "2026-12-29T19:00:00Z", endAt = "2026-12-29T19:15:00Z")
        val overview = ScheduleOverview("2026-12-29T18:00:00Z", listOf(block), listOf(project), listOf(task))

        val updated = removeTaskOptimistically(overview, "t1")
        val radar = buildWidgetTaskRadar(updated, now, tz)

        assertTrue(radar.items.isEmpty())
        assertEquals(0, radar.totalPendingCount)
        assertEquals("Tudo em dia", radar.headerStatusText)
        assertTrue(updated.blocks.isEmpty())
    }
}
```

- [ ] **Step 2: Run `:shared:jvmTest` to verify failure**

Run: `cd mobile-kmp && ./gradlew :shared:jvmTest`
Expected: FAIL (unresolved reference `WidgetTaskRadar` / `buildWidgetTaskRadar`).

- [ ] **Step 3: Implement `WidgetTaskRadar.kt` in `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/WidgetTaskRadar.kt`**

Implement `UrgencyTier`, `WidgetTaskItem`, `WidgetTaskRadarSnapshot`, `buildWidgetTaskRadar(...)`, and `removeTaskOptimistically(...)` matching Section 6.1 of the spec:
- Filter tasks to `status in setOf(TaskStatus.TODO, TaskStatus.IN_PROGRESS)` and project status not in `setOf(ProjectStatus.ARCHIVED, ProjectStatus.DONE)`.
- Compute `effectivePriority = task.priorityOverride ?: project?.priority ?: Priority.MEDIUM` and `effectiveDeadline = task.deadlineAt ?: project?.deadlineAt`.
- `nextBlock`: earliest non-completed, non-skipped `TASK` block for `task.id` with parsed `endAt >= now`.
- Overdue badge formatting: `days >= 1` → `"Atrasada ${days}d"`, `hours >= 1` → `"Atrasada ${hours}h"`, else `"Atrasada"`; missed unrecovered slot (`nextBlock == null && task.remainingMinutes > 0` with any past `TASK` block where `endAt < now && status != COMPLETED && status != SKIPPED`) → `"Bloco perdido"`.
- Urgent badge formatting: due today local date → `"Hoje"` if `23:59` else `"Hoje HH:mm"`; due within next 24h (tomorrow) → `"Amanhã HH:mm"`; else `CRITICAL` → `"Crítica"`, `HIGH` → `"Alta"`.
- Upcoming badge: `"Amanhã"` if deadline is tomorrow local date, `"DD/MM"` if deadline within 7 days, else `null`.
- Subtitle: join non-blank `[project?.name, nextSlotLabel ?: formatDurationMinutes(task.remainingMinutes)]` with `" · "`, where `nextSlotLabel` formats as `"Hoje HH:mm"`, `"Amanhã HH:mm"`, or `"${weekdayShortPt(date.dayOfWeek)} HH:mm"`.
- Deterministic comparator per Section 6.1 (`OVERDUE` → `URGENT` → `UPCOMING`), then take `maxItems` while keeping full counts (`overdueCount`, `urgentCount`, `totalPendingCount`).
- Header status text: singular/plural PT-BR (`"1 atrasada"` / `"N atrasadas"`, `"1 urgente"` / `"N urgentes"`, `"1 pendente"` / `"N pendentes"`, `"Tudo em dia"`).
- `removeTaskOptimistically`: marks matching task `TaskStatus.DONE` (or filters it out of `tasks`) and drops its non-completed `TASK` blocks from `overview.blocks`.

- [ ] **Step 4: Run `:shared:jvmTest` to verify all tests pass**

Run: `cd mobile-kmp && ./gradlew :shared:jvmTest`
Expected: PASS (`WidgetTaskRadarTest` + all existing shared tests green).

- [ ] **Step 5: Commit Task 1**

```bash
git add docs/superpowers/specs/2026-12-29-linity-brand-and-widget-design.md \
        docs/superpowers/plans/2026-12-29-linity-brand-and-widget.md \
        mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/WidgetTaskRadar.kt \
        mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/WidgetTaskRadarTest.kt
git commit -m "feat(shared): add WidgetTaskRadar urgency ranking engine and tests"
```

---

### Task 2: Linity Brand Identity & Android Adaptive Icon

**Files:**
- Modify: `mobile-kmp/androidApp/src/main/res/values/strings.xml`
- Modify: `mobile-kmp/androidApp/src/main/AndroidManifest.xml`
- Create: `mobile-kmp/androidApp/src/main/res/drawable/ic_launcher_background.xml`
- Create: `mobile-kmp/androidApp/src/main/res/drawable/ic_launcher_foreground.xml`
- Create: `mobile-kmp/androidApp/src/main/res/drawable/ic_launcher_monochrome.xml`
- Create: `mobile-kmp/androidApp/src/main/res/drawable/ic_linity_mark.xml`
- Create: `mobile-kmp/androidApp/src/main/res/mipmap-anydpi-v26/ic_launcher.xml`
- Create: `mobile-kmp/androidApp/src/main/res/mipmap-anydpi-v26/ic_launcher_round.xml`

**Interfaces:**
- Produces:
  - `@string/app_name` = `"Linity"`
  - `@string/widget_tasks_name` = `"Linity · Próximas Tarefas"`
  - `@string/widget_tasks_description` = `"Veja próximas tarefas, destaques de urgência e conclua direto da tela inicial."`
  - `@drawable/ic_linity_mark` (24dp vector mark reused by the Glance widget header in Task 4)
  - `@mipmap/ic_launcher` and `@mipmap/ic_launcher_round`

- [ ] **Step 1: Update `strings.xml` with `Linity` app name and widget strings**

Update `mobile-kmp/androidApp/src/main/res/values/strings.xml` to set `app_name` to `Linity` and add `widget_tasks_name`, `widget_tasks_description`, `widget_refresh_cd` (`"Atualizar tarefas"`), `widget_add_cd` (`"Nova tarefa"`), `widget_complete_cd` (`"Concluir tarefa"`).

- [ ] **Step 2: Create the Concept 3 lossless Android Vector Drawables and Adaptive Icon mipmaps**

Create all 6 XML files faithfully matching Section 5.2 (and reference artwork `logo_unique_3_prism_1798572059993.jpg`):
- `ic_launcher_background.xml`: `108dp × 108dp` vector with deep ink `#0A0D14` base + subtle centered radial gradient `#162442` → `#0A0D14`.
- `ic_launcher_foreground.xml`: `108dp × 108dp` vector with the two 180°-symmetric interlocking 45°-rotated folded ribbons centered inside `[24..84]` (60dp inside the 66dp safe zone), using `<aapt:attr name="android:fillColor">` linear gradients:
  - Upper-left ribbon (`#F2F5FC` → `#DCE8FF`) + inner fold shadow (`#B4C7E6` → `#DCE8FF`)
  - Lower-right ribbon (`#6EA0FF` → `#4FD8B8`) + inner fold shadow (`#356AD4` → `#4B92E8`)
  - Framing a clean rotated negative-space diamond in the center.
- `ic_launcher_monochrome.xml`: `108dp × 108dp` single-color (`#FFFFFF`) silhouette of the two interlocking ribbons with crisp negative-space gaps between the halves so Material You themed icons look razor-sharp.
- `ic_linity_mark.xml`: `24dp × 24dp` tight-bounded version of the same two gradient ribbons for the widget header.
- `mipmap-anydpi-v26/ic_launcher.xml` and `ic_launcher_round.xml`: `<adaptive-icon>` pointing to `@drawable/ic_launcher_background`, `@drawable/ic_launcher_foreground`, and `@drawable/ic_launcher_monochrome`.

- [ ] **Step 3: Wire icon and `singleTop` launchMode in `AndroidManifest.xml`**

Modify `mobile-kmp/androidApp/src/main/AndroidManifest.xml`:
- Add `android:icon="@mipmap/ic_launcher"` and `android:roundIcon="@mipmap/ic_launcher_round"` on `<application>`.
- Add `android:launchMode="singleTop"` on `.MainActivity` (required by Review Focus #5 so tapping `+` on the widget while Linity is open routes through `onNewIntent`).

- [ ] **Step 4: Verify Android build compiles all vectors and manifest cleanly**

Run: `cd mobile-kmp && ./gradlew :androidApp:assembleDebug`
Expected: `BUILD SUCCESSFUL` with zero AAPT2 / vector / gradient errors.

- [ ] **Step 5: Commit Task 2**

```bash
git add mobile-kmp/androidApp/src/main/res/values/strings.xml \
        mobile-kmp/androidApp/src/main/res/drawable/ic_launcher_background.xml \
        mobile-kmp/androidApp/src/main/res/drawable/ic_launcher_foreground.xml \
        mobile-kmp/androidApp/src/main/res/drawable/ic_launcher_monochrome.xml \
        mobile-kmp/androidApp/src/main/res/drawable/ic_linity_mark.xml \
        mobile-kmp/androidApp/src/main/res/mipmap-anydpi-v26/ic_launcher.xml \
        mobile-kmp/androidApp/src/main/res/mipmap-anydpi-v26/ic_launcher_round.xml \
        mobile-kmp/androidApp/src/main/AndroidManifest.xml
git commit -m "feat(android): rebrand app to Linity with Concept 3 adaptive icon"
```

---

### Task 3: Glance Dependencies, Shared Config/Snapshot Store & Widget Actions

**Files:**
- Modify: `mobile-kmp/gradle/libs.versions.toml`
- Modify: `mobile-kmp/androidApp/build.gradle.kts`
- Create: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/AndroidConfigStorage.kt`
- Create: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/widget/WidgetSnapshotStore.kt`
- Create: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/widget/WidgetSyncer.kt`
- Test: `mobile-kmp/androidApp/src/test/kotlin/com/pedro/routine/android/widget/WidgetSyncerTest.kt`

**Interfaces:**
- Consumes: `RoutineAppConfig`, `ConfigStorage`, `RoutineApiClient`, `ScheduleOverview`, `RoutineJson`, `removeTaskOptimistically` from `:shared`.
- Produces:
  - `class AndroidConfigStorage(context: Context) : ConfigStorage` (shared by `MainActivity` and widget code, reading/writing `"routine_mobile_prefs"`)
  - `data class WidgetCacheState(val overview: ScheduleOverview? = null, val lastSyncedEpochMs: Long? = null, val isOffline: Boolean = false, val lastError: String? = null)`
  - `interface WidgetCacheStore { fun load(): WidgetCacheState; fun save(state: WidgetCacheState) }`
  - `class SharedPrefsWidgetCacheStore(context: Context) : WidgetCacheStore` (uses `"linity_widget_cache"`)
  - `class WidgetTaskCoordinator(private val cacheStore: WidgetCacheStore, private val apiFactory: () -> WidgetTaskApi?, private val onRender: suspend () -> Unit, private val clockMs: () -> Long = { System.currentTimeMillis() })` with `suspend fun refresh()`, `suspend fun completeTask(taskId: String)` (optimistic update + rollback on error + in-flight dedup guard!)
  - `object LinityWidgetRuntime` holding the singleton coordinator factory for Glance `ActionCallback`s and `LinityTasksWidgetReceiver`.

- [ ] **Step 1: Add Jetpack Glance & JUnit test dependencies to `libs.versions.toml` and `androidApp/build.gradle.kts`**

Add Glance `1.1.1` (or `1.2.0-beta01` / latest stable `1.1.1` compatible with `compileSdk = 36` and AGP `9.1.1`) to `mobile-kmp/gradle/libs.versions.toml`:
- `glance = "1.1.1"` (check Maven resolution during build; bump to `1.2.0` if published cleanly on Google Maven for `compileSdk = 36`)
- `androidx-glance-appwidget`, `androidx-glance-material3`, `androidx-glance-preview`, `androidx-glance-appwidget-preview`
- Add `testImplementation(libs.kotlin.test)` + `testImplementation(libs.kotlinx.coroutines.test)` in `mobile-kmp/androidApp/build.gradle.kts`.

- [ ] **Step 2: Write failing unit tests for `WidgetTaskCoordinator` in `mobile-kmp/androidApp/src/test/kotlin/com/pedro/routine/android/widget/WidgetSyncerTest.kt`**

Test Review Focus #4 directly:
```kotlin
class WidgetSyncerTest {
    @Test
    fun completeTaskOptimisticallyRemovesAndSyncsOnSuccess() = runTest { /* asserts render #1 has task removed, API reportTaskProgress(markDone=true) called once, render #2 has refreshed overview and null error */ }

    @Test
    fun completeTaskRollsBackAndSetsErrorOnApiFailure() = runTest { /* asserts render #1 removed task, API throws IOException, render #2 restores original overview and sets lastError = "Falha ao concluir · toque ↻" */ }

    @Test
    fun duplicateConcurrentCompleteTaskIsIgnored() = runTest { /* launches two concurrent completeTask("t1") while API suspends; asserts reportTaskProgress called only once */ }

    @Test
    fun refreshFailurePreservesCachedOverviewAndMarksOffline() = runTest { /* asserts existing overview stays intact, isOffline = true */ }
}
```

- [ ] **Step 3: Run `:androidApp:testDebugUnitTest` to verify failure**

Run: `cd mobile-kmp && ./gradlew :androidApp:testDebugUnitTest`
Expected: FAIL (unresolved `WidgetTaskCoordinator`).

- [ ] **Step 4: Implement `AndroidConfigStorage.kt`, `WidgetSnapshotStore.kt`, and `WidgetSyncer.kt`**

- Extract `SharedPreferencesConfigStorage` from `MainActivity.kt` into `AndroidConfigStorage.kt` (keeping exact prefs name `"routine_mobile_prefs"` and keys `"server_url"`, `"auth_token"`, `"dark_theme"`, `"hide_sleep_in_week"`).
- Implement `WidgetCacheState`, `WidgetCacheStore`, and `SharedPrefsWidgetCacheStore` (serializing `ScheduleOverview` with `RoutineJson`, tolerating corrupted JSON by returning empty `WidgetCacheState()`).
- Implement `WidgetTaskApi` interface (`suspend fun fetchOverview(): ScheduleOverview`, `suspend fun completeTask(taskId: String)`, `fun close()`) backed by `RoutineApiClient` in production, always closing `RoutineApiClient` in `finally`.
- Implement `WidgetTaskCoordinator` with `Mutex` + `inFlightTaskIds: MutableSet<String>` preventing duplicate taps, optimistic update via `removeTaskOptimistically`, server call + refresh, and clean rollback with `"Falha ao concluir · toque ↻"` on failure.

- [ ] **Step 5: Run `:androidApp:testDebugUnitTest` to verify all unit tests pass**

Run: `cd mobile-kmp && ./gradlew :androidApp:testDebugUnitTest`
Expected: PASS (all 4 coordinator tests green).

- [ ] **Step 6: Commit Task 3**

```bash
git add mobile-kmp/gradle/libs.versions.toml \
        mobile-kmp/androidApp/build.gradle.kts \
        mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/AndroidConfigStorage.kt \
        mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/widget/WidgetSnapshotStore.kt \
        mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/widget/WidgetSyncer.kt \
        mobile-kmp/androidApp/src/test/kotlin/com/pedro/routine/android/widget/WidgetSyncerTest.kt
git commit -m "feat(android): add Glance dependency, widget snapshot store, and optimistic sync coordinator"
```

---

### Task 4: Glance "Radar de Tarefas" Widget UI, Receiver, Manifest & In-App Sync / Deep-Link

**Files:**
- Create: `mobile-kmp/androidApp/src/main/res/drawable/ic_widget_check_unchecked.xml`
- Create: `mobile-kmp/androidApp/src/main/res/drawable/ic_widget_refresh.xml`
- Create: `mobile-kmp/androidApp/src/main/res/drawable/ic_widget_add.xml`
- Create: `mobile-kmp/androidApp/src/main/res/values/dimens.xml`
- Create: `mobile-kmp/androidApp/src/main/res/xml/linity_tasks_widget_info.xml`
- Create: `mobile-kmp/androidApp/src/main/res/layout/widget_tasks_preview.xml`
- Create: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/widget/LinityTasksWidget.kt`
- Modify: `mobile-kmp/androidApp/src/main/AndroidManifest.xml`
- Modify: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/MainActivity.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt`

**Interfaces:**
- Consumes: `buildWidgetTaskRadar`, `UrgencyTier`, `WidgetTaskItem`, `WidgetTaskRadarSnapshot`, `AndroidConfigStorage`, `SharedPrefsWidgetCacheStore`, `WidgetTaskCoordinator`, `@drawable/ic_linity_mark` from Tasks 1–3.
- Produces:
  - `LinityTasksWidget : GlanceAppWidget()` (`sizeMode = SizeMode.Exact`)
  - `LinityTasksWidgetReceiver : GlanceAppWidgetReceiver()`
  - `RefreshTasksWidgetAction : ActionCallback` and `CompleteTaskWidgetAction : ActionCallback`
  - `MainActivity.EXTRA_OPEN_QUICK_ADD = "com.pedro.routine.android.EXTRA_OPEN_QUICK_ADD"`
  - `RoutineApp(..., openQuickAddRequestId: Int = 0)` (backward-compatible default `0` so iOS `MainViewController.kt` needs zero edits!)

- [ ] **Step 1: Create widget icon drawables, `dimens.xml`, `linity_tasks_widget_info.xml`, and `widget_tasks_preview.xml`**

- `ic_widget_check_unchecked.xml` (24dp crisp circle stroke), `ic_widget_refresh.xml` (24dp refresh arrow), `ic_widget_add.xml` (24dp crisp plus).
- `dimens.xml`: `linity_widget_min_width = 250dp`, `linity_widget_min_height = 170dp`, `linity_widget_min_resize_width = 180dp`, `linity_widget_min_resize_height = 110dp`, `linity_widget_max_resize_width = 624dp`, `linity_widget_max_resize_height = 560dp`, plus `<integer name="linity_widget_target_cell_width">4</integer>` and `<integer name="linity_widget_target_cell_height">3</integer>`.
- `linity_tasks_widget_info.xml`: `<appwidget-provider>` referencing `@dimen/...` and `@integer/...`, `android:updatePeriodMillis="1800000"`, `android:resizeMode="horizontal|vertical"`, `android:widgetCategory="home_screen"`, `android:initialLayout="@layout/glance_default_loading_layout"`, `android:previewLayout="@layout/widget_tasks_preview"`, `android:description="@string/widget_tasks_description"`.
- `widget_tasks_preview.xml`: Clean dark Airy Tactile Bento preview card showing `Linity`, sample overdue/today tasks, and urgency strips for Android 12+ widget picker.

- [ ] **Step 2: Implement `LinityTasksWidget.kt` (Glance UI + ActionCallbacks + Receiver)**

Implement in `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/widget/LinityTasksWidget.kt`:
- `override val sizeMode: SizeMode = SizeMode.Exact`
- `provideGlance`: loads config (`AndroidConfigStorage`) and cached snapshot (`SharedPrefsWidgetCacheStore`); computes `buildWidgetTaskRadar(overview, nowInstant())` when `overview != null`.
- Palette matching Section 6.2 (Dark default `#0A0D14` / `#181F30` / `#F2F5FC` / `#96A4C0` and Light `#F2F6FC` / `#FFFFFF` / `#121722` / `#5B6780`, with Red/Amber/Blue/Mint accents). Use `GlanceModifier.background(Color)` directly for solid surfaces and `ColorProvider(color)` for text/icon tinting.
- Header bar: `ic_linity_mark` + `"Linity"` + urgency summary text (colored red/amber/mint/muted) on tap → opens `MainActivity`; trailing `↻` (`actionRunCallback<RefreshTasksWidgetAction>()`) and `+` (`actionStartActivity` with `EXTRA_OPEN_QUICK_ADD = true`).
- Task list (`LazyColumn` of Bento cards, corner radius `14.dp`, spacing `6.dp`):
  - Left `4.dp` rounded vertical urgency accent bar (Red `OVERDUE`, Amber `URGENT`, Blue `UPCOMING`).
  - Leading check circle button (`actionRunCallback<CompleteTaskWidgetAction>(actionParametersOf(TASK_ID_KEY to item.taskId))`).
  - Middle column (tap opens `MainActivity`): task title (1 line compact / 2 lines standard) + subtitle (`"TCC · Hoje 19:30"`).
  - Trailing urgency pill badge (shown when `badgeText != null` and width `>= 230.dp`) tinted softly with urgency color.
- Responsive breakpoints using `LocalSize.current`:
  - Compact height (`< 150.dp`): tighter vertical padding (`8.dp`), 1-line title.
  - Narrow width (`< 230.dp`): hides trailing badge pill and abbreviates header so check button and title never clip.
- Edge states:
  - Unconfigured (`!config.isConfigured`): `"Configure o servidor na Linity"` + tap to open app.
  - No cache + offline/error: `"Sem conexão com o servidor"` + `"Tentar novamente"` button (`↻`).
  - Empty pending tasks: `"Tudo em dia! Nenhuma tarefa pendente."` + `"+ Nova tarefa"` button.
  - Transient error / offline with cached data: compact footer bar (`lastError` or `"Offline · atualizado HH:mm"`).
- `LinityTasksWidgetReceiver : GlanceAppWidgetReceiver()`: overrides `onUpdate` to call `super.onUpdate(...)` and launch background `LinityWidgetRuntime.refresh(context)` via `goAsync()` on `Dispatchers.IO`.

- [ ] **Step 3: Register `<receiver>` in `AndroidManifest.xml`**

Add `<receiver android:name=".widget.LinityTasksWidgetReceiver" android:exported="true" android:label="@string/widget_tasks_name">` inside `<application>` **after** `<activity>`, with `APPWIDGET_UPDATE` intent filter and `android:resource="@xml/linity_tasks_widget_info"`.

- [ ] **Step 4: Wire in-app widget sync and `+` QuickAdd deep-link in `MainActivity.kt` and `RoutineApp.kt`**

- In `RoutineApp.kt`: add `openQuickAddRequestId: Int = 0` parameter and `LaunchedEffect(openQuickAddRequestId)` that when `openQuickAddRequestId > 0`, sets `showSettings = false`, `activeFocusSnapshot = null`, and `showQuickAdd = true`.
- In `MainActivity.kt`:
  - Replace private `SharedPreferencesConfigStorage` with `AndroidConfigStorage(applicationContext)`.
  - Hold `private var openQuickAddRequestId by mutableIntStateOf(0)`; increment in `onCreate` and `override fun onNewIntent(intent: Intent)` whenever `intent.getBooleanExtra(EXTRA_OPEN_QUICK_ADD, false)` is true (and clear the extra so config changes don't re-trigger it!).
  - Inside `setContent`, add `LaunchedEffect(state.overview, state.config.darkTheme, state.config.serverUrl, state.config.authToken)` that saves the fresh `overview` into `SharedPrefsWidgetCacheStore` (when non-null, clearing `isOffline` and `lastError`) and calls `LinityTasksWidget().updateAll(applicationContext)` on `Dispatchers.IO` (wrapped in `runCatching`).

- [ ] **Step 5: Run full verification suite (KMP JVM tests, Android unit tests, Android debug APK, Rust workspace)**

Run:
1. `cd mobile-kmp && ./gradlew :shared:jvmTest :androidApp:testDebugUnitTest :androidApp:assembleDebug`
2. `cargo test --workspace`

Expected:
- Gradle: `BUILD SUCCESSFUL` with all tests passing and `androidApp-debug.apk` built.
- Cargo: all workspace tests pass (`66/66`).

- [ ] **Step 6: Commit Task 4**

```bash
git add mobile-kmp/androidApp/src/main/res/drawable/ic_widget_check_unchecked.xml \
        mobile-kmp/androidApp/src/main/res/drawable/ic_widget_refresh.xml \
        mobile-kmp/androidApp/src/main/res/drawable/ic_widget_add.xml \
        mobile-kmp/androidApp/src/main/res/values/dimens.xml \
        mobile-kmp/androidApp/src/main/res/xml/linity_tasks_widget_info.xml \
        mobile-kmp/androidApp/src/main/res/layout/widget_tasks_preview.xml \
        mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/widget/LinityTasksWidget.kt \
        mobile-kmp/androidApp/src/main/AndroidManifest.xml \
        mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/MainActivity.kt \
        mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt
git commit -m "feat(android): implement Linity Tasks Radar Glance widget with quick-add deep link"
```

---

### Post-Implementation Device Verification
- Install `mobile-kmp/androidApp/build/outputs/apk/debug/androidApp-debug.apk` onto the connected Android device via `adb install -r` (if connected) so the user can immediately see **Linity**, the new **Concept 3** Adaptive Icon, and place the **Linity · Próximas Tarefas** widget on their home screen.
