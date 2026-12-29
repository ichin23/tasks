# Mobile UI Redesign — Airy Tactile Bento + Visual Schedule + Focus Mode

**Date:** 2026-12-29
**Scope:** Phase 1 of 2 — Mobile KMP (`mobile-kmp`, Android + iOS via Compose Multiplatform). Phase 2 (Desktop `crates/routine-desktop`) will adopt this same visual language, token system, and core flows in a separate follow-up design and plan.

---

## 1. Intent & Why

The current mobile UI (`mobile-kmp`) works reliably with the home server, but feels like an early developer scaffold:
- `TodayScreen` and `WeekScreen` are flat text timelines with minimal visual hierarchy.
- There is no at-a-glance summary of today's progress or active project completion on the Home screen.
- There is no fast global entry point (`+`) to add a task, project, habit, or quick agent command from anywhere.
- The bottom navigation bar is a crowded 5-tab standard Material bar combined with an overlapping FAB.
- During deep work (e.g., writing a thesis chapter), there is no dedicated focus experience to time a block and log real progress back to the scheduler.

The user wants an everyday companion that feels **light, airy, tactile, and complete** — inspired by clean floating-dock bento dashboards, proportional visual timelines with color-coded left accent bars, pill-segmented project progress indicators, and an immersive circular Focus Session timer — while keeping **Dark Mode as the default** and delivering equally polished Light Mode parity.

---

## 2. Goals, Non-Goals, and Anti-Goals

### Goals
1. **Floating Pill Dock + Separate `+` Quick-Add Button** across the 4 primary tabs (`Hoje`, `Semana`, `Planos`, `Agente`), moving `Ajustes` to a clean top-right header action on `Hoje`.
2. **Tactile Bento Home (`Hoje`)** featuring:
   - Contextual PT-BR greeting, live connection pill, Undo/Refresh/Settings controls.
   - Upgraded **Hero Focus Card** with direct entry into **Focus Mode** (`Foco`), `+1h`, and `Concluir`.
   - **2-Column Bento Metrics Row** (Today's block/hour completion + top Habit / Course safety status).
   - **Active Projects Progress Strip** with **pill-segmented progress bars**, completion %, remaining tasks, and remaining hours.
   - **Tactile Day Schedule Cards** with 4dp category accent bars, soft tonal tints, direct completion checkboxes, lock indicators, and a compact Block Detail / Actions bottom sheet.
3. **Visual Hour-Grid Week (`Semana`)** with a high-contrast Sunday-first (`Dom → Sáb`) day pill strip, proportional vertical hour grid with category-tinted cards, live "now" indicator line, overlap handling, and a quick `Grade | Lista` toggle.
4. **Immersive Focus Mode (`FocusSessionScreen`)** with a circular canvas countdown dial, clock-anchored timer (drift-free across backgrounding), pause/resume, `+15 min`, and real backend progress logging via `POST /api/v1/tasks/{id}/progress` (and block completion for non-task blocks).
5. **Upgraded `Planos` (3 clean tabs: `Projetos`, `Hábitos`, `Aulas`)**, **`Agente`**, and **`Ajustes`** using the exact same visual vocabulary and tactile components.
6. **Cohesive Dark (default) & Light themes** with a structured, portable token layer (`RoutineTheme.kt`) designed to be mirrored cleanly in `crates/routine-desktop` in Phase 2.

### Non-Goals
- No backend (`routine-server` / `routine-core`) API or database changes — 100% built on existing REST + SSE endpoints.
- No Desktop (`crates/routine-desktop`) implementation in this spec (scheduled for Phase 2).
- No Android ForegroundService / persistent OS lockscreen notification for the Focus timer in v1 (timer uses wall-clock anchoring via `Clock.System.now()` so returning from background stays accurate without adding platform notification permission flows).
- No offline mutation queue / local SQLite cache in this UI redesign.

### Anti-Goals
- Muddy, flat slate-gray dark cards with low contrast or heavy 1px ghost-card borders everywhere.
- Crowding 5+ destinations into the floating pill dock or colliding the floating dock with the keyboard/chat composer.
- Removing or hiding existing safety/domain features: class-skip approval cards (must NEVER auto-apply), editable Sunday-first PDF timetable review, Undo banner/button, SSE live sync, or class/task lock toggles.
- Requiring users to visit multiple screens just to know how their projects are progressing or to add a quick task.

---

## 3. Constraints

- **Stack:** Kotlin Multiplatform (`mobile-kmp/shared` + `mobile-kmp/composeApp` + `mobile-kmp/androidApp`), Compose Multiplatform `1.10.3`, Compose Material3 `1.10.0-alpha05`, Kotlin `2.3.20`, `kotlinx-datetime 0.6.2`. Must compile cleanly for Android (minSdk 26, compileSdk 36) and remain `commonMain`-compatible for iOS (`iosArm64`, `iosSimulatorArm64`).
- **Dependencies:** Zero new third-party libraries; all custom graphics (segmented progress bar, mini ring, visual hour grid, circular focus dial, tactile surfaces, icons) use Compose Foundation/UI/Canvas/Material3 and embedded fonts (`Plus Jakarta Sans`, `JetBrains Mono`).
- **Language & Calendar:** All user-facing copy in natural Brazilian Portuguese (PT-BR). Weeks are strictly **Sunday-first (`Dom → Sáb`)**.
- **Theme Default:** `darkTheme = true` remains the default in `RoutineAppConfig`, while both Dark and Light palettes are first-class. Android `MainActivity` must update system bar light/dark icon contrast dynamically when `darkTheme` changes.
- **Edge-to-Edge:** Proper `statusBarsPadding()`, `navigationBarsPadding()`, and `imePadding()` across all screens, sheets, and floating dock.

---

## 4. Approaches Considered

| Approach | Summary | Trade-offs |
|---|---|---|
| **Option 1 — Bento Hoje + Visual Hour-Grid + Floating Dock with `+`** | Full bento Home (Hero, 2-col metrics, project progress strip, tactile timeline) + visual hour-grid Week + floating 4-tab pill dock with separate `+` quick-add sheet. | High daily utility and completeness; requires disciplined spacing and minimum block height on the hour grid. |
| **Option 2 — Schedule-First Minimalist** | Merges Today + Week into a single calendar timeline; moves project progress and metrics to a secondary tab. | Ultra-minimal for pure time checking, but hides project progress and daily overview behind a tab switch. |
| **Option 3 — Option 1 + Focus Mode** *(Chosen)* | Everything in Option 1, plus a full-screen circular **Focus Session** countdown dial launched from the Hero card or any block, logging actual elapsed minutes back to the server. | Slightly larger v1 scope (adds Focus timer state and canvas dial), but directly fulfills the "everyday companion that never leaves you hanging" goal for deep work. |

**Decision:** Proceed with **Option 3 (Option 1 + Focus Mode)** for Mobile first, then port the visual system and key patterns to Desktop in Phase 2.

---

## 5. Design System & Visual Tokens ("Airy Tactile Bento")

Designed as a portable token set (surface hierarchy, category washes, typography, radii) that works identically in concept for Desktop Phase 2.

### 5.1 Color System — Dark (Default) & Light

#### Dark Palette (Default — Deep Atmospheric Ink)
- **Canvas (`background` / `surface`):** `#0A0D14` with a subtle top ambient radial wash (`#142038` at 45% alpha fading to transparent over the top 280dp) so the background feels luminous and deep rather than flat charcoal.
- **Surface Hierarchy:**
  - `surfaceContainerLowest` (recessed wells, inputs): `#0F131E`
  - `surfaceContainerLow` (secondary strips): `#131826`
  - `surfaceContainer` (bento cards, timeline cards): `#181F30`
  - `surfaceContainerHigh` (floating pill dock, elevated sheets): `#1F283D`
  - `surfaceContainerHighest` (chips, unfilled tracks): `#2A354F`
- **Tactile Rim Highlight:** Top-edge hairline `Color.White.copy(alpha = 0.08f)` on raised cards and floating dock (`1.dp` vertical gradient stroke from `0.10f` top to `0.02f` bottom) for crisp tactile separation without heavy borders.
- **Text / Ink:**
  - `onSurface`: `#F2F5FC`
  - `onSurfaceVariant`: `#96A4C0`
  - `outline`: `#5D6B88`
- **High-Contrast Pill Accent (active day pill, `+` button, active dock pill):**
  - `pillActiveBg`: `#F2F5FC` / `pillActiveFg`: `#0C111C` (inverted crisp pill for unmistakable focus)
  - Primary Accent (`primary`): `#6EA0FF` (`onPrimary`: `#081B40`, `primaryContainer`: `#1B2F59`)
  - Secondary Accent (`secondary`): `#4FD8B8` (`onSecondary`: `#042E26`, `secondaryContainer`: `#133C36`)
  - Tertiary / Alert (`tertiary`): `#FFB46B` (`onTertiary`: `#3E1D02`, `tertiaryContainer`: `#462910`)
  - Success: `#5CE092` | Error: `#FF8A8A`

#### Light Palette (Daylight Frosted Bento)
- **Canvas (`background` / `surface`):** `#F2F6FC` with a soft airy sky-blue top wash (`#DCE9FF` at 55% alpha fading to transparent over the top 280dp — inspired by Reference 3).
- **Surface Hierarchy:**
  - `surfaceContainerLowest` (recessed wells, inputs): `#E7EEF9`
  - `surfaceContainerLow`: `#EDF2FA`
  - `surfaceContainer` (bento cards): `#FFFFFF` (at 94% alpha over canvas with soft diffused blue-tinted shadow `rgba(34, 58, 108, 0.08)`)
  - `surfaceContainerHigh` (floating pill dock, sheets): `#FFFFFF` (with subtle `rgba(255,255,255,0.9)` rim and `12.dp` soft shadow)
  - `surfaceContainerHighest` (unfilled tracks, inactive chips): `#E2E9F5`
- **Text / Ink:**
  - `onSurface`: `#121722`
  - `onSurfaceVariant`: `#5B6780`
  - `outline`: `#8C98B0`
- **High-Contrast Pill Accent:**
  - `pillActiveBg`: `#121722` / `pillActiveFg`: `#FFFFFF` (signature crisp black pill from References 1 & 3)
  - Primary Accent (`primary`): `#2B62E0` (`onPrimary`: `#FFFFFF`, `primaryContainer`: `#DDE8FF`)
  - Secondary Accent (`secondary`): `#0E8A74` (`onSecondary`: `#FFFFFF`, `secondaryContainer`: `#D2F4EC`)
  - Tertiary / Alert (`tertiary`): `#C76810` (`onTertiary`: `#FFFFFF`, `tertiaryContainer`: `#FFE8CF`)
  - Success: `#148445` | Error: `#C72630`

### 5.2 Category Color System (`BlockKind`)
Each `BlockKind` has a dedicated `(accent, cardTintDark, cardTintLight)` triplet used consistently across Hero cards, Today cards, Week hour-grid blocks, and Focus Mode:
- **TASK (`Tarefa`):** Accent `#5B9BFF` (dark) / `#2B62E0` (light) | Soft wash `#1A2B4C` (dark) / `#EAF1FF` (light)
- **CLASS (`Aula`):** Accent `#FF9E57` (dark) / `#D46B18` (light) | Soft wash `#362417` (dark) / `#FFF1E4` (light)
- **HABIT (`Hábito`):** Accent `#47D6A8` (dark) / `#128A68` (light) | Soft wash `#14322B` (dark) / `#E6F8F1` (light)
- **WORK (`Trabalho`):** Accent `#A38BFF` (dark) / `#6D4EE3` (light) | Soft wash `#241E3E` (dark) / `#F0ECFF` (light)
- **PERSONAL (`Rotina`):** Accent `#F07CC8` (dark) / `#C43E96` (light) | Soft wash `#341C2E` (dark) / `#FCEBF6` (light)
- **SLEEP (`Sono`):** Accent `#7D8CA8` (dark) / `#6E7D99` (light) | Soft wash `#191E2A` (dark) / `#EEF1F7` (light)

### 5.3 Typography & Shapes
- **UI & Headings:** Embedded `Plus Jakarta Sans` (Regular 400, Medium 500, SemiBold 600, Bold 700).
- **Tabular Data / Clocks / Metrics:** Embedded `JetBrains Mono` (Regular 400, SemiBold 600) with `fontFeatureSettings = "tnum"` on countdowns, time ranges, percentages, and ratios.
- **Corner Radii:**
  - Hero cards & Floating dock: `28.dp` (`RoutineRadius.XL`)
  - Bento metric cards & Project cards: `22.dp`
  - Schedule block cards (Today & Week grid): `18.dp` (with `4.dp` rounded vertical accent bar inset `8.dp` from top/bottom, `6.dp` from left)
  - Buttons, chips, day pills, segmented bar pills: `RoutineRadius.Full`

---

## 6. Navigation Architecture

### 6.1 Floating Pill Dock + Separate `+` Action
Replaces the legacy Material `NavigationBar` and floating `FAB`:
- Anchored at the bottom of the root `Box`, floated with `padding(horizontal = 20.dp, bottom = 12.dp)` plus `navigationBarsPadding()`.
- **Left/Center — Floating Navigation Capsule (`height = 64.dp`, `CircleShape`):**
  - 4 primary destinations:
    1. `Hoje` (Home/Dashboard icon)
    2. `Semana` (Calendar/Grid icon)
    3. `Planos` (Folder/Layers icon — Projects, Habits, Courses)
    4. `Agente` (Sparkle/Chat icon)
  - Each item is a `48.dp+` touch target with icon + concise indicator: selected item renders inside an animated spring-pill (`pillActiveBg` or subtle primary pill) with filled icon; unselected items render outlined icon in `onSurfaceVariant`.
  - When `pendingProposals.isNotEmpty()`, a small `tertiary` badge dot appears on `Hoje`.
- **Right — Detached Circular `+` Button (`56.dp`, `CircleShape`, `12.dp` gap from capsule):**
  - High-contrast circular button (`pillActiveBg` fill, `pillActiveFg` `+` icon) — immediately accessible from any of the 4 main tabs.
  - Tapping opens the **Quick-Add Bottom Sheet**.
- **Visibility Rules:**
  - Visible on `Hoje`, `Semana`, `Planos`, and `Agente`.
  - Automatically hides smoothly (`AnimatedVisibility` fade + slide down) when:
    - Viewing full-screen `Ajustes` (`SettingsScreen`).
    - Viewing full-screen `FocusSessionScreen`.
    - Soft keyboard (`WindowInsets.isImeVisible` / IME bottom inset > 0) is open on `Agente` so the chat composer sits directly above the keyboard without obstruction.
- **Scroll Clearance:** Every scrollable screen adds `112.dp` bottom content padding (plus `navigationBarsPadding()`) so the last item scrolls cleanly above the floating dock.

### 6.2 Settings & Overlay Routes
- `Ajustes` is opened via a circular icon button in `Hoje`'s top bar (and from the unconfigured server setup card). It renders with a top back button (`← Ajustes`) returning to the previous tab.
- `FocusSessionScreen` opens as a full-screen overlay state (`activeFocusBlockId: String?`) above the main scaffold, preserving scroll state on the underlying tab when dismissed.

---

## 7. Screen-by-Screen Specifications

### 7.1 `Hoje` (Today Bento Dashboard)
Top-to-bottom vertical flow in a `LazyColumn`:
1. **Top Header Row:**
   - Left: Contextual PT-BR greeting (`"Bom dia"`, `"Boa tarde"`, `"Boa noite"` based on local hour) in `headlineSmall` bold + date & live connection status dot/pill (`Terça, 29 de dezembro · ● Online`).
   - Right: Subtle circular icon buttons (`40.dp` tactile circles):
     - `Undo` (shown only when `canUndo == true`)
     - `Refresh` (rotates/pulses subtly while `state.isLoading`)
     - `Settings` (gear icon)
2. **Unconfigured Prompt** (only when `connectionStatus == UNCONFIGURED`): clean tactile card with CTA `"Abrir Ajustes"`.
3. **Pending Proposals** (if `pendingProposals.isNotEmpty()`): Warm tertiary tactile hero card(s) with full candidate breakdown (for `ClassSkip`) and explicit `Recusar` / `Aprovar` (or `Revisar grade` for `PdfImport`). Never auto-applied.
4. **Hero Focus Card** (current in-progress block, or next non-sleep upcoming block, or `"Dia livre de pendências"` empty hero):
   - Soft category-tinted gradient card (`28.dp` radius) with top-rim highlight.
   - Top row: Monospace time range + duration/remaining (`14:00 – 16:00 · 1h12 restantes`) + status pill (`Em andamento` or `Próximo`).
   - Title (`headlineSmall` bold, max 2 lines) + optional project name subtitle if `block.kind == TASK` and matching task/project exists.
   - Animated `WavyProgressBar` (active block) or subtle countdown bar (upcoming block).
   - Actions row:
     - Left: `+1h` subtle pill (only for `TASK` blocks with `refId != null`).
     - Right: Secondary tactile pill **`Foco`** (play/timer icon — launches `FocusSessionScreen` for this block) + single high-emphasis filled pill **`Concluir`**.
5. **2-Column Bento Metrics Row (`12.dp` gap, equal width):**
   - **Left Tile — Progresso de Hoje:**
     - Title `"Hoje"`, big tabular ratio (`4 / 7`), compact `36.dp` circular progress ring (`Canvas`), and subtitle with total planned hours (`5h 20m planejadas`, excluding sleep).
   - **Right Tile — Hábitos & Aulas:**
     - If habits exist: shows primary habit name (e.g. `"Academia"`), **`completed / target`** ratio in the current Sunday–Saturday week (`sundayWeekDates`), 3-state tactile dots (`HabitFrequencyDots`: solid = completed, hollow ring = scheduled remaining, muted = unscheduled), and sublabel (e.g. `"2 feitas · 2 agend."` or `"esta semana"`).
     - Else if courses exist: shows lowest remaining safe skips across courses (`"Faltas seguras"`, e.g. `"3 mín."` with color-coded safety indicator).
     - Else: shows total pending tasks count (`"Tarefas ativas"`).
     - Tapping navigates to `Planos` (relevant tab).
6. **Projetos Ativos (Project Progress Strip):**
   - Only shown when `overview.projects` has at least 1 active project (`status == ACTIVE`).
   - Section header `"Projetos ativos"` + `"Ver tudo"` button (navigates to `Planos`, tab `Projetos`).
   - Horizontal `LazyRow` (`12.dp` spacing; single card expands to `fillMaxWidth()`, multiple cards use `284.dp` width so the next card peeks invitingly).
   - Each **Project Progress Card**:
     - Top row: Project name (`titleMedium` bold, 1 line ellipsis) + Priority pill (`P5`, `P4`, etc. colored by urgency).
     - **Segmented Pill Progress Bar** (custom `Canvas`/Compose component: `22` crisp vertical rounded pill segments, filled segments tinted in primary/accent, unfilled in `surfaceContainerHighest`, animated on change — directly honoring Reference 1).
     - Bottom row: Bold tabular percentage (`68%`) on left; remaining tasks & hours (`3 tarefas · 6h rest.`) in mono on right.
     - Tapping navigates to `Planos` → `Projetos` scrolled/focused to that project.
7. **Agenda de Hoje (Tactile Schedule Cards):**
   - Section header `"Agenda de hoje"` + `"Replanejar"` subtle pill action.
   - Filters out `isSkipped` blocks; hides `SLEEP` by default if `hideSleepInWeek` is enabled, or shows subtle dimmed sleep pill if shown.
   - Each block renders as a **Tactile Schedule Card** (`18.dp` radius):
     - `4.dp` rounded vertical category color bar on the left edge.
     - Subtle category tint background (muted when `COMPLETED`).
     - Center: mono time range (`14:00 – 16:00`) + category label + optional lock badge (`Fixo` / `Obrigatória`), and bold block title (struck-through / dimmed when completed).
     - Right: **Tactile circular checkbox (`28.dp` visual inside `44.dp` touch target)** — tapping completes the block with spring fill animation. For multi-chunk `TASK` blocks (`task.remainingMinutes > block.durationMinutes()`), marks the block `COMPLETED` first and logs `addActualMinutes = block.durationMinutes()` (`markDone = false`) so remaining future chunks are preserved; when `remainingMinutes <= block.durationMinutes()`, marks both the block `COMPLETED` and the task `DONE`.
     - Tapping the card body opens the **Block Detail / Actions Sheet**.

### 7.2 Block Detail / Actions Bottom Sheet
Shared across `Hoje` and `Semana` whenever a user taps any schedule block card:
- Header: Category pill, block title, formatted date & local time range + duration, current status (`Planejado` / `Em andamento` / `Concluído`), and linked project name if applicable.
- Tactile Action Grid / List:
  - **Iniciar sessão de foco** (opens `FocusSessionScreen` for this block — available for non-sleep, non-completed blocks).
  - **Concluir este bloco** (if not completed; calls `completeBlockSession(block, elapsedMinutes = block.durationMinutes(), completeWholeTask = remaining <= duration)`).
  - **Concluir tarefa inteira** (shown additionally for multi-chunk `TASK` blocks when `task.remainingMinutes > block.durationMinutes()`; marks block `COMPLETED` and task `DONE`).
  - **Adiar +30 min** / **Adiar +1h** (for `TASK` blocks with `refId != null`).
  - **Travar / Destravar horário** (for `CLASS`, `TASK`, `PERSONAL` blocks).

### 7.3 `Semana` (Visual Hour-Grid + List Toggle)
1. **Header:**
   - Left: Active month & year title (e.g. `"Dezembro 2026"` or `"Dez / Jan"` when week spans months) + week date range (`27/12 – 02/01 · Dom a Sáb`).
   - Right: `"Hoje"` pill (when `selectedWeekOffset != 0`) + `<` and `>` week shift circular buttons.
2. **Sunday-First 7-Day Pill Strip (`Dom` .. `Sáb`):**
   - Clean elevated horizontal container (`22.dp` radius) holding 7 day pills.
   - Selected day uses the signature high-contrast pill (`pillActiveBg` + `pillActiveFg`).
   - Today (when unselected) shows a crisp accent border/ring.
   - Below each day number: a compact indicator dot (or 2–3 tiny dots proportional to block count) showing scheduled load.
3. **Day Controls Bar:**
   - Left: Selected day full title (`Quarta, 30 de dezembro`) + block count & total hours (`6 blocos · 7h 30m`).
   - Right:
     - **View Mode Segmented Pill:** `Grade` (grid icon) | `Lista` (list icon). Defaults to **`Grade`**.
     - **Sleep Filter Chip:** compact toggle (`Sono` on/off).
4. **Visual Hour-Grid Mode (Default):**
   - Vertical scrollable timeline (`Box` inside `verticalScroll`) with:
     - Left hour gutter (`52.dp` width, mono labels `07h`, `08h`, ... `23h`).
     - Dynamic hour range: `startHour = min(7, earliestVisibleBlockHour)` to `endHour = max(22, latestVisibleBlockEndHour)` (clamped `0..24`), with `hourHeight = 76.dp`.
     - Crisp horizontal hour hairlines (`divider` color) across the timeline canvas.
     - **Live "Now" Line** (only when `selectedDate == today`): `2.dp` primary horizontal rule with an `8.dp` glowing dot on the left gutter edge at exact current minute offset.
     - **Auto-scroll on open/day change:** scrolls smoothly near current hour (if today) or 1 hour before the first block of the selected day.
     - **Proportional Positioned Block Cards:**
       - Top offset = `((startMinutes - startHour * 60) / 60f) * hourHeight`.
       - Height = `max(44.dp, (durationMinutes / 60f) * hourHeight - 4.dp)` so short blocks stay readable and tappable.
       - **Overlap layout:** Pure helper function groups overlapping blocks into columns (`columnIndex`, `columnCount`) so concurrent blocks sit side-by-side cleanly without hiding each other.
       - Card styling matches Reference 1: `16.dp` radius, soft category gradient wash, `4.dp` left accent bar, time range (`09:15 – 11:45`), title, lock icon if locked, check icon if completed. Tapping opens the **Block Detail / Actions Sheet**.
5. **List Mode (Toggle):**
   - Renders the selected day's blocks using the exact same **Tactile Schedule Cards** as `Hoje`, with direct completion checkboxes and tap-for-details.

### 7.4 `Modo Foco` (`FocusSessionScreen`)
Full-screen immersive overlay strictly backed by an existing `TimeBlock` (`activeFocusBlockId: String?`), launched from Hero Focus Card, Block Detail Sheet, or Quick-Add `Mais` shortcut (when a current/next non-sleep block exists):
- **State Model (clock-anchored, drift-free):**
  - `block: TimeBlock`
  - `plannedDurationSeconds: Int` (initial value: remaining seconds until `block.endAt` if live now and >= 5 min remaining, else `block.durationMinutes() * 60`, with a floor of `25 * 60` if block duration is 0).
  - `extraAddedSeconds: Int` (incremented by `+15 min` button).
  - `accumulatedElapsedSeconds: Long` + `runningSinceEpochMs: Long?` + `isRunning: Boolean`.
  - Ticker (`LaunchedEffect(isRunning)`) refreshes display every `500ms` computing `elapsed = accumulated + (now - runningSince)` from `Clock.System.now()` so backgrounding never loses time.
- **Visual Layout:**
  - Subtle atmospheric top wash tinted with the block's `BlockKind` accent color.
  - Top bar: Category pill (`Foco · Tarefa`) on left + circular `✕` close button on right.
  - **Circular Countdown Dial (`268.dp` custom `Canvas`):**
    - 60 crisp radial dial ticks around the perimeter (subtle `outline` color, brighter for elapsed portion).
    - Thick rounded progress arc (`10.dp` stroke) showing progress through the planned session (switches to warm `tertiary` pulse if in overtime).
    - Center: Large tabular monospace countdown (`01:12:45`, or `+04:18` in overtime) + tiny status caption (`Em foco` / `Pausado` / `Tempo extra`).
  - **Block Context:** Title (`titleLarge` bold, centered, max 2 lines) + scheduled time window (`14:00 – 16:00`).
  - **2 Tabular Readouts Row:** `Decorrido` (e.g. `00:47:15`) | `Meta` (e.g. `02:00:00`).
  - **Tactile Glass Control Pill (bottom):**
    - Left circular button: **`+15m`** (extends target timer by 15 minutes).
    - Center hero circular button (`68.dp`, `pillActiveBg`): **`Pausar`** / **`Retomar`** icon.
    - Right circular button: **`Concluir`** (check icon, tinted success/primary).
  - **Completion & Exit Behavior:**
    - Tapping **Concluir**: calculates `elapsedMinutes = max(1, (elapsedSeconds / 60).toInt())`.
      - If `block.kind == TASK && block.refId != null` and the linked task has `remainingMinutes > elapsedMinutes`, reveals an inline 2-action confirmation bar: **`Registrar ${elapsedMinutes}min`** (completes block + subtracts elapsed minutes from task without deleting future chunks) vs **`Concluir tarefa inteira`** (completes block + marks entire task `DONE`).
      - Otherwise (single-chunk/final-chunk task or non-task block), completes immediately in 1 tap: always calls `setBlockStatus(block.id, COMPLETED)` first, then `reportTaskProgress(taskId, addActualMinutes = elapsedMinutes, markDone = true)` for tasks, and dismisses Focus Mode.
    - Tapping **`✕` Close**: if `elapsedSeconds >= 60` on a `TASK` block with `refId != null`, shows a quick inline confirmation bar (`"Salvar ${elapsedMin}min de progresso antes de sair?"` with `Descartar` / `Salvar progresso`, calling `reportTaskProgress(taskId, addActualMinutes = elapsedMin, markDone = false)` without completing the block) so partial work is never accidentally lost; otherwise closes immediately.

### 7.5 Quick-Add Bottom Sheet (`+` Button)
`ModalBottomSheet` with a clean 3-option segmented pill (`Tarefa` | `Agente` | `Mais`):
- **`Tarefa` (default):**
  - Horizontal project selector chips (pre-selects highest-priority active project; if no projects exist, prompts to switch to `Mais → Novo projeto`).
  - Title text field (auto-focused optional / ready to type).
  - Quick duration pills (`30m`, `1h`, `1h30`, `2h`, `3h`) + custom minutes field.
  - Primary CTA: **`Agendar tarefa`** (calls `store.createTask`, which creates and auto-reschedules).
- **`Agente`:**
  - Quick prompt input + 3 tappable starter chips (`"Marcar evento fixo..."`, `"Atrasei 1h..."`, `"Posso faltar alguma aula?"`).
  - Primary CTA: **`Enviar ao agente`** (calls `store.sendChat` and switches to `Agente` tab to follow the reply).
- **`Mais`:**
  - Clean quick-actions list:
    - Direct tile (when a current/next non-sleep Hero block exists): **Iniciar foco agora** (launches `FocusSessionScreen` on that block).
    - Inline **Novo projeto** (name + P1..P5 connected priority selector).
    - Inline **Novo hábito** (name + minutes + vezes/semana).
    - Direct tile: **Importar grade em PDF** (triggers `onRequestPdfPick(null)`).

### 7.6 `Planos` (Projetos, Hábitos & Aulas)
- Header `"Planos"` + clean custom **3-segment pill tab bar** (`Projetos` | `Hábitos` | `Aulas`) replacing `PrimaryTabRow`.
- **`Projetos` Tab:**
  - Top **Projects Overview Bento Card**: Active projects count, overall weighted completion %, total remaining hours across all active tasks, and a compact segmented overview bar.
  - **Upgraded Project Cards**:
    - Header: Project name, optional description, `"Quebrar com IA"` tonal pill.
    - **Segmented Pill Progress Bar** + `%` + `X/Y tarefas` + `Zh restantes`.
    - `ConnectedPrioritySelector` (P1..P5).
    - Task list with **tactile circular checkboxes**, remaining duration in mono, `+1h` quick delay pill, and inline `"Adicionar tarefa"` form.
  - Supports receiving `focusedProjectId: String?` when navigated from `Hoje` so the list auto-scrolls to that project and briefly highlights it.
- **`Hábitos` Tab:**
  - Clean bento cards for each recurring habit with weekly frequency dots (`HabitFrequencyDots`), duration, target/week, allowed time window pills, and inline `"Novo hábito"` creation card.
- **`Aulas` Tab:**
  - Clean PDF upload card + pending Sunday-first editable timetable review card + upgraded Course Absence Budget cards with visual gauge and safe-skips badge.

### 7.7 `Agente` & `Ajustes`
- **`Agente` (`AgentChatScreen`):**
  - Header with title `"Agente"` + subtle sync subtitle (`WhatsApp · Desktop · Celular`) + circular PDF upload icon button.
  - Tactile chat bubbles: user bubbles in crisp primary tint, assistant bubbles in tactile raised card surface; compact mono metadata (`WhatsApp · 14:22`).
  - Quick prompt pills (horizontal scroll): `Desfazer`, `Replanejar`, `Resumo da semana`, `Atrasei 1h`, `Academia`.
  - Recessed pill composer + circular send button; when keyboard opens, floating dock hides so composer sits flush with `imePadding()`.
- **`Ajustes` (`SettingsScreen`):**
  - Header with circular back button (`←`) + `"Ajustes"`.
  - Tactile cards for:
    - **Servidor doméstico** (URL, Bearer Token with show/hide, status pill, `"Salvar e testar conexão"`).
    - **Aparência e agenda** (Theme selector pills `Escuro` | `Claro` instead of bare switch + `"Ocultar blocos de sono"` switch).

---

## 8. Shared Logic & Testable Helpers (`mobile-kmp/shared`)

To keep UI screens thin, testable, and easy to port to Desktop in Phase 2, add pure Kotlin domain-UI helpers in `mobile-kmp/shared`:
1. **`DashboardMetrics.kt`:**
   - `ProjectProgressSummary` (`project`, `totalTasks`, `completedTasks`, `remainingTasks`, `estimatedMinutes`, `completedMinutes`, `remainingMinutes`, `progressFraction`).
   - `TodaySummary` (`completedBlocks`, `totalBlocks`, `plannedMinutes`, `completionFraction`).
   - `HabitWeekProgress` (`habit`, `completedCount`, `scheduledCount`, `targetPerWeek`).
   - `computeProjectProgress(project, tasks)`, `computeTodaySummary(blocks, date, includeSleep)`, and `computeHabitWeekProgress(habit, blocks, weekDates)` (using Sunday-first `sundayWeekDates` and distinguishing `COMPLETED` vs `PLANNED`/`IN_PROGRESS`).
2. **`WeekGridLayout.kt`:**
   - `PositionedBlock` (`block`, `startMinuteOfDay`, `endMinuteOfDay`, `columnIndex`, `columnCount`).
   - `computeGridHourBounds(blocks, defaultStart = 7, defaultEnd = 22)` & `layoutOverlappingBlocks(blocks)`.
3. **`FocusTimerMath.kt`:**
   - Pure elapsed / remaining / overtime / progress fraction calculations given `plannedSeconds`, `extraSeconds`, `elapsedSeconds`.
4. **`RoutineStore` Focus & Block-Session Actions:**
   - `completeBlockSession(block: TimeBlock, elapsedMinutes: Int = block.durationMinutes(), completeWholeTask: Boolean? = null)`: calls `client.setBlockStatus(block.id, BlockStatus.COMPLETED)` **first** (so the completed block is preserved in `Hoje` metrics and timeline), and if `block.kind == TASK && block.refId != null`, calls `client.reportTaskProgress(taskId, addActualMinutes = elapsedMinutes.coerceAtLeast(1), markDone = resolvedMarkDone)` where `resolvedMarkDone = completeWholeTask ?: (linkedTask.remainingMinutes <= elapsedMinutes)`. Refreshes overview and shows `BannerFeedback(showUndo = true)`.
   - `saveTaskPartialFocus(taskId: String, elapsedMinutes: Int)`: calls `client.reportTaskProgress(taskId, addActualMinutes = elapsedMinutes.coerceAtLeast(1), markDone = false)` without marking the block completed, then refreshes overview.

All 3 pure helper modules will be covered by unit tests in `mobile-kmp/shared/src/commonTest/`.

---

## 9. Decisions Made & What's Left to the Builder

### Decided Here
- **Order:** Mobile (`mobile-kmp`) first (Phase 1); Desktop (`routine-desktop`) second (Phase 2) using the same visual tokens.
- **Default Theme:** Dark mode remains default, with full Light mode parity and dynamic Android system bar contrast.
- **Navigation:** 4-tab floating pill dock (`Hoje`, `Semana`, `Planos`, `Agente`) + detached `+` circular button; `Ajustes` moves to top-right icon button on `Hoje`.
- **Week View Default:** Visual proportional hour-grid by default with a 1-tap `Grade | Lista` toggle.
- **Focus Mode Integration:** Strictly backed by an existing `TimeBlock` in v1 (launched from Hero Focus Card, Block Detail Sheet, or Quick-Add `Mais` shortcut when an active/next block exists); wall-clock anchored without OS foreground service.
- **Multi-chunk Task Completion (Builder-review call):** Always marks the `TimeBlock` as `COMPLETED` first before logging task progress so finished blocks stay checked in `Hoje`. For tasks larger than one block (`remainingMinutes > elapsed`), Focus Mode asks inline (`Registrar Xmin` vs `Concluir tarefa inteira`), and a direct checkbox tap logs that block's duration without wiping future chunks; Block Detail Sheet exposes both actions.
- **Weekly Habit Progress (Builder-review call):** Computed over the Sunday–Saturday week (`sundayWeekDates`) to match `Semana`, displaying 3-state dots (filled = `COMPLETED`, hollow ring = `PLANNED`/`IN_PROGRESS`, muted = remaining) and `completed / target` headline count so scheduled-but-uncompleted workouts aren't misreported as done.

### Left to the Builder
- Exact spring tuning (`ExpressiveSprings`) and micro-transition timings (keep snappy: 150–250ms effects, expressive spatial springs for pills/sheets).
- Vector path definitions for new custom icons in `RoutineIcons.kt` (`Play`, `Pause`, `Timer`, `Grid`, `List`, `Back`, `More`, `Sun`, `Moon`).
- Fine-grained spacing/padding adjustments during compilation and visual verification.
