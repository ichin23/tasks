# Linity — Identidade Visual (Nome + Logo) e Widget "Radar de Tarefas"

**Date:** 2026-12-29
**Scope:** Mobile Android (`mobile-kmp/androidApp`, `mobile-kmp/composeApp`, `mobile-kmp/shared`). Zero backend (`routine-server` / `routine-core`) or Desktop (`crates/routine-desktop`) changes.

---

## 1. Intent & Why

Today the Android app still carries the placeholder name `"Rotina IA"` in `strings.xml`, has no launcher icon configured in `AndroidManifest.xml` (Android renders the default fallback icon), and requires opening the app to check what tasks are coming up or overdue.

The user wants:
1. A clean, memorable personal brand — **Linity** (*line + unity/clarity*) — paired with a distinctive, non-letter emblem expressing **"simplificar e organizar minha vida"** (simplifying and organizing daily life).
2. A home screen widget that immediately surfaces **upcoming tasks** upon unlocking the phone, with clear visual emphasis on **urgency and overdue status** so nothing important slips through the cracks.

---

## 2. Goals, Non-Goals, and Anti-Goals

### Goals
1. **Rename the Android app to `Linity`** (`@string/app_name` and widget picker label) while preserving `applicationId = "com.pedro.routine.android"` so existing installations upgrade seamlessly without losing stored server URL, auth token, or preferences.
2. **Ship a crisp Adaptive Icon + Monochrome Themed Icon** faithfully recreating the approved **Concept 3** interlocking origami-ribbon prism emblem (`#F2F5FC` off-white + `#6EA0FF` electric blue → `#4FD8B8` mint-teal framing a negative-space diamond over deep atmospheric ink `#0A0D14` / `#121C32`).
3. **Ship an interactive Jetpack Glance Home Screen Widget ("Radar de Tarefas")** that:
   - Displays pending tasks (`TODO` / `IN_PROGRESS`) sorted strictly by urgency: **Overdue** pinned at top (red accent), **Urgent / Due Today / High-Critical** next (amber accent), **Upcoming** below (electric blue accent).
   - Allows **checking a task off directly from the widget** (`POST /api/v1/tasks/{id}/progress` with `mark_done = true`), manually refreshing (`↻`), tapping **`+`** to launch `Linity` directly into the `QuickAddSheet`, and tapping the header or a task row to open `Linity`.
   - Renders instantly from a local cached snapshot (with graceful offline indicator when the home server/Tailscale is unreachable) and automatically refreshes whenever the in-app overview updates plus Android's periodic 30-minute refresh.
   - Matches the app's **Airy Tactile Bento** Dark (default) and Light color system and adapts cleanly across resized widget dimensions (compact 4×2 up to scrollable 4×3 / 4×4+).

### Non-Goals
- No backend (`routine-server` / `routine-core`) API or database changes — uses existing `GET /api/v1/overview` and `POST /api/v1/tasks/{id}/progress`.
- No iOS WidgetKit target in this phase (however, the pure task-urgency ranking and badge formatting logic lives in `mobile-kmp/shared` `commonMain` so iOS can reuse it later).
- No classes, habits, workouts, or fixed sleep/meal routines inside this widget (strictly tasks, keeping urgency signal razor-sharp).
- No `crates/routine-desktop` changes.
- No CI/CD pipeline or APK signing changes (deferred to a separate task).

### Anti-Goals
- Changing `applicationId` (would break seamless upgrade over the currently installed app and wipe saved `SharedPreferences`).
- Using a generic letter `L`, checkmark, calendar grid, or AI sparkle cliché for the logo.
- A blank or perpetually loading widget when Tailscale or the home server is temporarily offline.
- Silent failure when checking a task off on the widget without reverting/signaling on network error.

---

## 3. Constraints

- **Stack:** Kotlin Multiplatform (`mobile-kmp`), Android `minSdk = 26`, `compileSdk = 36`, `targetSdk = 36`, AGP `9.1.1`, Kotlin `2.3.20`, Compose Multiplatform `1.10.3`.
- **Widget Library:** Jetpack Glance (`androidx.glance:glance-appwidget` and `androidx.glance:glance-material3`, plus preview artifacts) added **only** to `mobile-kmp/androidApp` (keeping `:shared` and `:composeApp` `commonMain` cleanly iOS-compatible).
- **Glance Canonical Rules:**
  - `override val sizeMode: SizeMode = SizeMode.Exact` on the `GlanceAppWidget`.
  - Use dimension resource references (`@dimen/...`) for `android:minWidth`, `android:minHeight`, `android:minResizeWidth`, `android:minResizeHeight` in the `appwidget-provider` XML.
  - Register the `GlanceAppWidgetReceiver` in `AndroidManifest.xml` inside `<application>` after `<activity>`.
  - Use `GlanceModifier.background(Color)` directly for solid surfaces rather than `ColorProvider` on backgrounds where Glance expects direct colors/drawables; use `androidx.glance.unit.ColorProvider` with `androidx.glance.color.ColorProvider(day, night)` cleanly for text/icons.
- **Language & Timezone:** All user-facing copy in natural Brazilian Portuguese (PT-BR). All date/deadline comparisons ("Hoje", "Amanhã", "Atrasada Xd") use `TimeZone.currentSystemDefault()`.
- **Credentials & Theme Sharing:** Widget reads `server_url`, `auth_token`, and `dark_theme` directly from the existing `SharedPreferences("routine_mobile_prefs", Context.MODE_PRIVATE)`.

---

## 4. Approaches Considered

### Part 1 — Brand Identity & Logo
| Approach | Summary | Trade-offs |
|---|---|---|
| Letter `L` variants (Monogram / Bento L / Fluid Thread) | Initial-based icon marks built around the letter `L`. | Clean, but felt too generic / letter-bound; rejected in favor of an ownable abstract mark. |
| Abstract marks (Orbit / Zen Capsules / Interlocking Prism) | Three unique non-letter brand emblems in the app's Airy Tactile Bento palette. | **Interlocking Origami-Ribbon Prism (Concept 3)** chosen for being the most distinctive, flagship, ownable symbol while staying legible at launcher icon sizes. |

### Part 2 — Home Screen Widget
| Approach | Summary | Trade-offs |
|---|---|---|
| **Option 1 — Interactive Tasks Radar *(Chosen)*** | Pending tasks only, pinned Overdue (red) → Urgent/Today (amber) → Upcoming (blue), with direct check-off, refresh `↻`, and `+` Quick Add shortcut. | Surgical focus on urgency and upcoming work; omits classes and habits by design. |
| Option 2 — Full Day Agenda + Overdue Banner | Chronological timeline of today's tasks, classes, and habits plus an overdue strip. | Broader daily view, but dilutes task urgency among fixed routine blocks. |
| Option 3 — Compact Single-Hero Card (4×2) | Highlights only the #1 urgent/next task + overdue counter. | Minimal footprint, but cannot scan the queue of upcoming tasks at a glance. |

---

## 5. Design — Part 1: Linity Brand & Adaptive Icon

### 5.1 App Naming
- Update `mobile-kmp/androidApp/src/main/res/values/strings.xml`:
  - `app_name` = `Linity`
  - Widget strings: `widget_tasks_name` = `Linity · Próximas Tarefas`, `widget_tasks_description` = `Veja próximas tarefas, destaques de urgência e conclua direto da tela inicial.`
- Preserve `applicationId = "com.pedro.routine.android"` in `mobile-kmp/androidApp/build.gradle.kts`.

### 5.2 Android Adaptive Icon & Brand Mark
- **Reference artwork approved by user:** Concept 3 interlocking origami-ribbon prism ([logo_unique_3_prism_1798572059993.jpg](file:///home/pedro/.gemini/antigravity-cli/brain/ff39be4e-83fb-4c8d-a2ff-fa908fc6d8fc/logo_unique_3_prism_1798572059993.jpg)).
- **Canonical geometry (180° rotational symmetry around center, 45°-tilted diamond core):**
  - Centered inside the `66dp` safe zone of a `108dp × 108dp` Adaptive Icon viewport (~26% outer margin on each side).
  - **Upper-left folded ribbon half:** A 45°-angled rounded-cap bar extending up-right from the left corner, smoothly curving downward around the left side into a folded lower-left return flap that meets the bottom corner of the central negative-space diamond. Main body gradient: crisp off-white `#F2F5FC` → cool ice `#DCE8FF`; subtle inner-fold crescent shadow `#BACCE8` along the curved tuck.
  - **Lower-right folded ribbon half (180° mirror of upper-left):** A 45°-angled rounded-cap bar extending down-left from the right corner, curving upward around the right side into an upper-right return flap meeting the top corner of the central negative-space diamond. Main body gradient: luminous electric blue `#6EA0FF` (top-right) → fresh mint-teal `#4FD8B8` (bottom-left); subtle inner-fold shade `#3B74D9` along the curved tuck.
  - **Central negative space:** A crisp, rotated square/diamond void framed by the two interlocking ribbon halves, giving the mark its unmistakable flagship silhouette.
- Implemented as **lossless Android Vector Drawables** (`minSdk 26` supports `<aapt:attr name="android:fillColor">` gradients natively):
  - `res/drawable/ic_launcher_background.xml`: deep atmospheric ink `#0A0D14` with subtle centered radial navy glow `#142038`.
  - `res/drawable/ic_launcher_foreground.xml`: `108dp × 108dp` vector drawable implementing the two folded ribbon halves + inner fold shadows inside the `66dp` safe zone.
  - `res/drawable/ic_launcher_monochrome.xml`: clean single-color vector silhouette of the two interlocking ribbons with crisp negative-space seam for Android 13+ Material You themed icons.
  - `res/drawable/ic_linity_mark.xml`: compact `24dp × 24dp` brand emblem (tight bounding box, no 108dp adaptive padding) for use in the widget header.
  - `res/mipmap-anydpi-v26/ic_launcher.xml` and `res/mipmap-anydpi-v26/ic_launcher_round.xml` referencing `background`, `foreground`, and `monochrome`.
- Wire `android:icon="@mipmap/ic_launcher"` and `android:roundIcon="@mipmap/ic_launcher_round"` on `<application>` in `AndroidManifest.xml`.

---

## 6. Design — Part 2: "Radar de Tarefas" Home Screen Widget

### 6.1 Shared Urgency Ranking Engine (`mobile-kmp/shared`)
Add a pure, platform-agnostic module `WidgetTaskRadar.kt` in `com.pedro.routine.model` (unit-tested in `:shared:jvmTest`):

#### Inclusion Rules
- Include tasks from `ScheduleOverview.tasks` where `status == TaskStatus.TODO || status == TaskStatus.IN_PROGRESS`.
- Exclude `DONE` and `CANCELLED` tasks (and tasks whose parent project is `ARCHIVED` or `DONE`, if the project exists in `overview.projects`).

#### Effective Priority, Effective Deadline & Associated Context
- `effectivePriority = task.priorityOverride ?: project?.priority ?: Priority.MEDIUM`
- `effectiveDeadline = task.deadlineAt ?: project?.deadlineAt` *(our call: mirrors the backend scheduler in `crates/routine-core/src/scheduler.rs`, which already treats `task.deadline_at.or(project.deadline_at)` as the task's deadline, and ensures deadlines entered at the project level surface accurately in the widget).*
- `nextBlock`: earliest non-completed, non-skipped `TimeBlock` where `kind == BlockKind.TASK && refId == task.id` and `endAt >= now`.
- Overdue conditions (crisp and predictable):
  1. **Deadline overdue:** `effectiveDeadlineInstant != null && effectiveDeadlineInstant < now` → `UrgencyTier.OVERDUE`
  2. **Missed unrecovered slot:** `effectiveDeadlineInstant == null` (or not yet past deadline), task has a past `TASK` block (`endAt < now`, `status == MISSED` or `PLANNED`/`IN_PROGRESS`) and `remainingMinutes > 0` and NO upcoming scheduled block (`nextBlock == null`) → `UrgencyTier.OVERDUE` (badge: `"Bloco perdido"`).

#### Urgency Classification (`UrgencyTier`)
Evaluated in strict precedence order:
1. **`OVERDUE` (Red `#FF8A8A` dark / `#C72630` light):**
   - `effectiveDeadlineInstant < now`, OR missed unrecovered block as defined above.
   - Badge examples:
     - Past deadline by `< 24h`: `"Atrasada"` (or `"Atrasada Xh"` if 1–23h)
     - Past deadline by `>= 1 day`: `"Atrasada ${days}d"`
     - Missed unrecovered slot (no past deadline): `"Bloco perdido"`
2. **`URGENT` (Amber `#FFB46B` dark / `#C76810` light):**
   - Not `OVERDUE`, AND any of:
     - `effectiveDeadlineInstant` falls on `today` (local date) → badge `"Hoje HH:mm"` (or `"Hoje"` if 23:59)
     - `effectiveDeadlineInstant` is within the next 24h (e.g., tomorrow morning) → badge `"Amanhã HH:mm"`
     - `effectivePriority == Priority.CRITICAL` → badge `"Crítica"`
     - `effectivePriority == Priority.HIGH` → badge `"Alta"`
3. **`UPCOMING` (Blue `#6EA0FF` dark / `#2B62E0` light):**
   - All remaining pending tasks.
   - Badge (optional / compact): `"Amanhã"`, `"DD/MM"`, or omitted if neither near deadline nor elevated priority.

#### Sorting Order
Sort deterministically by:
1. `UrgencyTier` rank (`OVERDUE` → `URGENT` → `UPCOMING`)
2. Within `OVERDUE`: earliest `effectiveDeadline` first (most overdue at top); tasks without `effectiveDeadline` after dated ones, sorted by `effectivePriority.level` desc.
3. Within `URGENT`: due today/soonest `effectiveDeadline` first, then `effectivePriority.level` desc, then earliest `nextBlock.startAt`.
4. Within `UPCOMING`: earliest `nextBlock.startAt` first (scheduled tasks before unscheduled), then earliest `effectiveDeadline`, then `effectivePriority.level` desc, then `title` asc.

#### Subtitle Formatting (1 concise line per row)
- Compose up to two compact parts separated by ` · `:
  - Project name (if present, truncated cleanly)
  - Next scheduled slot if present (`"Hoje 19:30"`, `"Amanhã 09:00"`, `"Qui 14:00"`), otherwise remaining duration (`formatDurationMinutes(remainingMinutes)`).
  - Example: `"TCC · Hoje 19:30"` or `"Faculdade · 1h 30min"`.

#### Summary Header Counters
- `overdueCount`: count of `OVERDUE` items
- `urgentCount`: count of `URGENT` items
- `totalPendingCount`: total pending tasks
- Header status text:
  - If `overdueCount > 0`: `"$overdueCount atrasada(s)"` (tinted red)
  - Else if `urgentCount > 0`: `"$urgentCount urgente(s)"` (tinted amber)
  - Else if `totalPendingCount > 0`: `"$totalPendingCount pendente(s)"` (muted neutral)
  - Else: `"Tudo em dia"` (mint `#4FD8B8`)

### 6.2 Visual Layout & Responsive Sizing (Jetpack Glance)

```text
┌─────────────────────────────────────┐
│ ❖ Linity    2 atrasadas      ↻  +   │  ← Header bar (tap brand/title → open app)
├─────────────────────────────────────┤
│ ┃ ○ Entregar relatório TCC          │
│ ┃   TCC · Hoje 19:30     [ATRAS 1d] │  ← Red 4dp bar + red pill badge
│ ┃ ○ Revisar endpoints do app        │
│ ┃   Tasks · 1h           [HOJE 18h] │  ← Amber 4dp bar + amber pill badge
│ ┃ ○ Estudar grafos                  │
│ ┃   Faculdade · 20:00–21:30         │  ← Blue 4dp bar
└─────────────────────────────────────┘
```

- **Surface & Theme:** Respects the user's saved `dark_theme` preference from `routine_mobile_prefs` (default Dark):
  - Dark: Outer canvas `#0A0D14`, item cards `#181F30`, primary text `#F2F5FC`, secondary `#96A4C0`, accents Red `#FF8A8A`, Amber `#FFB46B`, Blue `#6EA0FF`, Mint `#4FD8B8`.
  - Light: Outer canvas `#F2F6FC`, item cards `#FFFFFF`, primary text `#121722`, secondary `#5B6780`, accents Red `#C72630`, Amber `#C76810`, Blue `#2B62E0`, Mint `#0E8A74`.
- **Responsive sizing (`SizeMode.Exact`):**
  - Default widget size: `4×3` (`targetCellWidth = 4`, `targetCellHeight = 3`), resizable down to `3×2` (`minResizeWidth`, `minResizeHeight` via `@dimen/`) and up to full screen.
  - Compact height (`< 150.dp`): compact header + tight item padding showing top items cleanly without clipping.
  - Standard / tall (`>= 150.dp`): full Bento item cards inside a Glance `LazyColumn` (scrollable list, capped at top 20 prioritized tasks to keep RemoteViews memory lean).
  - Narrow width (`< 230.dp`): hides secondary text pill or truncates gracefully to 1 line so the checkbox and title never squash.

### 6.3 Interactive Actions & Deep Links
1. **Check off task (`○` button on each row):**
   - Triggers a Glance `ActionCallback` (`CompleteTaskWidgetAction`) with `taskId` parameter.
   - Optimistically removes the task from the cached snapshot and immediately re-renders the widget so feedback feels instant.
   - Calls `RoutineApiClient.reportTaskProgress(taskId = taskId, markDone = true)`, then fetches a fresh `overview()` to update the cache with the server's rescheduled truth.
   - On network/API failure: restores the previous snapshot, stores a brief error status (`"Falha ao concluir · toque ↻"`), and re-renders.
2. **Manual Refresh (`↻` button):**
   - Triggers `RefreshTasksWidgetAction` which fetches `overview()`, updates the local cache + `lastSyncedAt` timestamp, and re-renders.
3. **Quick Add (`+` button):**
   - Launches `MainActivity` with intent extra `EXTRA_OPEN_QUICK_ADD = true` (`android:launchMode="singleTop"`).
   - `MainActivity` forwards an incrementing `openQuickAddRequestId` to `RoutineApp`, which sets `showQuickAdd = true` (closing Settings/Focus overlays if needed) so the user lands straight on the Quick Add sheet.
4. **Tap on Header or Task Row:**
   - Opens `MainActivity` normally (`Linity` Today screen).

### 6.4 Caching, Sync & Edge States
- **Local Snapshot Cache (`WidgetSnapshotStore`):** Stores serialized `ScheduleOverview` JSON, `lastUpdatedEpochMs`, and optional transient `lastError` in dedicated `SharedPreferences("linity_widget_cache", Context.MODE_PRIVATE)`.
- **Sync Triggers:**
  1. **App-driven instant sync:** Whenever `RoutineStore` inside `MainActivity` receives a new `overview` or changes `darkTheme`, `MainActivity` writes the latest snapshot into `WidgetSnapshotStore` and calls `LinityTasksWidget.updateAll(applicationContext)` on `Dispatchers.IO`.
  2. **Periodic refresh:** `android:updatePeriodMillis="1800000"` (30 min) triggers `onUpdate` in `LinityTasksWidgetReceiver`, which fetches fresh `overview()` in the background (`goAsync()` + coroutine on `Dispatchers.IO`) and updates the widget.
  3. **Manual refresh / Check-off:** Direct Glance `ActionCallback`s.
- **Edge States:**
  - **Not configured** (empty `authToken` or `serverUrl`): Friendly card `"Configure o servidor na Linity"` with tap-to-open action.
  - **Empty (0 pending tasks):** Clean mint state `"Tudo em dia! Nenhuma tarefa pendente."` + `+ Nova tarefa` button.
  - **Offline with cached data:** Renders the cached task list normally and shows a subtle footer/subtitle indicator `"Offline · atualizado HH:mm"`.
  - **Offline with no cache yet:** Friendly retry state `"Sem conexão com o servidor"` + `"Tentar novamente"` button (`↻`).

---

## 7. What's Left to the Builder

- Exact Glance library version compatible with AGP `9.1.1` / `compileSdk = 36` (prefer latest stable `1.1.x` or `1.2.x` available on Google Maven without bumping `compileSdk` to 37).
- Exact SVG/Android VectorDrawable path coordinates for `ic_launcher_foreground.xml`, `ic_launcher_monochrome.xml`, and `ic_linity_mark.xml` matching the approved Concept 3 artwork.
- Exact `dimens.xml` values for `minWidth`, `minHeight`, `minResizeWidth`, `minResizeHeight` and Glance XML preview layout (`widget_tasks_preview.xml`) for the Android widget picker.

---

## 8. Verification Criteria

- `./gradlew :shared:jvmTest` passes all existing tests plus new unit tests in `WidgetTaskRadarTest.kt` covering overdue deadlines, missed blocks, urgent/today/priority classification, tie-breaking sort order, PT-BR badges, and empty states.
- `./gradlew :androidApp:assembleDebug` succeeds cleanly with zero unresolved Glance/vector/manifest errors.
- `cargo test --workspace` remains green (confirming zero accidental changes to Rust crates).
- Install the built APK onto the connected Android device via `adb install -r` and verify:
  - App appears as **Linity** with the Concept 3 Adaptive Icon (and monochrome icon when themed icons are enabled).
  - Adding **Linity · Próximas Tarefas** to the home screen renders live tasks with red/amber/blue urgency highlights, direct check-off works, `+` opens Quick Add, and resizing adapts smoothly.
