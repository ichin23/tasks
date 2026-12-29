# Mobile UI Redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Redesign the KMP Compose Multiplatform mobile app (`mobile-kmp`) into an airy, tactile bento daily companion with a floating pill dock + detached `+` quick-add sheet, project progress tracking via pill-segmented bars, a visual proportional hour-grid week view, and a clock-anchored Focus Session countdown timer.

**Architecture:** Pure domain-UI math (`DashboardMetrics`, `WeekGridLayout`, `FocusTimerMath`) and multi-chunk block completion orchestration live in `mobile-kmp/shared` (fully unit-tested via JVM `commonTest`). Visual tokens (`RoutineTheme`, `NeumorphicModifiers`, `RoutineIcons`, `RoutineWidgets`), shared sheets/dock (`FloatingDock`, `QuickAddSheet`), and all screens (`TodayScreen`, `FocusSessionScreen`, `WeekScreen`, `ProjectsAndCoursesScreen`, `AgentChatScreen`, `SettingsScreen`) live in `mobile-kmp/composeApp/src/commonMain`, keeping iOS and Android parity while `MainActivity` syncs Android edge-to-edge system bar contrast with the theme.

**Tech Stack:** Kotlin Multiplatform `2.3.20`, Compose Multiplatform `1.10.3`, Material3 `1.10.0-alpha05`, `kotlinx-datetime 0.6.2`, `kotlinx-coroutines 1.10.2`, Android Gradle Plugin `9.1.1`.

**Spec:** `docs/superpowers/specs/2026-12-29-mobile-ui-redesign-design.md`

## Global Constraints

- Zero new third-party dependencies in `mobile-kmp/gradle/libs.versions.toml`; use Compose Foundation/UI/Canvas/Material3 and embedded `Plus Jakarta Sans` + `JetBrains Mono` fonts only.
- Zero backend (`routine-server` / `routine-core`) changes; use existing REST + SSE endpoints only.
- All user-facing copy must be natural Brazilian Portuguese (PT-BR), with no eyebrow/kicker labels above headings, no emoji replacing icons, and no gradient text.
- Calendar weeks are strictly Sunday-first (`Dom → Sáb`).
- Dark mode (`darkTheme = true`) remains the default, with first-class Light mode parity and dynamic Android edge-to-edge system bar styling.
- Preserve all existing domain guardrails: class-skip proposals never auto-apply, editable Sunday-first PDF timetable review, Undo banner/button, SSE live sync, and lock toggles on class/task/personal blocks.
- All `composeApp` UI code must remain `commonMain`-compatible (Android minSdk 26 / compileSdk 36 and iOS `iosArm64` / `iosSimulatorArm64`).

## Review Focus

1. **Multi-chunk `TASK` completion:** Completing one 2h block of a 6h task must mark that block `COMPLETED` first and log `addActualMinutes` with `markDone = false` so remaining chunks survive; only final-chunk or explicit "Concluir tarefa inteira" passes `markDone = true` — pinned in Task 2.
2. **Zero-task / cancelled-only projects:** A project with zero tasks or only `CANCELLED` tasks must yield `progressFraction = 0f`, `remainingTasks = 0`, `remainingMinutes = 0` without division-by-zero — pinned in Task 1.
3. **Midnight-crossing and tiny blocks on the hour grid:** A block crossing midnight (`23:00–01:00`) or lasting 5–15 min must clamp cleanly within `[0, 1440]` with `endMinuteOfDay > startMinuteOfDay` and never crash or invert layout height — pinned in Task 1.
4. **Concurrent overlapping blocks on the hour grid:** 2-way and 3-way overlapping blocks in the same time window must receive non-overlapping `columnIndex` in `0 until columnCount` deterministically — pinned in Task 1.
5. **Sunday–Saturday habit progress across a 14-day overview payload:** `computeHabitWeekProgress` must ignore skipped blocks and blocks outside the current Sunday–Saturday week, and distinguish `COMPLETED` from `PLANNED`/`IN_PROGRESS` blocks — pinned in Task 1.
6. **Focus timer background jump & clock skew:** Returning from background past the target duration must smoothly enter overtime (`isOvertime = true`, `progressFraction = 1f`, `+MM:SS`), negative clock skew (`now < startedAt`) must clamp elapsed to `0`, and `+15m` extension must pull overtime back into remaining time when applicable — pinned in Task 1.

---

## File Structure

- `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/DateTimeHelpers.kt` — add `greetingForHourPt`, `minuteOfDay`, `formatClockSeconds`, `monthYearHeaderPt`
- `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/DashboardMetrics.kt` — pure computations for `ProjectProgressSummary`, `TodaySummary`, `HabitWeekProgress`, `shouldCompleteWholeTask`
- `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/WeekGridLayout.kt` — pure hour-bound and overlap-column layout for the visual week schedule
- `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/FocusTimerMath.kt` — pure wall-clock focus session state and formatting math
- `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/MobileRedesignHelpersTest.kt` — unit tests pinning all shared helpers & Review Focus edge cases
- `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/state/RoutineRepository.kt` — add `completeBlockSession` and `saveTaskPartialFocus`
- `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/theme/RoutineTheme.kt` — Dark (default) & Light Airy Tactile Bento palettes, `BlockColorSpec`, extended tokens
- `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/theme/NeumorphicModifiers.kt` — `tactileCard`, `tactileHeroCard`, `floatingDockSurface`, `atmosphericBackground`, `ExpressiveActionButton`
- `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/theme/RoutineIcons.kt` — add `Play`, `Pause`, `Focus`, `Grid`, `List`, `Back`, `Sun`, `Moon`
- `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/theme/RoutineWidgets.kt` — `SegmentedProgressBar`, `CompactProgressRing`, `TactileCheckbox`, `TactileScheduleCard`, 3-state `HabitFrequencyDots`, `SegmentedPillTabs`, `BlockDetailBottomSheet`
- `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/MainActivity.kt` — dynamic `enableEdgeToEdge` bar contrast synced to `darkTheme`
- `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/components/FloatingDock.kt` — 4-tab floating pill capsule + detached `+` circular button
- `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/components/QuickAddSheet.kt` — `ModalBottomSheet` (`Tarefa` | `Agente` | `Mais`)
- `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/FocusSessionScreen.kt` — full-screen 60-tick Canvas countdown dial + controls
- `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/TodayScreen.kt` — Bento Home dashboard
- `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WeekScreen.kt` — Sunday-first pill strip + proportional hour grid + list toggle
- `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/ProjectsAndCoursesScreen.kt` — 3-tab `Planos` (`Projetos` | `Hábitos` | `Aulas`) with project overview & segmented bars
- `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/AgentChatScreen.kt` — refreshed tactile bubbles + IME-aware composer
- `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/SettingsScreen.kt` — top back navigation + Dark/Light pill switcher
- `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt` — root navigation shell, overlays (`Ajustes`, `FocusSessionScreen`, `QuickAddSheet`), IME-aware floating dock

---

### Task 1: Shared Domain-UI Helpers & Unit Tests (`DashboardMetrics`, `WeekGridLayout`, `FocusTimerMath`)

**Files:**
- Modify: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/DateTimeHelpers.kt`
- Create: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/DashboardMetrics.kt`
- Create: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/WeekGridLayout.kt`
- Create: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/FocusTimerMath.kt`
- Test: `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/MobileRedesignHelpersTest.kt`

**Interfaces:**
- Consumes: `TimeBlock`, `BlockKind`, `BlockStatus`, `Project`, `ProjectStatus`, `Task`, `TaskStatus`, `RecurringHabit`, `sundayWeekDates`, `parseInstantOrNull`, `parseLocalDateTimeOrNull`, `durationMinutes`, `localDate` from `com.pedro.routine.model`.
- Produces:
  - In `DateTimeHelpers.kt`:
    - `fun greetingForHourPt(hour: Int): String` (`"Bom dia"` 5..11, `"Boa tarde"` 12..17, `"Boa noite"` otherwise)
    - `fun formatClockSeconds(totalSeconds: Long): String` (`HH:MM:SS` if `>= 3600`, else `MM:SS`, clamping negative to `0`)
    - `fun monthYearHeaderPt(weekDates: List<LocalDate>): String` (e.g. `"Dezembro 2026"` or `"Dez / Jan 2027"` when week spans months)
    - `fun minuteOfDayOrNull(iso: String, timeZone: TimeZone = TimeZone.currentSystemDefault()): Int?`
  - In `DashboardMetrics.kt`:
    - `data class ProjectProgressSummary(val project: Project, val totalTasks: Int, val completedTasks: Int, val remainingTasks: Int, val estimatedMinutes: Int, val completedMinutes: Int, val remainingMinutes: Int, val progressFraction: Float)`
    - `data class TodaySummary(val completedBlocks: Int, val totalBlocks: Int, val plannedMinutes: Int, val completionFraction: Float)`
    - `data class HabitWeekProgress(val habit: RecurringHabit, val completedCount: Int, val scheduledCount: Int, val targetPerWeek: Int)`
    - `fun computeProjectProgress(project: Project, tasks: List<Task>): ProjectProgressSummary`
    - `fun computeTodaySummary(blocks: List<TimeBlock>, date: LocalDate, includeSleep: Boolean = false, timeZone: TimeZone = TimeZone.currentSystemDefault()): TodaySummary`
    - `fun computeHabitWeekProgress(habit: RecurringHabit, blocks: List<TimeBlock>, weekDates: List<LocalDate>, timeZone: TimeZone = TimeZone.currentSystemDefault()): HabitWeekProgress`
    - `fun shouldCompleteWholeTask(task: Task?, elapsedMinutes: Int, explicitOverride: Boolean? = null): Boolean`
  - In `WeekGridLayout.kt`:
    - `data class GridHourBounds(val startHour: Int, val endHour: Int)`
    - `data class PositionedBlock(val block: TimeBlock, val startMinuteOfDay: Int, val endMinuteOfDay: Int, val columnIndex: Int, val columnCount: Int)`
    - `fun computeGridHourBounds(blocks: List<TimeBlock>, defaultStartHour: Int = 7, defaultEndHour: Int = 22, timeZone: TimeZone = TimeZone.currentSystemDefault()): GridHourBounds`
    - `fun layoutOverlappingBlocks(blocks: List<TimeBlock>, timeZone: TimeZone = TimeZone.currentSystemDefault()): List<PositionedBlock>`
  - In `FocusTimerMath.kt`:
    - `data class FocusTimerSnapshot(val targetSeconds: Long, val elapsedSeconds: Long, val remainingSeconds: Long, val overtimeSeconds: Long, val isOvertime: Boolean, val progressFraction: Float, val primaryClockText: String)`
    - `fun initialFocusDurationSeconds(block: TimeBlock, now: Instant): Long`
    - `fun computeFocusSnapshot(plannedSeconds: Long, extraSeconds: Long, accumulatedElapsedSeconds: Long, runningSinceEpochMs: Long?, nowEpochMs: Long): FocusTimerSnapshot`

- [ ] **Step 1: Write the failing unit test suite in `MobileRedesignHelpersTest.kt`**

Create `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/MobileRedesignHelpersTest.kt` with tests covering:
- `projectProgressHandlesActiveMultiTaskAndEmptyOrCancelledProjects`:
  - Active project with 1 DONE task (120m) + 1 IN_PROGRESS task (est 180m, rem 60m) + 1 CANCELLED task (60m, excluded) -> `totalTasks == 2`, `completedTasks == 1`, `remainingTasks == 1`, `estimatedMinutes == 300`, `completedMinutes == 240`, `remainingMinutes == 60`, `progressFraction == 0.8f`.
  - Project with 0 tasks and project with only CANCELLED tasks -> `progressFraction == 0f`, `remainingTasks == 0`, `remainingMinutes == 0`.
- `todaySummaryExcludesSkippedAndSleepByDefault`:
  - Filters by `date` in `TimeZone.UTC`, skips `isSkipped = true`, excludes `BlockKind.SLEEP` when `includeSleep = false`, counts `BlockStatus.COMPLETED` vs total, computes `plannedMinutes` and `completionFraction`.
- `habitWeekProgressUsesSundayFirstWeekAndSeparatesCompletedFromScheduled`:
  - Blocks across 2 weeks + 1 skipped block: only counts blocks in `sundayWeekDates(LocalDate(2026, 12, 28))` (Sun Dec 27 .. Sat Jan 2), separates `completedCount` (`COMPLETED`) from `scheduledCount` (`PLANNED` + `IN_PROGRESS`).
- `weekGridLayoutHandlesOverlapsMidnightCrossingAndBounds`:
  - 3 blocks on the same day where B1 (`09:00–11:00`) overlaps B2 (`10:00–12:00`) and B3 (`10:30–11:30`) -> all 3 get `columnCount == 3` and distinct `columnIndex` in `0..2`; non-overlapping B4 (`14:00–15:00`) gets `columnCount == 1`, `columnIndex == 0`.
  - Midnight-crossing block (`23:00–01:00` next day in UTC) clamps `endMinuteOfDay` to `1440` (`> startMinuteOfDay`), and `computeGridHourBounds` expands `endHour` to `24`.
- `focusTimerMathHandlesBackgroundJumpClockSkewAndExtension`:
  - `plannedSeconds = 3600`, `accumulated = 0`, `runningSince = 0`, `now = 3900_000` -> `isOvertime == true`, `overtimeSeconds == 300`, `progressFraction == 1f`, `primaryClockText == "+05:00"`.
  - Adding `extraSeconds = 900` (+15m) with same `elapsed = 3900` -> `isOvertime == false`, `remainingSeconds == 600`, `primaryClockText == "10:00"`.
  - Negative clock skew (`nowEpochMs < runningSinceEpochMs`) -> `elapsedSeconds == accumulatedElapsedSeconds` (clamped `>= 0`).
- `shouldCompleteWholeTaskPreservesMultiChunkTasksUnlessExplicit`:
  - Task with `remainingMinutes = 180`, `elapsedMinutes = 60`, `explicitOverride = null` -> `false`.
  - Task with `remainingMinutes = 60`, `elapsedMinutes = 60`, `explicitOverride = null` -> `true`.
  - Task with `remainingMinutes = 180`, `elapsedMinutes = 60`, `explicitOverride = true` -> `true`.
- `greetingAndClockFormatting`:
  - `greetingForHourPt(8) == "Bom dia"`, `greetingForHourPt(14) == "Boa tarde"`, `greetingForHourPt(21) == "Boa noite"`.
  - `formatClockSeconds(4365) == "01:12:45"`, `formatClockSeconds(305) == "05:05"`.

- [ ] **Step 2: Run JVM shared tests to verify they fail**

Run: `cd /home/pedro/projetos/tasks/mobile-kmp && ./gradlew :shared:jvmTest`
Expected: Compilation FAIL because `DashboardMetrics`, `WeekGridLayout`, `FocusTimerMath`, and new `DateTimeHelpers` functions do not exist yet.

- [ ] **Step 3: Implement helper additions in `DateTimeHelpers.kt`, `DashboardMetrics.kt`, `WeekGridLayout.kt`, and `FocusTimerMath.kt`**

Implement the exact signatures listed in **Interfaces**:
- `DateTimeHelpers.kt`: add `greetingForHourPt`, `formatClockSeconds`, `monthYearHeaderPt`, `minuteOfDayOrNull`.
- `DashboardMetrics.kt`: exclude `TaskStatus.CANCELLED` from project progress totals; compute `completedMinutes = tasks.sumOf { if (it.status == DONE) it.estimatedMinutes else (it.estimatedMinutes - it.remainingMinutes).coerceAtLeast(0) }`; guard `estimatedMinutes == 0` with `0f`. For `computeHabitWeekProgress`, convert `weekDates` to a `Set<LocalDate>` and count non-skipped `BlockKind.HABIT` blocks matching `habit.id` whose `localDate(timeZone)` is in the set, splitting `COMPLETED` vs `PLANNED`/`IN_PROGRESS`.
- `WeekGridLayout.kt`: for each block, compute `startMin = minuteOfDayOrNull(block.startAt, tz)` and `endMin = if (endDate > startDate) 1440 else minuteOfDayOrNull(block.endAt, tz)` clamped to `(startMin + 1).coerceAtMost(1440)..1440`. Partition sorted blocks into connected overlap clusters; greedily assign each block in a cluster to the lowest free column index; set `columnCount` to the cluster's max columns.
- `FocusTimerMath.kt`: `initialFocusDurationSeconds` returns remaining seconds until `block.endAt` if `now in start..end` and remaining >= 300s, else `block.durationMinutes() * 60L`, floored at `25 * 60L` when <= 0. `computeFocusSnapshot` computes `liveDelta = if (runningSinceEpochMs != null) ((nowEpochMs - runningSinceEpochMs) / 1000L).coerceAtLeast(0L) else 0L`.

- [ ] **Step 4: Run JVM shared tests to verify all pass**

Run: `cd /home/pedro/projetos/tasks/mobile-kmp && ./gradlew :shared:jvmTest`
Expected: BUILD SUCCESSFUL, all tests in `RoutineSharedTests` and `MobileRedesignHelpersTest` pass.

- [ ] **Step 5: Commit**

```bash
git add mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/ mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/MobileRedesignHelpersTest.kt
git commit -m "feat(mobile): add shared dashboard metrics, week hour-grid layout, and focus timer math"
```

---

### Task 2: `RoutineStore` Multi-Chunk Block Completion & Focus Progress Actions

**Files:**
- Modify: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/state/RoutineRepository.kt`

**Interfaces:**
- Consumes: `shouldCompleteWholeTask`, `durationMinutes` from `Task 1`; `RoutineApiClient.setBlockStatus`, `RoutineApiClient.reportTaskProgress`, `RoutineApiClient.overview`.
- Produces:
  - `RoutineStore.completeBlockSession(block: TimeBlock, elapsedMinutes: Int = block.durationMinutes(), completeWholeTask: Boolean? = null)`
  - `RoutineStore.saveTaskPartialFocus(taskId: String, elapsedMinutes: Int)`

- [ ] **Step 1: Add `completeBlockSession` and `saveTaskPartialFocus` to `RoutineStore`**

In `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/state/RoutineRepository.kt`:
- `completeBlockSession(block: TimeBlock, elapsedMinutes: Int = block.durationMinutes(), completeWholeTask: Boolean? = null)`:
  1. Always calls `client.setBlockStatus(block.id, BlockStatus.COMPLETED)` **first** so the completed block is preserved in `Hoje` metrics and timeline even when `autoReschedule` runs.
  2. If `block.kind == BlockKind.TASK && block.refId != null`:
     - Looks up linked `Task` in `_state.value.overview?.tasks`.
     - Computes `logged = elapsedMinutes.coerceAtLeast(1)` and `markDone = shouldCompleteWholeTask(linkedTask, logged, completeWholeTask)`.
     - Calls `client.reportTaskProgress(taskId = block.refId, addActualMinutes = logged, markDone = markDone)`.
     - Refreshes `client.overview()` and sets `BannerFeedback` (`"Tarefa concluída e agenda ajustada."` if `markDone`, else `"Sessão concluída (+${logged}min registrados)."`, `showUndo = true`).
  3. Else refreshes `client.overview()` and sets `BannerFeedback("Bloco concluído.")`.
- `saveTaskPartialFocus(taskId: String, elapsedMinutes: Int)`:
  1. Calls `client.reportTaskProgress(taskId = taskId, addActualMinutes = elapsedMinutes.coerceAtLeast(1), markDone = false)` (without marking the block completed).
  2. Refreshes `client.overview()` and sets `BannerFeedback("+${elapsedMinutes.coerceAtLeast(1)}min salvos na tarefa.", showUndo = true)`.

- [ ] **Step 2: Run shared tests and Android compile check**

Run: `cd /home/pedro/projetos/tasks/mobile-kmp && ./gradlew :shared:jvmTest`
Expected: BUILD SUCCESSFUL.

- [ ] **Step 3: Commit**

```bash
git add mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/state/RoutineRepository.kt
git commit -m "feat(mobile): add multi-chunk block completion and focus progress actions to RoutineStore"
```

---

### Task 3: Airy Tactile Bento Design System & Shared UI Primitives

**Files:**
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/theme/RoutineTheme.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/theme/NeumorphicModifiers.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/theme/RoutineIcons.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/theme/RoutineWidgets.kt`
- Modify: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/MainActivity.kt`

**Interfaces:**
- Consumes: `BlockKind`, `BlockStatus`, `TimeBlock`, `Task`, `Project`, `Priority`, `AbsenceBudget`, `formatDatePt`, `formatLocalTime`, `formatDurationMinutes`, `durationMinutes`, `localDate`.
- Produces:
  - In `RoutineTheme.kt`:
    - Updated `DarkColorScheme` (deep ink `#0A0D14`, elevated `#181F30` / `#1F283D`) and `LightColorScheme` (daylight mist `#F2F6FC`, white `#FFFFFF`).
    - Extended `RoutineExtendedColors` adding: `ambientTopWash: Color`, `pillActiveBg: Color`, `pillActiveFg: Color`, `cardRimTop: Color`, `cardRimBottom: Color`, `dockBg: Color`, `dockShadow: Color`.
    - `data class BlockColorSpec(val accent: Color, val wash: Color, val onWash: Color)`
    - `@Composable fun blockColorSpec(kind: BlockKind): BlockColorSpec` (exact hex colors from Spec §5.2).
  - In `NeumorphicModifiers.kt`:
    - `fun Modifier.atmosphericBackground(tintOverride: Color? = null): Modifier` (subtle radial top glow over canvas).
    - `fun Modifier.tactileCard(shape: Shape = RoundedCornerShape(22.dp), backgroundColor: Color? = null, elevation: Dp = 6.dp): Modifier` (luminous top-to-bottom subtle rim in dark mode; soft blue-tinted shadow in light mode; zero muddy ghost border).
    - `fun Modifier.tactileHeroCard(accentWash: Color? = null, shape: Shape = RoundedCornerShape(RoutineRadius.XL)): Modifier`
    - `fun Modifier.floatingDockSurface(shape: Shape = CircleShape): Modifier`
    - Keep `neumorphicRaised`, `neumorphicHeroPrimary`, `neumorphicHeroTertiary`, `neumorphicInset`, `ExpressiveActionButton`, `ExpressiveSprings` delegating cleanly to the upgraded tactile surface tokens so nothing breaks during incremental screen migration.
  - In `RoutineIcons.kt`:
    - Add vector icons: `Play`, `Pause`, `Focus`, `Grid`, `ListView`, `Back`, `Sun`, `Moon`, `MoreHoriz`, `Flame`.
  - In `RoutineWidgets.kt`:
    - `@Composable fun SegmentedProgressBar(progress: Float, modifier: Modifier = Modifier, segments: Int = 22, activeColor: Color = MaterialTheme.colorScheme.primary, trackColor: Color = MaterialTheme.colorScheme.surfaceContainerHighest)`
    - `@Composable fun CompactProgressRing(progress: Float, modifier: Modifier = Modifier, size: Dp = 38.dp, strokeWidth: Dp = 4.dp, activeColor: Color = MaterialTheme.colorScheme.primary, trackColor: Color = MaterialTheme.colorScheme.surfaceContainerHighest)`
    - `@Composable fun TactileCheckbox(checked: Boolean, accentColor: Color, onToggle: () -> Unit, modifier: Modifier = Modifier)` (44dp touch target, 26dp animated circle with checkmark)
    - `@Composable fun TactileScheduleCard(block: TimeBlock, isCurrent: Boolean, projectLabel: String? = null, onClick: () -> Unit, onToggleDone: () -> Unit, modifier: Modifier = Modifier)` (18dp radius, 4dp rounded left accent bar, category wash, mono time range, lock badge, `TactileCheckbox`)
    - Updated `@Composable fun HabitFrequencyDots(completedCount: Int, scheduledCount: Int = 0, targetCount: Int, modifier: Modifier = Modifier)` (3-state: filled = completed, stroked ring = scheduled remaining, muted track = unscheduled)
    - `@Composable fun SegmentedPillTabs(labels: List<String>, selectedIndex: Int, onSelect: (Int) -> Unit, modifier: Modifier = Modifier)`
    - `@Composable fun BlockDetailBottomSheet(block: TimeBlock, linkedTask: Task?, linkedProject: Project?, onDismiss: () -> Unit, onStartFocus: () -> Unit, onCompleteBlock: () -> Unit, onCompleteWholeTask: () -> Unit, onDelayTask: (Int) -> Unit, onToggleLock: () -> Unit)`

- [ ] **Step 1: Upgrade `RoutineTheme.kt` with Dark (default) & Light Airy Tactile Bento palettes and `blockColorSpec`**

Apply the exact hex values from Spec §5.1 and §5.2 to `DarkColorScheme`, `LightColorScheme`, `RoutineExtendedColors`, and `blockColorSpec(kind)`. Keep `Plus Jakarta Sans` and `JetBrains Mono` typography cleanly scaled.

- [ ] **Step 2: Upgrade `NeumorphicModifiers.kt` and add new icons to `RoutineIcons.kt`**

Add `atmosphericBackground`, `tactileCard`, `tactileHeroCard`, `floatingDockSurface` in `NeumorphicModifiers.kt` and the new crisp 24dp vector icons in `RoutineIcons.kt` (matching existing `1.9f` round-cap stroke style).

- [ ] **Step 3: Add tactile widgets and `BlockDetailBottomSheet` to `RoutineWidgets.kt`**

Implement `SegmentedProgressBar`, `CompactProgressRing`, `TactileCheckbox`, `TactileScheduleCard`, 3-state `HabitFrequencyDots`, `SegmentedPillTabs`, and `BlockDetailBottomSheet` (Material3 `ModalBottomSheet`). Note: `BlockDetailBottomSheet` shows `"Concluir tarefa inteira"` only when `block.kind == BlockKind.TASK && linkedTask != null && linkedTask.remainingMinutes > block.durationMinutes()`.

- [ ] **Step 4: Sync Android `MainActivity.kt` system bar contrast dynamically with `darkTheme`**

In `MainActivity.kt`, collect `store.state` inside `setContent` and call `enableEdgeToEdge(statusBarStyle = ..., navigationBarStyle = ...)` inside `SideEffect` / `LaunchedEffect(state.config.darkTheme)` using `SystemBarStyle.dark(TRANSPARENT)` when `darkTheme == true` and `SystemBarStyle.light(TRANSPARENT, TRANSPARENT)` when `darkTheme == false`.

- [ ] **Step 5: Verify Android APK builds cleanly**

Run: `cd /home/pedro/projetos/tasks/mobile-kmp && ./gradlew :androidApp:assembleDebug`
Expected: BUILD SUCCESSFUL.

- [ ] **Step 6: Commit**

```bash
git add mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/theme/ mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/MainActivity.kt
git commit -m "feat(mobile): build Airy Tactile Bento theme tokens, widgets, and block detail sheet"
```

---

### Task 4: Floating Pill Dock, Quick-Add Sheet, and App Navigation Shell

**Files:**
- Create: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/components/FloatingDock.kt`
- Create: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/components/QuickAddSheet.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt`

**Interfaces:**
- Consumes: `FloatingDockSurface`, `SegmentedPillTabs`, `ConnectedPrioritySelector`, `ExpressiveActionButton`, `RoutineIcons`, `RoutineExtendedColors` from Task 3; `RoutineStore` actions from Task 2.
- Produces:
  - `enum class MobileDestination(val label: String) { TODAY("Hoje"), WEEK("Semana"), PLANS("Planos"), AGENT("Agente") }` (4 destinations — `SETTINGS` becomes an overlay/route `showSettings: Boolean`).
  - `@Composable fun FloatingDockBar(selected: MobileDestination, pendingProposalCount: Int, onSelect: (MobileDestination) -> Unit, onQuickAdd: () -> Unit, modifier: Modifier = Modifier)`
  - `@Composable fun QuickAddSheet(projects: List<Project>, currentFocusBlock: TimeBlock?, onDismiss: () -> Unit, onCreateTask: (projectId: String, title: String, minutes: Int) -> Unit, onSendAgentPrompt: (String) -> Unit, onCreateProject: (String, Priority) -> Unit, onCreateHabit: (String, Int, Int) -> Unit, onPickPdf: () -> Unit, onStartFocus: (TimeBlock) -> Unit)`

- [ ] **Step 1: Create `FloatingDock.kt`**

Build the floating bottom navigation capsule (`height = 64.dp`, `CircleShape`, `floatingDockSurface`) with 4 `48.dp+` icon destinations (`Hoje`, `Semana`, `Planos`, `Agente`), animated `pillActiveBg` pill highlight for the active tab, subtle `tertiary` badge dot on `Hoje` when `pendingProposalCount > 0`, and detached `56.dp` circular `+` button (`12.dp` gap, `pillActiveBg` fill, `pillActiveFg` `Add` icon).

- [ ] **Step 2: Create `QuickAddSheet.kt`**

Build a `ModalBottomSheet` using `SegmentedPillTabs(listOf("Tarefa", "Agente", "Mais"), ...)`:
- **Tarefa**: horizontal project chips (pre-selected to highest-priority active project; clean empty prompt if none), title `OutlinedTextField`, duration chips (`30m`, `1h`, `1h30`, `2h`, `3h`) + custom minutes field, primary CTA `"Agendar tarefa"`.
- **Agente**: prompt `OutlinedTextField`, 3 starter chips (`"Marcar evento fixo..."`, `"Atrasei 1h na tarefa atual"`, `"Posso faltar alguma aula?"`), CTA `"Enviar ao agente"`.
- **Mais**: optional `"Iniciar foco agora"` tactile tile (when `currentFocusBlock != null`), inline Novo Projeto (name + `ConnectedPrioritySelector`), inline Novo Hábito (name + min + vezes/sem), and `"Importar grade em PDF"` tile.

- [ ] **Step 3: Refactor `RoutineApp.kt` to use the Floating Dock, atmospheric background, and overlay state**

Update `RoutineApp.kt`:
- Remove legacy Material `NavigationBar` and `FloatingActionButton`.
- Use root `Box(Modifier.fillMaxSize().atmosphericBackground())` with `statusBarsPadding()` on content and `FloatingDockBar` aligned `Alignment.BottomCenter` with `navigationBarsPadding().padding(horizontal = 20.dp, vertical = 12.dp)`.
- Track `destination: MobileDestination`, `showSettings: Boolean`, `showQuickAdd: Boolean`, `activeFocusBlockId: String?`, `plansInitialTab: Int`, `focusedProjectId: String?`.
- Detect IME visibility (`WindowInsets.ime.getBottom(LocalDensity.current) > 0`) and hide `FloatingDockBar` via `AnimatedVisibility` when `showSettings`, `activeFocusBlockId != null`, or IME is visible.
- Keep contextual `FeedbackBannerBar` (with Undo) floating cleanly at top below status bar.

- [ ] **Step 4: Verify Android APK builds cleanly**

Run: `cd /home/pedro/projetos/tasks/mobile-kmp && ./gradlew :androidApp:assembleDebug`
Expected: BUILD SUCCESSFUL.

- [ ] **Step 5: Commit**

```bash
git add mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/components/ mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt
git commit -m "feat(mobile): add floating pill dock, quick-add sheet, and refreshed navigation shell"
```

---

### Task 5: `Hoje` Bento Dashboard (`TodayScreen.kt`) & `Modo Foco` (`FocusSessionScreen.kt`)

**Files:**
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/TodayScreen.kt`
- Create: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/FocusSessionScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt`

**Interfaces:**
- Consumes: `computeTodaySummary`, `computeProjectProgress`, `computeHabitWeekProgress`, `greetingForHourPt`, `initialFocusDurationSeconds`, `computeFocusSnapshot`, `formatClockSeconds` (Task 1); `RoutineStore.completeBlockSession`, `RoutineStore.saveTaskPartialFocus` (Task 2); `SegmentedProgressBar`, `CompactProgressRing`, `TactileScheduleCard`, `HabitFrequencyDots`, `BlockDetailBottomSheet`, `blockColorSpec` (Task 3).
- Produces:
  - `@Composable fun FocusSessionScreen(block: TimeBlock, linkedTask: Task?, linkedProject: Project?, onClose: () -> Unit, onSavePartialProgress: (taskId: String, elapsedMinutes: Int) -> Unit, onCompleteSession: (block: TimeBlock, elapsedMinutes: Int, completeWholeTask: Boolean?) -> Unit)`
  - Upgraded `TodayScreen` accepting `onStartFocus: (TimeBlock) -> Unit`, `onCompleteBlockSession: (TimeBlock, Int, Boolean?) -> Unit`, `onOpenProject: (String) -> Unit`, `onOpenPlansTab: (Int) -> Unit` in addition to existing callbacks.

- [ ] **Step 1: Implement `FocusSessionScreen.kt`**

Build the full-screen clock-anchored Focus Session experience per Spec §7.4:
- Hold `plannedSeconds = remember(block.id) { initialFocusDurationSeconds(block, nowInstant()) }`, `extraSeconds`, `accumulatedElapsedSeconds`, `runningSinceEpochMs` (starts running immediately), and `nowEpochMs` ticked every `500ms` via `LaunchedEffect(isRunning)` using `Clock.System.now().toEpochMilliseconds()`.
- Compute live `FocusTimerSnapshot` via `computeFocusSnapshot(...)`.
- Subtle atmospheric top wash tinted with `blockColorSpec(block.kind).accent`.
- Top bar: category pill (`"Foco · ${block.kind.labelPt}"`) + circular `Close` button.
- `268.dp` custom `Canvas` circular dial: 60 crisp radial ticks, thick rounded `10.dp` progress arc (accent color, switching to `cs.tertiary` in overtime), centered large tabular mono clock (`snapshot.primaryClockText`) + status caption (`"Em foco"` / `"Pausado"` / `"Tempo extra"`).
- Block title + optional project subtitle + scheduled time window + 2 tabular readouts (`Decorrido` | `Meta`).
- Bottom tactile pill controls: `+15m` button, `68.dp` `pillActiveBg` Play/Pause hero circle, and `Concluir` circle.
- Inline confirmation bar when:
  - Tapping `Concluir` on a multi-chunk `TASK` where `linkedTask.remainingMinutes > elapsedMinutes`: shows **`Registrar ${elapsedMin}min`** vs **`Concluir tarefa inteira`**.
  - Tapping `Close` with `elapsedSeconds >= 60` on a `TASK`: shows **`Descartar`** vs **`Salvar ${elapsedMin}min`**.

- [ ] **Step 2: Redesign `TodayScreen.kt` into the Tactile Bento Dashboard**

Rebuild `TodayScreen.kt` per Spec §7.1:
1. **Top Header**: `greetingForHourPt(nowLocalHour)` + formatted date + live connection pill (`● Online` / `Conectando` / `Offline`), plus circular `40.dp` icon buttons (`Undo` if `canUndo`, `Refresh`, `Settings`).
2. **Unconfigured prompt** (if `UNCONFIGURED`).
3. **Pending Proposals** (if non-empty): warm tertiary tactile hero cards with explicit `Recusar` / `Aprovar` / `Revisar grade`.
4. **Hero Focus Card**: category-tinted tactile hero with mono range + remaining/countdown, title + optional project subtitle, `WavyProgressBar`, `+1h` (tasks only), **`Foco`** tactile pill button, and high-emphasis **`Concluir`** button.
5. **2-Column Bento Metrics Row** (`12.dp` spacing):
   - Left (`Progresso de hoje`): `TodaySummary` ratio (`4 / 7`), `CompactProgressRing`, planned hours (`5h 20m planejadas`).
   - Right (`Hábitos & Aulas`): top habit (`HabitWeekProgress` with 3-state `HabitFrequencyDots`, `"X / Y"`, `"X feitas · Z agend."`), falling back to tightest course `remainingSafe` skips or pending tasks count; tapping calls `onOpenPlansTab`.
6. **Projetos Ativos Strip**: shown when active projects exist; header `"Projetos ativos"` + `"Ver tudo"`, horizontal `LazyRow` (`fillParentMaxWidth()` if 1 project, `284.dp` cards if >1) with project name, priority pill, `SegmentedProgressBar`, `%`, and remaining tasks + hours; tapping calls `onOpenProject(project.id)`.
7. **Agenda de Hoje**: header `"Agenda de hoje"` + `"Replanejar"`, list of `TactileScheduleCard`s (direct checkbox calls `onCompleteBlockSession`; tapping card opens `BlockDetailBottomSheet`).
- Bottom content padding `120.dp` to clear `FloatingDockBar`.

- [ ] **Step 3: Wire `TodayScreen` and `FocusSessionScreen` in `RoutineApp.kt`**

Connect `activeFocusBlockId` to render `FocusSessionScreen` as a full-screen animated overlay when active, and wire `TodayScreen`'s new callbacks (`onStartFocus`, `onCompleteBlockSession`, `onOpenProject`, `onOpenPlansTab`).

- [ ] **Step 4: Verify Android APK builds cleanly**

Run: `cd /home/pedro/projetos/tasks/mobile-kmp && ./gradlew :androidApp:assembleDebug`
Expected: BUILD SUCCESSFUL.

- [ ] **Step 5: Commit**

```bash
git add mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/TodayScreen.kt mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/FocusSessionScreen.kt mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt
git commit -m "feat(mobile): redesign Today Bento dashboard and add circular Focus Session mode"
```

---

### Task 6: `Semana` Visual Hour-Grid + List Toggle (`WeekScreen.kt`)

**Files:**
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WeekScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt`

**Interfaces:**
- Consumes: `sundayWeekDates`, `monthYearHeaderPt`, `computeGridHourBounds`, `layoutOverlappingBlocks`, `PositionedBlock` (Task 1); `TactileScheduleCard`, `SegmentedPillTabs`, `BlockDetailBottomSheet`, `blockColorSpec` (Task 3).
- Produces: Upgraded `WeekScreen` with visual proportional hour-grid default, `Grade | Lista` toggle, live "Now" indicator line, auto-scroll, and shared `BlockDetailBottomSheet`.

- [ ] **Step 1: Redesign `WeekScreen.kt`**

Implement Spec §7.3:
- **Header**: `monthYearHeaderPt(weekDates)` + mono week range (`Dom a Sáb`), `"Hoje"` pill when `selectedWeekOffset != 0`, circular `<` and `>` week shift buttons.
- **Sunday-First 7-Day Pill Strip (`Dom` .. `Sáb`)**: elevated `tactileCard` strip where the selected day uses `ext.pillActiveBg` + `ext.pillActiveFg`, today (when unselected) shows an accent ring, and subtle load dots appear underneath each day number.
- **Day Controls Bar**: selected day date + block count/total hours on left; `SegmentedPillTabs(listOf("Grade", "Lista"), ...)` + compact sleep toggle chip on right.
- **Visual Hour-Grid Mode (`viewMode == 0`, default)**:
  - Compute `bounds = computeGridHourBounds(dayBlocks)` and `positioned = layoutOverlappingBlocks(dayBlocks)`.
  - `hourHeight = 76.dp`, left hour gutter `50.dp` (`07h`, `08h` ...), horizontal hairlines per hour.
  - Live `"Now"` line (`2.dp` `cs.primary` line + `8.dp` glowing dot on left edge) when `selectedDate == today` and current minute is within `[startHour*60, endHour*60]`.
  - `LaunchedEffect(selectedDate, viewMode)` scrolls smoothly near current hour (if today) or 1 hour before the earliest block of the day.
  - Position each `PositionedBlock` inside `BoxWithConstraints`: width divided cleanly by `columnCount` with `4.dp` horizontal gap, height `max(44.dp, durationDp - 4.dp)`, `16.dp` rounded tactile block card with `4.dp` left category accent bar, soft category wash, mono time range, title, lock/check badges, and tap to open `BlockDetailBottomSheet`.
- **List Mode (`viewMode == 1`)**: renders `TactileScheduleCard` list with direct checkboxes and `BlockDetailBottomSheet`.
- Bottom padding `120.dp` to clear `FloatingDockBar`.

- [ ] **Step 2: Wire updated `WeekScreen` callbacks in `RoutineApp.kt`**

Pass `onStartFocus`, `onCompleteBlockSession`, `onReportBlockDelay`, and `onToggleBlockLock` to `WeekScreen`.

- [ ] **Step 3: Verify Android APK builds cleanly**

Run: `cd /home/pedro/projetos/tasks/mobile-kmp && ./gradlew :androidApp:assembleDebug`
Expected: BUILD SUCCESSFUL.

- [ ] **Step 4: Commit**

```bash
git add mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WeekScreen.kt mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt
git commit -m "feat(mobile): add proportional visual hour-grid and list toggle to Week screen"
```

---

### Task 7: `Planos` (3-Tab), `Agente`, & `Ajustes` Polish + Full Verification

**Files:**
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/ProjectsAndCoursesScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/AgentChatScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/SettingsScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt`

**Interfaces:**
- Consumes: `computeProjectProgress`, `computeHabitWeekProgress`, `sundayWeekDates` (Task 1); `SegmentedPillTabs`, `SegmentedProgressBar`, `TactileCheckbox`, 3-state `HabitFrequencyDots`, `AbsenceBudgetMeter`, `tactileCard` (Task 3).
- Produces: Complete, unified visual language across `Planos` (3 tabs: `Projetos`, `Hábitos`, `Aulas`), `Agente`, and `Ajustes` (with top back button).

- [ ] **Step 1: Upgrade `ProjectsAndCoursesScreen.kt` to 3 clean pill tabs (`Projetos`, `Hábitos`, `Aulas`)**

- Replace `PrimaryTabRow` with `SegmentedPillTabs(listOf("Projetos", "Hábitos", "Aulas"), ...)` (tab indices: `0 = Projetos`, `1 = Hábitos`, `2 = Aulas` — update `onOpenCoursesPdf` in `RoutineApp.kt` from `plansInitialTab = 1` to `plansInitialTab = 2`).
- Accept `focusedProjectId: String?` and `onFocusedProjectConsumed: () -> Unit` so tapping a project card on `Hoje` auto-scrolls the `Projetos` `LazyColumn` to that project.
- **`Projetos` tab**: add top **Projects Overview Bento Card** (active count, overall weighted %, total remaining hours, `SegmentedProgressBar`) + upgrade every `ProjectCard` with `SegmentedProgressBar`, `%`, `X/Y tarefas · Zh rest.`, `ConnectedPrioritySelector`, `"Quebrar com IA"` pill, `TactileCheckbox` on each task row, `+1h` delay pill, and inline add-task.
- **`Hábitos` tab**: dedicated clean tab with tactile habit cards showing Sunday–Saturday `computeHabitWeekProgress` via 3-state `HabitFrequencyDots`, duration/window pills, and inline `"Novo hábito"` form.
- **`Aulas` tab**: refresh PDF upload card, pending Sunday-first editable timetable preview, and Course Absence Budget cards using `tactileCard`.
- Ensure `120.dp` bottom content padding across all 3 tabs.

- [ ] **Step 2: Polish `AgentChatScreen.kt` and `SettingsScreen.kt`**

- **`AgentChatScreen.kt`**: refresh header with circular PDF upload button, tactile assistant/user bubbles, sleek horizontal quick-prompt pills, and composer spacing that adapts smoothly whether `FloatingDockBar` is visible (adds bottom clearance `88.dp` when IME is closed, `12.dp` when IME is open!).
- **`SettingsScreen.kt`**: add `onBack: () -> Unit` with circular top-left `Back` button, replace theme `Switch` with `SegmentedPillTabs(listOf("Escuro", "Claro"), ...)` calling `onSetDarkTheme(Boolean)` / `onToggleDarkTheme()`, and refresh cards with `tactileCard`.
- Update `RoutineApp.kt` to pass `focusedProjectId`, `onFocusedProjectConsumed`, and `onBack = { showSettings = false }`.

- [ ] **Step 3: Run full verification suite (shared tests + Android debug APK build)**

Run:
```bash
cd /home/pedro/projetos/tasks/mobile-kmp && ./gradlew :shared:jvmTest :androidApp:assembleDebug
```
Expected: BUILD SUCCESSFUL, 0 compilation errors, all tests in `RoutineSharedTests` and `MobileRedesignHelpersTest` passing.

- [ ] **Step 4: Commit**

```bash
git add mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/
git commit -m "feat(mobile): unify Planos 3-tab progress view, Agent chat, and Settings with tactile design system"
```
