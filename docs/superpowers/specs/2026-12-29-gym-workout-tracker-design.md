# Gym Workout Tracker — PDF Program Import, Guided Execution & Load Progression

**Date:** 2026-12-29
**Scope:** Backend (`crates/routine-core`, `crates/routine-server`) + Mobile KMP (`mobile-kmp`). Desktop (`crates/routine-desktop`) is out of scope for UI, kept compiling cleanly.

---

## 1. Intent & Why

Pedro follows a structured 12-week gym workout program delivered as a *Time Híbrido* PDF (3 stages: Base, Consolidação, Alvo; 3 workouts/week: A, B, C), while currently logging sets in a separate gym app (Hevy-style screen). This creates three daily problems:

1. **Constant app switching:** Every week reps change (e.g., 4×15 → 4×12 → 4×10 → 4×8) and every 4 weeks exercises and training methods (`BI-SET`, `DROP-SET`, `6 PESADAS 12 LEVES`, `PIRÂMIDE`) change. Keeping routines synced in another app is tedious, so he ends up bouncing between the PDF and the workout logger mid-session.
2. **Load memory & progression visibility:** He likes seeing his previous load ("Anterior") on each exercise so he remembers what weight to use, and wants to visualize how his strength/load is progressing over time.
3. **Motivation & mid-workout consistency:** He almost never feels motivated beforehand (going when a slight spark appears) and tends to skip exercises mid-workout to leave early. Removing pre-workout friction and replacing an endless scrollable wall with a guided block-by-block flow directly targets both blockers.

---

## 2. Goals, Non-Goals, and Anti-Goals

### Goals
1. **One-step deterministic Time Híbrido PDF import** (Musculação only): parse all 12 weeks × Treinos A/B/C in pure Rust (`lopdf`), extracting stage, week, workout code, muscle-group title, ordered blocks, methods, exercise prescriptions, and clickable YouTube tutorial URLs from PDF `/Link` annotations.
2. **Zero-friction start anytime (no fixed gym time required):** Compact **"Próximo Treino"** card on `TodayScreen` showing the next queued workout (`Semana X · Treino A — Peito, Ombro e Bíceps`) with a 1-tap `Começar` button, plus direct launch from any linked `Academia` habit block.
3. **Guided Block-by-Block Active Workout Screen (`WorkoutSessionScreen`):**
   - Full-screen immersive flow matching the existing "Airy Tactile Bento" mobile design system (Dark default + Light parity).
   - Focuses on one block at a time (`Bloco 3 de 7`) with a segmented completion bar, method badge, 1-tap YouTube video button, Hevy-style per-set logging (`Série | Anterior | kg | Reps | ✓`) pre-filled with previous values, optional configurable rest countdown timer, and quick access to the full workout map.
   - Anti-skip mechanics: **"Fazer depois"** moves a block to the end of the session queue (for occupied equipment without guilt); **"Pular bloco"** requires an explicit conscious confirmation and shows honest completion (`5/7 · Parcial` vs. `7/7 · 100% Completo`).
4. **Load progression & consistency hub (`Planos → Treinos`):**
   - Weekly consistency metrics (workouts done this week vs. target, 100%-completion streak, 30-day completion rate).
   - Program browser across Weeks 1–12 with manual cursor/workout jump.
   - Per-exercise load progression chart (Compose Canvas line chart, zero extra chart dependencies) + historical session logs, unified across weeks and stages via normalized `canonical_key`.
   - Recent workout session history with completion badges and PR highlights.
5. **Routine, Habit & WhatsApp integration:**
   - Completing a workout automatically completes today's linked `RecurringHabit` block (or creates an ad-hoc completed `Habit` `TimeBlock` if Pedro trained spontaneously outside a scheduled slot) so the scheduler counts it toward his weekly goal.
   - WhatsApp morning briefing and upcoming gym reminders surface the next queued workout and suppress redundant gym reminders on days he already trained.
   - Agent read-only tools allow asking via chat/WhatsApp about the next workout or last weight on an exercise.

### Non-Goals
- **No running workouts** from the PDF (`3KM` / heart-rate zone pages are ignored).
- **No PDF rest-interval extraction** (`Intervalo:` pills in the PDF are graphic-only; explicitly excluded by the user).
- **No Desktop UI** (`crates/routine-desktop` remains unchanged except maintaining workspace compilation).
- **No LLM-based generic PDF parser** in v1 (deterministic parser tailored to the Time Híbrido layout; if a future PDF has a different format, that will be a separate enhancement).
- **No offline-first local SQLite sync engine on mobile** (consistent with the rest of `mobile-kmp`, which talks directly to the home server over Tailscale/LAN; active sessions persist every set/block update immediately to the server and resume cleanly on app reopen).
- **No social features, calorie tracking, or smartwatch integration.**

### Anti-Goals
- Letting the user tap "Concluir" halfway through a workout and showing a generic celebration that hides skipped exercises.
- Guilt-tripping copy, aggressive nagging notifications, or punitive streak messaging when motivation is already low.
- Blocking workout start when no `Academia` `TimeBlock` is scheduled at the current hour.
- Forcing manual re-entry of weights every session when a previous set exists.
- Committing personal PDF files (which contain CPF, email, and phone number) to git.

---

## 3. Constraints

- **Backend stack:** Rust 2024 edition (`routine-core`, `routine-server`), Axum 0.8, SQLx 0.8 (SQLite WAL), Tokio, single-binary Docker runtime (`debian:bookworm-slim` — no external PDF CLI binaries like `pdftotext`).
- **PDF file size:** Real *Time Híbrido* PDFs are ~38 MB (69 pages with heavy promotional/image pages). The workout PDF upload route MUST use a route-scoped Axum `DefaultBodyLimit` of **64 MB** (keeping default limits intact on all other routes) and avoid loading unnecessary image streams into memory when parsing text/annotations.
- **Mobile stack:** Kotlin Multiplatform (`mobile-kmp/shared`, `mobile-kmp/composeApp`, `mobile-kmp/androidApp`), Compose Multiplatform `1.10.3`, Material3, `kotlinx-datetime`, Ktor client. Must compile cleanly for Android (`minSdk 26`, `compileSdk 36`) and stay `commonMain`-compatible for iOS.
- **UI consistency:** Reuse existing "Airy Tactile Bento" tokens (`RoutineTheme`, `tactileCard`, `SegmentedPillTabs`, `SegmentedProgressBar`, `ExpressiveActionButton`, `Plus Jakarta Sans` + `JetBrains Mono` tabular numerals). All user-facing text in natural Brazilian Portuguese (PT-BR).
- **Zero breaking changes to Desktop:** Keep `ScheduleOverview` backward-compatible so `crates/routine-desktop` continues building and running without new UI work.

---

## 4. Approaches Considered

| Approach | Summary | Trade-offs |
|---|---|---|
| **Approach A — Integrated Workout Hub + Guided Block-by-Block Session** *(Chosen)* | Compact "Próximo Treino" card on `TodayScreen`, `Treinos` sub-tab in `Planos` (program browser + load progression charts + consistency), full-screen block-by-block `WorkoutSessionScreen` with "Fazer depois" / conscious "Pular", pure-Rust deterministic PDF parser, flexible habit + WhatsApp integration. | Slightly more UI surface (guided focus screen + progression hub), but directly solves all three core needs: zero friction on low motivation, psychological barrier against quitting early, and clear visual load progression. |
| **Approach B — Same Hub + Hevy-Style Scrollable List** | Same backend, PDF parser, and `Planos → Treinos` hub, but active session renders all 7–8 blocks in one continuous vertical scroll with a top completion counter. | Minimal adaptation curve from Hevy and trivial out-of-order jumping, but preserves the "long wall of exercises" feeling that encourages tapping Finish early and abandoning the final blocks. |
| **Approach C — Ultra-Lean Focus-Only Flow** | Only PDF import + 1-tap guided session from `TodayScreen` with "Anterior" column; no progression charts or dedicated history hub (history only queryable via Agent). | Smallest engineering scope, but fails the user's explicit desire to visually track weight progression over time. |

**Decision:** Pedro selected **Approach A**.

---

## 5. Architecture & Domain Design

### 5.1 Database Schema (`crates/routine-server/migrations/0003_workouts.sql`)

```sql
CREATE TABLE IF NOT EXISTS workout_programs (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    source_filename TEXT NOT NULL DEFAULT '',
    total_weeks INTEGER NOT NULL DEFAULT 1,
    linked_habit_id TEXT NULL REFERENCES recurring_habits(id) ON DELETE SET NULL,
    current_template_order INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'draft', -- 'draft' | 'active' | 'archived'
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS workout_templates (
    id TEXT PRIMARY KEY NOT NULL,
    program_id TEXT NOT NULL REFERENCES workout_programs(id) ON DELETE CASCADE,
    week_number INTEGER NOT NULL,
    stage_label TEXT NOT NULL DEFAULT '',
    code TEXT NOT NULL,          -- 'A', 'B', 'C'
    title TEXT NOT NULL,         -- e.g. 'PEITO, OMBRO E BÍCEPS'
    order_index INTEGER NOT NULL -- 0-based sequential index across entire program
);
CREATE INDEX IF NOT EXISTS idx_workout_templates_program_order
    ON workout_templates(program_id, order_index);

CREATE TABLE IF NOT EXISTS workout_blocks (
    id TEXT PRIMARY KEY NOT NULL,
    template_id TEXT NOT NULL REFERENCES workout_templates(id) ON DELETE CASCADE,
    block_number INTEGER NOT NULL,
    method TEXT NOT NULL,        -- 'warmup' | 'rep_target' | 'bi_set' | 'drop_set' | 'heavy_light' | 'pyramid' | 'abdominal'
    method_label TEXT NOT NULL,  -- Raw PT-BR label, e.g. '6 PESADAS 12 LEVES'
    order_index INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS workout_block_exercises (
    id TEXT PRIMARY KEY NOT NULL,
    block_id TEXT NOT NULL REFERENCES workout_blocks(id) ON DELETE CASCADE,
    order_index INTEGER NOT NULL,
    display_name TEXT NOT NULL,
    canonical_key TEXT NOT NULL,
    target_sets INTEGER NULL,
    target_reps_text TEXT NOT NULL DEFAULT '',
    prescription_raw TEXT NOT NULL DEFAULT '',
    is_weighted INTEGER NOT NULL DEFAULT 1,
    video_url TEXT NULL
);

CREATE TABLE IF NOT EXISTS workout_sessions (
    id TEXT PRIMARY KEY NOT NULL,
    program_id TEXT NULL REFERENCES workout_programs(id) ON DELETE SET NULL,
    template_id TEXT NULL REFERENCES workout_templates(id) ON DELETE SET NULL,
    title TEXT NOT NULL,
    week_number INTEGER NULL,
    workout_code TEXT NULL,
    status TEXT NOT NULL DEFAULT 'in_progress', -- 'in_progress' | 'completed' | 'abandoned'
    started_at TEXT NOT NULL,
    finished_at TEXT NULL,
    total_blocks INTEGER NOT NULL DEFAULT 0,
    completed_blocks INTEGER NOT NULL DEFAULT 0,
    skipped_blocks INTEGER NOT NULL DEFAULT 0,
    total_volume_kg REAL NOT NULL DEFAULT 0.0,
    pr_count INTEGER NOT NULL DEFAULT 0,
    linked_time_block_id TEXT NULL REFERENCES time_blocks(id) ON DELETE SET NULL,
    linked_time_block_created INTEGER NOT NULL DEFAULT 0, -- 1 if inserted ad-hoc on finish
    notes TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS idx_workout_sessions_status_started
    ON workout_sessions(status, started_at DESC);

CREATE TABLE IF NOT EXISTS workout_session_blocks (
    id TEXT PRIMARY KEY NOT NULL,
    session_id TEXT NOT NULL REFERENCES workout_sessions(id) ON DELETE CASCADE,
    template_block_id TEXT NULL REFERENCES workout_blocks(id) ON DELETE SET NULL,
    block_number INTEGER NOT NULL,
    method TEXT NOT NULL,
    method_label TEXT NOT NULL,
    queue_position INTEGER NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending', -- 'pending' | 'completed' | 'skipped'
    skip_reason TEXT NULL,
    completed_at TEXT NULL
);
CREATE INDEX IF NOT EXISTS idx_workout_session_blocks_session_queue
    ON workout_session_blocks(session_id, queue_position);

CREATE TABLE IF NOT EXISTS workout_session_exercises (
    id TEXT PRIMARY KEY NOT NULL,
    session_block_id TEXT NOT NULL REFERENCES workout_session_blocks(id) ON DELETE CASCADE,
    order_index INTEGER NOT NULL,
    display_name TEXT NOT NULL,
    canonical_key TEXT NOT NULL,
    target_sets INTEGER NULL,
    target_reps_text TEXT NOT NULL DEFAULT '',
    prescription_raw TEXT NOT NULL DEFAULT '',
    is_weighted INTEGER NOT NULL DEFAULT 1,
    video_url TEXT NULL
);

CREATE TABLE IF NOT EXISTS workout_set_logs (
    id TEXT PRIMARY KEY NOT NULL,
    session_id TEXT NOT NULL REFERENCES workout_sessions(id) ON DELETE CASCADE,
    session_block_id TEXT NOT NULL REFERENCES workout_session_blocks(id) ON DELETE CASCADE,
    session_exercise_id TEXT NOT NULL REFERENCES workout_session_exercises(id) ON DELETE CASCADE,
    exercise_canonical_key TEXT NOT NULL,
    exercise_display_name TEXT NOT NULL,
    set_number INTEGER NOT NULL,
    weight_kg REAL NULL,
    reps INTEGER NULL,
    note TEXT NOT NULL DEFAULT '',
    completed INTEGER NOT NULL DEFAULT 0,
    is_pr INTEGER NOT NULL DEFAULT 0,
    logged_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_workout_set_logs_unique_set
    ON workout_set_logs(session_exercise_id, set_number);
CREATE INDEX IF NOT EXISTS idx_workout_set_logs_history
    ON workout_set_logs(exercise_canonical_key, completed, logged_at DESC);
```

**Design call (snapshot isolation):** `workout_session_exercises` snapshots the exercises when a session starts so archiving/re-importing a program later never corrupts historical session details or set logs.

### 5.2 Pure-Rust Time Híbrido PDF Parser (`crates/routine-server/src/workouts/pdf_parser.rs`)

**Library choice (builder call, recommended):** `lopdf` in `crates/routine-server/Cargo.toml` (pure Rust, reads PDF objects, page content streams, font `/ToUnicode` CMaps, and `/Annots` link rectangles with zero native binaries).

**Real PDF structure findings (verified against Pedro's 69-page Time Híbrido PDF):**
- Workout pages contain `MUSCULAÇÃO`, `SEMANA <N>`, and `TREINO <LETTER>` (36 pages across 12 weeks × A/B/C). All other pages (cover, evaluation, HR/RM calculators, `3KM` running pages, Rituals promo pages) are ignored.
- **Spatial layout matters:**
  - On Treino A, `BLOCO 03` (left column) and `BLOCO 04` (right column) sit **side-by-side** on the same vertical band.
  - On Treino B, `BLOCO 01 - AQUECIMENTO` contains **two side-by-side items** (`FLEXIBILIDADE E MOBILIDADE INFERIORES` wrapped onto 2 lines on the left, and `4 X 15 AGACHAMENTO C/ PESO DO CORPO` on the right), each with its own YouTube link annotation.
  - Therefore, extraction MUST track `(x, y)` coordinates of text runs (from `Tm` / `Td` / `TD` / `T*` PDF text state operators) and match text lines + `/Link` `/Rect` YouTube URLs to blocks by **vertical band + horizontal column** (never flat stream order).
- **Method classification:**
  - `AQUECIMENTO` → `warmup`
  - `META DE REPETIÇÕES` / `META DE REPETIÇÃO` → `rep_target`
  - `BI-SET` → `bi_set`
  - `DROP-SET` / `DROPSET` → `drop_set`
  - `6 PESADAS 12 LEVES` → `heavy_light`
  - `PIRÂMIDE` → `pyramid`
  - `ABDOMINAL` → `abdominal`
- **Prescription parsing rules (covering every pattern found in Weeks 1–12):**
  - `^(\d+)\s*[xX]\s*6\s+PESADAS\s+12\s+LEVES\s+(.+)$` → `sets = $1`, `reps_text = "6 pesadas + 12 leves"`, `name = $2`
  - `^(\d+)\s*[xX]\s*(\d+)\s+(\d+\s+DROPS)\s+(.+)$` → `sets = $1`, `reps_text = "$2 ($3)"`, `name = $4`
  - `^(\d+)\s*[xX]\s*(\d+)\s+(.+)$` → `sets = $1`, `reps_text = "$2"`, `name = $3`
  - `^(\d+)\s*[xX]\s+(.+)$` → `sets = $1`, `reps_text = ""` (handles `4 X PULLDOWN` and `2X SEQUÊNCIA TABATA`)
  - No `N x` prefix (e.g., `AQUECIMENTO/MOBILIDADE...`, `FLEXIBILIDADE E MOBILIDADE...`) → `sets = 1`, `reps_text = "Mobilidade"`, `is_weighted = false`.
  - **`BI-SET` splitting:** split exercise name on `+` (tolerating missing space before `+`, e.g., `LEG PRESS HORIZONTAL+ PASSADA`) into 2 `workout_block_exercises` rows inside the same block, sharing `target_sets` and `video_url` (or assigning distinct URLs if multiple link annotations exist in that block's zone). If a split exercise ends with a time suffix like `1MIN` (e.g., `CADEIRA CHINESA 1MIN`), strip `1MIN` into `target_reps_text = "1 min"` and set `is_weighted = false`.
  - **Non-weighted heuristics (`is_weighted = false`):** `warmup` mobility items, `PESO DO CORPO`, `FLEXÃO`, `TABATA`, timed holds (`1MIN`), `ABDOMINAL` blocks without equipment. (Users can still optionally enter weight on any exercise in the UI if they add load later, e.g., weighted pushups.)
- **Canonical key normalization (`canonical_key`):**
  - Uppercase → lowercase, fold Portuguese diacritics (`á/à/ã/â→a`, `é/ê→e`, `í→i`, `ó/õ/ô→o`, `ú→u`, `ç→c`), collapse whitespace/punctuation, normalize `c/` → `com`, strip trailing time qualifiers, and apply a small deterministic alias table for known PDF spelling variations (`peckdeck` → `peck_deck`, `puxada_alta_polia` → `puxada_alta`, `elevacao_frontal` matching typo `elevacão`).
  - Result: load history and "Anterior" lookup automatically follow the same exercise across Weeks 1–12 and across future imported Time Híbrido PDFs.
- **Draft-then-activate upload flow (avoids uploading 37 MB twice):**
  - `POST /api/v1/workouts/import-pdf` parses and saves the program with `status = 'draft'` and returns a preview summary (weeks count, templates count, blocks/exercises count, YouTube links matched count, warnings).
  - User inspects the summary card in mobile and taps **`Ativar Ficha`** (optionally picking starting week, e.g., Semana 1 or Semana 5 if starting mid-program, and linked `Academia` habit) → calls `POST /api/v1/workouts/programs/{id}/activate`.
  - Canceling calls `DELETE /api/v1/workouts/programs/{id}`.

### 5.3 Load Memory ("Anterior"), PR Detection & Consistency Rules

- **Compound methods (`6 PESADAS 12 LEVES`, `DROP-SET`):** Each prescribed set logs **one primary/starting weight (`weight_kg`) and `reps`** per row (`workout_set_logs`), with the optional `note` field available for light/drop weights. This keeps 1-hand gym logging fast and keeps load progression charts continuous when an exercise changes method across stages (e.g., `Cadeira Extensora` moving from `4×15 4 DROPS` in Stage 1 to `4×10 META DE REPETIÇÕES` in Stage 3).
- **Block completion gate (`Próximo bloco →`):**
  - Completing a block (`PATCH /sessions/{id}/blocks/{block_id}` with `action: "complete"`) requires **at least 1 checked set** across the block's exercises (for non-weighted blocks like `AQUECIMENTO`/`TABATA`, checking the single checklist item counts as 1 completed set).
  - Unchecked sets are **never auto-checked** on advance, preventing phantom loads or fake PRs.
  - If a weighted block has ≥1 checked set but fewer than `target_sets` checked (e.g., 2 of 4), the UI opens a lightweight inline confirmation (*"Você marcou 2 de 4 séries — continuar ou fechar o bloco assim?"*) with `Continuar séries` / `Fechar com 2 séries`. With 0 checked sets, the user must check at least 1 set, tap `Fazer depois`, or explicitly `Pular`.
- **"Anterior" lookup:** For each `exercise_canonical_key` in a session, query the most recent **`completed`** session (strictly earlier than the current session) containing at least one `completed = 1` set for that `canonical_key`. Return its ordered set list (`set_number`, `weight_kg`, `reps`) so Set 1 shows previous Set 1, Set 2 shows previous Set 2, etc.
- **PR detection (`is_pr`):** On a weighted completed set (`weight_kg > 0` and `reps > 0`), mark `is_pr = true` if there is prior completed history for that `canonical_key` AND either:
  - `weight_kg` exceeds the all-time max `weight_kg` from prior completed sessions, OR
  - `weight_kg` equals the all-time max `weight_kg` with strictly more `reps`.
  *(First-ever logged session for an exercise establishes the baseline without false PR spam.)*
- **Post-finish editing & deletion (designer call):** Completed sessions remain editable and deletable from `Histórico Recente` so a weight typo (e.g. `500 kg` instead of `50 kg`) never permanently breaks the progression chart scale or blocks future PRs. Editing a completed session's set or deleting a completed session recomputes `total_volume_kg`, `pr_count`, and chronological `is_pr` flags across completed sessions for the affected `canonical_key`(s). Deleting a completed session also cleans up its linked habit block: if `linked_time_block_created = 1`, delete that ad-hoc `TimeBlock`; otherwise revert the pre-existing `TimeBlock` back to `planned`.
- **Load progression chart metric:** Per-session point for an exercise plots **Max Weight (kg)** as the primary line, with **Volume total (kg)** and **1RM estimado (Epley: `w × (1 + reps/30)`)** available as a pill toggle on the exercise detail sheet.
- **Program queue progression:**
  - Finishing a session with `status = 'completed'` advances `workout_programs.current_template_order` to `(finished_template.order_index + 1) % total_templates` (only when finishing the current or a later template, or simply setting cursor to the next template after the one finished — **designer call:** always advance cursor to `finished_template.order_index + 1` clamped/wrapped so doing Treino A queues Treino B next, and doing Semana 1 Treino C queues Semana 2 Treino A next; manual cursor override is always 1 tap away).
  - Discarding/abandoning a session (`status = 'abandoned'`) does **not** advance the cursor.
- **Completion score & anti-skip consistency metrics:**
  - `is_full_completion`: `completed_blocks == total_blocks` and `skipped_blocks == 0` (excluding nothing — warm-up & abs are blocks too, because skipping the final abs/accessories is explicitly the target behavior!).
  - **`full_completion_streak`**: count of consecutive most-recent `completed` sessions where `skipped_blocks == 0 && completed_blocks == total_blocks`.
  - **`workouts_this_week`**: count of `completed` sessions in the current Sunday-first local week (matching the app's Sunday-first calendar rule).
  - **`completion_rate_30d`**: `sum(completed_blocks) / sum(total_blocks)` across `completed` sessions in the last 30 days.

### 5.4 Habit, Scheduler & WhatsApp Integration

- **Auto-linking habit (flexible schedule):** When activating a program, if `linked_habit_id` is not explicitly provided, default-suggest (or auto-link if confirmed) any active `RecurringHabit` whose name contains `academia`, `treino`, or `muscul` (case-insensitive). Users can change or unlink this anytime in `Planos → Treinos`.
- **On workout finish (`status = 'completed'`):**
  - If `linked_habit_id` is set:
    1. Search `time_blocks` for today (in `local_tz_offset_minutes`) where `kind = 'habit'` and `ref_id = linked_habit_id` and `status IN ('planned', 'in_progress')`.
    2. If found: update that `TimeBlock` to `status = 'completed'`, store its ID in `workout_sessions.linked_time_block_id` with `linked_time_block_created = 0`, and emit `SseEvent::ScheduleUpdated`.
    3. If **no** block was scheduled for today (spontaneous workout — no fixed time!):
       - Insert a locked `TimeBlock` (`kind = 'habit'`, `ref_id = linked_habit_id`, `title = habit.name`, `start_at = session.started_at`, `end_at = session.finished_at`, `is_locked = true`, `status = 'completed'`), store its ID in `linked_time_block_id` with `linked_time_block_created = 1`.
       - **Surgical weekly quota reconciliation (designer call):** Count `completed` + future `planned` unlocked `TimeBlock`s for `linked_habit_id` in the current **Sunday-first local week**. While that count exceeds `habit.target_per_week`, surgically delete the latest future unlocked `planned` block for that habit in the same week — **without** running a full `RoutineService::reschedule()` so unrelated tasks and class-skip proposals are never disturbed.
       - Emit `SseEvent::ScheduleUpdated`.
    4. Result: the weekly habit progress dots (`HabitWeekProgress`) and WhatsApp reminders automatically reflect the spontaneous workout without ever requiring Pedro to schedule a fixed time beforehand or reshuffling unrelated tasks.
- **WhatsApp daemon (`crates/routine-server/src/daemon/mod.rs`):**
  - **Morning briefing:** If there is an active workout program and `workouts_this_week < weekly_target`, append one light, zero-pressure line:
    `🏋️ Na fila da academia: Semana {w} · Treino {code} ({title})`
  - **Upcoming block reminder:** If the upcoming block matches `linked_habit_id`:
    - If `trained_today == true`, suppress the reminder (avoid nagging after he already went).
    - Otherwise enrich the reminder with the queued workout title (`Semana {w} · Treino {code} — {title}`).
- **Personal Agent (`crates/routine-server/src/agent/mod.rs`):**
  - Add 2 read-only tools:
    - `get_workout_status`: returns active program name, next workout (week, code, title, exercises + previous weights), active session if any, and weekly consistency summary.
    - `get_exercise_history(exercise_query)`: fuzzy-matches `canonical_key` / `display_name` and returns recent sessions + max weight progression.

### 5.5 Backend HTTP API (`/api/v1/workouts/...`)

All routes sit behind the existing `bearer_auth` middleware.

| Method & Path | Purpose |
|---|---|
| `GET /api/v1/workouts/dashboard` | Full mobile snapshot: `active_program`, `draft_program`, `next_workout` (with `previous_sets`), `active_session`, `templates`, `recent_sessions`, `consistency`, `tracked_exercises`. |
| `POST /api/v1/workouts/import-pdf` | Multipart `file` (64 MB body limit). Parses Time Híbrido PDF, creates `draft` program, returns `WorkoutProgramPreview`. |
| `POST /api/v1/workouts/programs/{id}/activate` | Body: `{ start_template_order?: u32, linked_habit_id?: Uuid }`. Activates draft (archiving previous active program). |
| `PATCH /api/v1/workouts/programs/{id}/settings` | Body: `{ current_template_order?: u32, linked_habit_id?: Option<Uuid> }`. Updates cursor or linked habit. |
| `DELETE /api/v1/workouts/programs/{id}` | Deletes a program (session history & set logs preserved via `ON DELETE SET NULL`). |
| `GET /api/v1/workouts/exercises/{canonical_key}/history` | Returns time-series progression points (`session_date`, `max_weight_kg`, `estimated_1rm_kg`, `total_volume_kg`, `sets[]`) and PR summary. |
| `POST /api/v1/workouts/sessions` | Body: `{ template_id: Uuid, force_new?: bool }`. Starts a session (or returns existing `in_progress` session unless `force_new`), snapshotting blocks/exercises and attaching `"Anterior"` sets per exercise. |
| `GET /api/v1/workouts/sessions/{id}` | Returns `WorkoutSessionDetail` (live or completed session blocks in `queue_position` order, exercises, logged sets, `"Anterior"` sets). |
| `PUT /api/v1/workouts/sessions/{id}/sets` | Body: `{ session_exercise_id, set_number, weight_kg?, reps?, note?, completed }`. Upserts set log (allowed on `in_progress` and `completed` sessions), recalculates `total_volume_kg` and affected `canonical_key` `is_pr` flags, returns updated set + session summary. |
| `DELETE /api/v1/workouts/sessions/{id}/sets/{set_id}` | Removes a set row (extra or prescribed) and updates session volume / PRs. |
| `PATCH /api/v1/workouts/sessions/{id}/blocks/{block_id}` | Body: `{ action: "complete" \| "defer" \| "skip" \| "reopen", skip_reason?: String }`. `complete` requires ≥1 completed set in the block (422 otherwise); `defer` moves block to `max(queue_position) + 1`. Returns updated `WorkoutSessionDetail`. |
| `POST /api/v1/workouts/sessions/{id}/finish` | Body: `{ abandon?: bool, notes?: String }`. Finalizes session, computes final counts, advances program cursor (when not abandoned), reconciles linked habit `TimeBlock`, returns `WorkoutFinishSummary`. |
| `DELETE /api/v1/workouts/sessions/{id}` | Deletes a session (in-progress or completed), recomputes affected `canonical_key` `is_pr` flags, and reverts/removes `linked_time_block_id`. |

---

## 6. Mobile UI & Interaction Design (`mobile-kmp`)

Follows the exact "Airy Tactile Bento" visual language (`RoutineTheme.kt`), with `darkTheme = true` default and Light Mode parity.

### 6.1 Navigation & Entry Points
- **Floating Dock stays 4 tabs** (`Hoje`, `Semana`, `Planos`, `Agente`) + `+`.
- **`TodayScreen` — "Próximo Treino" Card:**
  - If `active_session != null`: shows a highlighted top banner **`Treino em andamento · Bloco X/Y`** with 1-tap **`Retomar`**.
  - Else if `active_program != null` and `next_workout != null`: shows a compact tactile card below the Hero Focus Card:
    - Subtitle: `Semana 2 · Treino A · 2/3 na semana` (or `Treino de hoje concluído ✓` badge if `trained_today == true`, still allowing starting another session).
    - Title: `Peito, Ombro e Bíceps` + `8 blocos · Sequência 100%: 4`.
    - Right/bottom primary CTA: **`Começar`** (1 tap immediately calls `POST /api/v1/workouts/sessions` and opens `WorkoutSessionScreen`).
  - If a `TimeBlock` on Today's timeline belongs to `active_program.linked_habit_id`, its focus/play action launches `WorkoutSessionScreen` directly instead of the generic `FocusSessionScreen`.
- **`Planos` Screen (`ProjectsAndCoursesScreen.kt`) — 4th Sub-Tab `Treinos`:**
  - `SegmentedPillTabs` expands cleanly from 3 to 4 tabs: `Projetos | Hábitos | Aulas | Treinos` (short labels fit comfortably in a single pill row).
  - **`Treinos` tab sections:**
    1. **Import / Draft Review Card:** If no active program, shows clean CTA **`Importar PDF do Time Híbrido`** (uses generalized `onRequestPdfPick(PdfPickTarget.WORKOUT)` on Android/iOS). If a `draft_program` exists, shows extracted summary (`12 semanas · 36 treinos · 252 blocos · vídeos do YouTube encontrados`) + week-start picker + habit link toggle + **`Ativar Ficha`** / **`Descartar`**.
    2. **Consistência Bento Row (2 columns):**
       - Card 1: `Semana` (`2/3` with dot indicators) + `Conclusão 30d` (`92%`).
       - Card 2: `Sequência 100%` (consecutive full workouts without skips) + total volume of last workout.
    3. **Programa Atual (Semanas 1–12):** Horizontal week chip selector (`Sem 1` .. `Sem 12`, auto-scrolled to `current_week`), listing `Treino A`, `Treino B`, `Treino C` cards with focus title, block count, "Próximo" pill, and 1-tap `Iniciar`.
    4. **Evolução de Carga:** Filterable list of tracked exercises (`display_name`, última carga `50 kg × 8`, recorde `PR 50 kg`, delta `+2,5 kg`). Tapping an exercise opens the **Exercise Progression Bottom Sheet**:
       - Toggle pills: `Carga máx (kg)` | `1RM est.` | `Volume (kg)`.
       - Custom Compose `Canvas` line chart with soft gradient area fill, tapped point callout, and tabular-mono axis labels.
       - Scrollable list of past sessions showing date and exact sets (`27.5×10 · 35×10 · 40×10 · 50×8`).
    5. **Histórico Recente:** Last completed sessions with date, workout title, duration, total volume, PR badge, and completion pill (`7/7 · 100%` green vs. `5/7 · 2 pulados` amber). Tapping a past session opens a **Session Detail / Edit Sheet** where Pedro can fix any set's `kg`/`reps`/`nota` or delete an accidental session.
    6. **Gerenciar Ficha:** Compact footer actions to import a new PDF, link/unlink the `Academia` habit, or adjust current week.

### 6.2 Active Workout Screen (`WorkoutSessionScreen.kt`)

Full-screen overlay in `RoutineApp.kt` (hides `FloatingDock`, handles system Back by minimizing—never accidentally discarding—and keeps the session `in_progress` on the server).

```
┌────────────────────────────────────────────────────┐
│  [↓]  Treino A · 24:15       [⏱ 01:30]  [Mapa 3/8] │
│  [■■][■■][▶▶][  ][  ][  ][  ][  ]   Bloco 3 de 8   │
├────────────────────────────────────────────────────┤
│  ┌──────────────────────────────────────────────┐  │
│  │  [BI-SET]                       [▶ Vídeo]    │  │
│  │                                              │  │
│  │  1. Peck Deck                        4 × 15  │  │
│  │  SÉRIE  ANTERIOR       KG      REPS      ✓   │  │
│  │   1     35kg × 15    [ 35  ]  [ 15 ]   [✓]   │  │
│  │   2     40kg × 15    [ 40  ]  [ 15 ]   [✓]   │  │
│  │   3     40kg × 12    [ 40  ]  [ 12 ]   [ ]   │  │
│  │   4     45kg × 10    [ 45  ]  [ 10 ]   [ ]   │  │
│  │   [ + Adicionar série ]                      │  │
│  │  ──────────────────────────────────────────  │  │
│  │  2. Flexão c/ Ponto Zero             4 × 15  │  │
│  │  [✓] Série 1 · 15  [✓] Série 2 · 15  ...     │  │
│  └──────────────────────────────────────────────┘  │
├────────────────────────────────────────────────────┤
│  [Fazer depois]   [Pular]   [ Próximo bloco → ]    │
└────────────────────────────────────────────────────┘
```

**Key UX details (designed specifically for low-motivation & anti-skip):**
- **Pre-filled inputs for 1-tap logging:** Every set row initializes its editable `kg` and `reps` from the matching `"Anterior"` set (falling back to the exercise's `target_reps_text` numeric prefix if no history exists). Checking `✓` saves immediately (`PUT .../sets`) and flashes a subtle `PR!` chip when a new record is hit.
- **Built-in optional rest timer:** Tapping `[⏱]` starts a wall-clock-anchored countdown (default `90s`, quick presets `45s / 60s / 90s / 2min / 3min` + optional toggle *"Iniciar descanso ao marcar série"*). Because rest times are not parsed from the PDF, this stays lightweight and user-controlled.
- **YouTube video in 1 tap:** Uses Compose `LocalUriHandler.current.openUri(url)` to launch the exact tutorial link extracted from the PDF. Returning to the app lands right back on the same block with all sets intact.
- **Anti-skip action bar:**
  - **`Fazer depois`:** Immediately sends `defer` (moves block to the end of `queue_position`) and advances to the next pending block, showing a subtle snackbar *"Bloco movido para o final do treino"*. Zero friction when a machine is taken, without giving up on the exercise.
  - **`Pular`:** Opens a compact confirmation sheet: *"Faltam X blocos para fechar 100%. Quer adiar para o final ou pular mesmo?"* with a primary **`Mover para o final`** option and secondary skip reason chips (`Sem tempo`, `Fadiga/desconforto`, `Outro`).
  - **`Mapa do Treino` sheet:** Lists all blocks in current queue order with status (`Concluído`, `Atual`, `Pendente`, `Pulado`), letting the user jump to any block or reopen a skipped block if they get a second wind.
  - **Finishing with pending blocks:** Tapping `Finalizar` from the map or last block when any blocks remain `pending` shows the exact remaining exercise names with primary CTA **`Fazer os que faltam`** and secondary **`Encerrar parcial (X/Y)`**.
  - **Completion summary sheet:** Celebrates `7/7 · 100% Treino Completo` (with PRs, total volume, duration, updated weekly count, and `Hábito Academia concluído ✓`), or displays an honest, neutral `5/7 · Treino parcial (2 pulados)` without shaming.

---

## 7. Implementation Calls & What's Left to the Builder

### Designer Calls (marked explicitly for Pedro's review)
1. **PDF upload flow:** Upload saves as `draft` first so Pedro sees the parsed preview (weeks, workouts, YouTube links) and picks his starting week/habit before activating, without re-uploading 37 MB.
2. **Rest timer:** Optional in-session countdown (default 90s with quick presets + optional auto-start on set check), since PDF rest intervals are excluded.
3. **Program cursor progression:** Finishing any workout sets the next queued workout to `finished_template.order_index + 1` (wrapping at end of program); manual override is always available in `Planos → Treinos`.
4. **PR definition:** Higher max weight than previous completed sessions (or same max weight with more reps), skipping the very first session for an exercise so baselines don't trigger fake PRs.
5. **Non-weighted exercises (`Aquecimento`, `Tabata`, `Flexão`, `Cadeira Chinesa 1min`):** Render as fast set-check rows without mandatory kg input, with an optional toggle to add weight if desired.
6. **Spontaneous workout habit reconciliation:** Finishing a workout without a scheduled block today inserts a locked `completed` `Habit` block and surgically removes excess future unlocked `planned` `Academia` blocks in the same Sunday-first week (without running a full `reschedule()` that could shift unrelated tasks).
7. **Post-finish editing & deletion:** Past completed sessions can have sets edited or the session deleted from `Histórico Recente`, recomputing PRs/volume and reverting the linked `TimeBlock` so typos never corrupt progression charts.
8. **Git hygiene:** Ensure personal PDF files (containing CPF/phone/email) are never staged or committed; parser unit tests use synthetic fixtures without PII.

### Left to the Builder
- Exact `lopdf` content-stream decoding details (handling `ToUnicode` CMap edge cases and kerning `TJ` arrays) verified against the local Time Híbrido PDF during development while committing only sanitized/synthetic test fixtures.
- Exact KMP `RoutineStore` state slicing, optimistic set-check updates with in-flight deduplication, and error-retry toast behavior if the home server is briefly unreachable mid-workout.
- Exact Canvas chart geometry, axis tick formatting, and spring animations matching `RoutineTheme.kt`.
- Adding the Android/iOS `onRequestPdfPick` target discriminator (timetable vs. workout) cleanly across `MainActivity.kt` and `MainViewController.kt`.
