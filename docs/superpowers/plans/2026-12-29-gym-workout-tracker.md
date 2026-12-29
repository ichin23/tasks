# Gym Workout Tracker Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a full-stack Gym Workout Tracker (pure-Rust Time Híbrido PDF importer, guided block-by-block mobile session screen, load progression charts, and flexible habit/WhatsApp integration) across `routine-core`, `routine-server`, and `mobile-kmp`.

**Architecture:** Dedicated SQLite tables (`0003_workouts.sql`) and `/api/v1/workouts/...` endpoints in `routine-server` power both a pure-Rust coordinate-aware PDF parser (`lopdf`) and incremental live session persistence. On `mobile-kmp`, `RoutineStore` fetches `/api/v1/workouts/dashboard` alongside `/api/v1/overview`, driving a compact "Próximo Treino" card on `TodayScreen`, a 4th `Treinos` sub-tab in `Planos` (with a custom Compose `Canvas` load-progression chart and post-finish session editor), and a full-screen `WorkoutSessionScreen` overlay. Desktop (`routine-desktop`) gets no UI changes and stays compiling cleanly.

**Tech Stack:** Rust 2024 (`axum 0.8`, `sqlx 0.8` SQLite WAL, `lopdf`, `chrono`, `uuid`), Kotlin Multiplatform (`mobile-kmp`, Compose Multiplatform `1.10.3`, Material3, Ktor Client, `kotlinx-serialization`, `kotlinx-datetime`).

**Spec:** [docs/superpowers/specs/2026-12-29-gym-workout-tracker-design.md](file:///home/pedro/projetos/tasks/docs/superpowers/specs/2026-12-29-gym-workout-tracker-design.md)

## Global Constraints

- **Backend runtime:** Single-binary Rust server on `debian:bookworm-slim` — zero external PDF binaries (`pdftotext`/`poppler` forbidden); PDF parsing must be pure Rust (`lopdf`).
- **PDF upload size:** Real Time Híbrido PDFs are ~38 MB; `POST /api/v1/workouts/import-pdf` must use a route-scoped Axum `DefaultBodyLimit::max(64 * 1024 * 1024)` (64 MB), keeping default limits on all other routes.
- **PDF scope:** Musculação pages only (`MUSCULAÇÃO` + `SEMANA <N>` + `TREINO <LETTER>`). Ignore running (`3KM`) pages and do NOT extract `Intervalo:` rest durations.
- **No Desktop UI changes:** `crates/routine-desktop` must keep building (`cargo check --workspace`) with zero breaking changes to `ScheduleOverview` or existing `SseEvent` variants.
- **Mobile compatibility:** `mobile-kmp` targets Android (`minSdk 26`, `compileSdk 36`) and iOS (`commonMain`-compatible; no Android-only imports in `commonMain`). Zero new third-party KMP/Compose dependencies (load progression chart uses Compose `Canvas`).
- **Theme & copy:** All user-facing copy in natural Brazilian Portuguese (PT-BR). Reuse "Airy Tactile Bento" tokens (`RoutineTheme`, `tactileCard`, `SegmentedPillTabs`, `ExpressiveActionButton`, `tabularMono`), supporting Dark (default) and Light parity.
- **Calendar:** Weeks for `workouts_this_week`, `HabitWeekProgress`, and spontaneous habit reconciliation are strictly **Sunday-first (`Dom → Sáb`)** in local timezone (`local_tz_offset_minutes`).
- **Privacy / Git hygiene:** Never stage or commit personal PDFs (`time-hibrido-*.pdf`) or `interface_atual.jpeg`; parser unit tests must use synthetic in-memory PDF fixtures with zero PII.

## Review Focus

1. **Brazilian decimal keyboard & invalid set inputs:** Typing `"27,5"`, `" 40.25 "`, `""`, `"-5"`, or `"abc"` in kg/reps fields must parse `"27,5"` → `27.5` cleanly and reject negative/garbage values without corrupting logs or crashing. *(Pinned in Task 6)*
2. **Time Híbrido spatial layout & prescription edge cases:** Side-by-side `BLOCO 03` & `BLOCO 04` (Treino A), 2-item side-by-side warmup with 2-line wrap (Treino B), missing reps (`4 X PULLDOWN`), missing space before `+` (`LEG PRESS HORIZONTAL+ PASSADA`), timed second exercise (`CADEIRA CHINESA 1MIN`), typo diacritics (`ELEVACÃO` vs `ELEVAÇÃO`), and ignoring non-workout pages (`3KM`, promo). *(Pinned in Task 2)*
3. **Post-finish typo edit & session deletion PR/habit integrity:** Fixing an accidental `500 kg` set to `50 kg` or deleting a completed session must recompute chronological `is_pr` across all remaining completed sessions for affected `canonical_key`s AND delete ad-hoc `TimeBlock`s (`linked_time_block_created = 1`) or revert pre-existing ones (`linked_time_block_created = 0`) to `planned`. *(Pinned in Task 3 & Task 4)*
4. **Sunday-first spontaneous workout habit reconciliation:** Completing a spontaneous workout on Sunday when 3 unlocked `planned` `Academia` blocks exist Mon–Sat in that same Sunday-first week must surgically delete only the latest excess future unlocked `planned` block without running `reschedule()` or touching locked blocks / unrelated tasks. *(Pinned in Task 4)*
5. **Concurrent start idempotency & background resume:** Calling `POST /sessions` twice while a session is `in_progress` (without `force_new`) returns the existing active session instead of spawning duplicates, preserves `queue_position` after `defer` and all logged sets, and wall-clock rest countdown stays accurate across backgrounding. *(Pinned in Task 4 & Task 6)*

---

## File Structure Overview

- **Backend core (`crates/routine-core`):**
  - Create `crates/routine-core/src/workouts.rs` — Workout domain enums, structs, API request/response DTOs, `canonicalize_exercise_key`, `estimate_1rm_epley`.
  - Modify `crates/routine-core/src/lib.rs` — Export `pub mod workouts;` and re-export workout types.
- **Backend server (`crates/routine-server`):**
  - Modify `crates/routine-server/Cargo.toml` — Add `lopdf`.
  - Create `crates/routine-server/migrations/0003_workouts.sql` — 7 workout tables + indexes.
  - Create `crates/routine-server/src/workouts/mod.rs` — Module root.
  - Create `crates/routine-server/src/workouts/pdf_parser.rs` — Pure-Rust coordinate-aware Time Híbrido parser.
  - Create `crates/routine-server/src/db/workouts.rs` — SQLite CRUD, "Anterior" query, PR recomputation, consistency & exercise history queries.
  - Modify `crates/routine-server/src/db/mod.rs` — Wire `mod workouts;`.
  - Create `crates/routine-server/src/workouts/service.rs` — Orchestration (import/activate, session lifecycle, block state machine, spontaneous habit reconciliation, post-finish edit/delete).
  - Create `crates/routine-server/src/http/workouts.rs` — 12 `/api/v1/workouts/...` Axum handlers + 64 MB body limit on `/import-pdf`.
  - Modify `crates/routine-server/src/http/mod.rs`, `src/lib.rs`, `src/daemon/mod.rs`, `src/agent/mod.rs` — Mount routes, WhatsApp briefing/reminder hooks, Agent workout tools.
  - Modify `.gitignore` — Ignore `time-hibrido-*.pdf` and `interface_atual.jpeg`.
- **Mobile KMP (`mobile-kmp`):**
  - Create `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/WorkoutModels.kt` — Serializable DTOs + pure helpers (decimal parser, rest timer math, block completion gate, chart series builder).
  - Create `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/WorkoutHelpersTest.kt` — Unit tests for shared workout helpers & JSON roundtrip.
  - Modify `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/network/RoutineApiClient.kt` — Add workout HTTP calls + 120s timeout multipart upload.
  - Modify `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/state/RoutineRepository.kt` — Extend `RoutineUiState` and `RoutineStore` with workout state & actions.
  - Create `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WorkoutSessionScreen.kt` — Full-screen guided block-by-block workout UI + rest timer + workout map + anti-skip sheets + finish summary.
  - Create `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WorkoutsTabContent.kt` — `Planos → Treinos` hub + Canvas load progression chart + post-finish session edit/delete sheet.
  - Modify `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/theme/RoutineIcons.kt` — Add workout icons (`Dumbbell`, `VideoPlay`, `TrendingUp`, `SkipNext`, `DeferClock`, `Trophy`).
  - Modify `TodayScreen.kt`, `ProjectsAndCoursesScreen.kt`, `RoutineApp.kt`, `MainActivity.kt`, `MainViewController.kt` — Wire `PdfPickTarget`, Today card, 4th Planos tab, and full-screen session overlay.

---

### Task 1: Core Workout Models, Canonical Key Normalization & SQLite Migration

**Files:**
- Create: `crates/routine-core/src/workouts.rs`
- Modify: `crates/routine-core/src/lib.rs:1-8`
- Create: `crates/routine-server/migrations/0003_workouts.sql`
- Modify: `.gitignore`

**Interfaces:**
- Produces in `routine_core::workouts`:
  - Enums (`#[serde(rename_all = "snake_case")]`): `WorkoutProgramStatus` (`Draft`, `Active`, `Archived`), `WorkoutMethod` (`Warmup`, `RepTarget`, `BiSet`, `DropSet`, `HeavyLight`, `Pyramid`, `Abdominal`), `WorkoutSessionStatus` (`InProgress`, `Completed`, `Abandoned`), `WorkoutBlockStatus` (`Pending`, `Completed`, `Skipped`), `WorkoutBlockAction` (`Complete`, `Defer`, `Skip`, `Reopen`).
  - Core structs: `WorkoutProgram`, `WorkoutTemplate`, `WorkoutBlock`, `WorkoutBlockExercise`, `WorkoutTemplateDetail`, `WorkoutBlockWithExercises`, `WorkoutSession`, `WorkoutSessionBlock`, `WorkoutSessionExercise`, `WorkoutSetLog`, `PreviousSetHint`, `WorkoutSessionExerciseDetail`, `WorkoutSessionBlockDetail`, `WorkoutSessionDetail`, `WorkoutConsistency`, `TrackedExerciseSummary`, `ExerciseHistoryPoint`, `ExerciseHistoryResponse`, `WorkoutDashboardResponse`, `WorkoutProgramPreview`, `WorkoutFinishSummary`, `ParsedWorkoutProgram`, `ParsedWorkoutTemplate`, `ParsedWorkoutBlock`, `ParsedWorkoutExercise`.
  - Request DTOs: `ActivateProgramRequest`, `UpdateProgramSettingsRequest`, `StartSessionRequest`, `UpsertSetLogRequest`, `UpsertSetLogResponse`, `BlockActionRequest`, `FinishSessionRequest`.
  - Pure functions:
    - `pub fn canonicalize_exercise_key(raw: &str) -> String`
    - `pub fn estimate_1rm_epley(weight_kg: f64, reps: u32) -> f64`
    - `pub fn infer_is_weighted(method: WorkoutMethod, display_name: &str, reps_text: &str) -> bool`

- [ ] **Step 1: Add unit tests for canonicalization, 1RM, and weighted heuristics in `crates/routine-core/src/workouts.rs`**

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalize_folds_accents_typos_and_known_variants() {
        assert_eq!(
            canonicalize_exercise_key("ELEVACÃO FRONTAL C/ HALTERES"),
            canonicalize_exercise_key("Elevação Frontal com Halteres")
        );
        assert_eq!(
            canonicalize_exercise_key("PECKDECK"),
            canonicalize_exercise_key("Peck Deck")
        );
        assert_eq!(
            canonicalize_exercise_key("PUXADA ALTA POLIA"),
            canonicalize_exercise_key("Puxada Alta")
        );
        assert_eq!(
            canonicalize_exercise_key("VOADOR (CROSSOVER POLIA ALTA)"),
            "voador_crossover_polia_alta"
        );
    }

    #[test]
    fn estimate_1rm_epley_handles_zero_one_and_multi_reps() {
        assert_eq!(estimate_1rm_epley(0.0, 10), 0.0);
        assert_eq!(estimate_1rm_epley(80.0, 1), 80.0);
        assert!((estimate_1rm_epley(60.0, 10) - 80.0).abs() < 0.01);
    }

    #[test]
    fn infer_is_weighted_classifies_bodyweight_and_timed_blocks() {
        assert!(!infer_is_weighted(WorkoutMethod::Warmup, "AQUECIMENTO/MOBILIDADE", "Mobilidade"));
        assert!(!infer_is_weighted(WorkoutMethod::Abdominal, "SEQUÊNCIA TABATA", "Tabata"));
        assert!(!infer_is_weighted(WorkoutMethod::BiSet, "FLEXÃO C/ PONTO ZERO", "15"));
        assert!(!infer_is_weighted(WorkoutMethod::BiSet, "CADEIRA CHINESA", "1 min"));
        assert!(!infer_is_weighted(WorkoutMethod::Warmup, "AGACHAMENTO C/ PESO DO CORPO", "15"));
        assert!(infer_is_weighted(WorkoutMethod::RepTarget, "SUPINO INCLINADO C/ HALTERES", "15"));
    }
}
```

- [ ] **Step 2: Run tests to verify failure before implementation**

Run: `cargo test -p routine-core workouts`
Expected: FAIL (module not yet wired / unimplemented).

- [ ] **Step 3: Implement `crates/routine-core/src/workouts.rs`, export in `crates/routine-core/src/lib.rs`, create `crates/routine-server/migrations/0003_workouts.sql`, and guard personal PDF in `.gitignore`**

- Implement all domain structs, enums (`as_str`/`from_str` matching SQLite values), and DTOs per Spec §5.1 & §5.5.
- Implement `canonicalize_exercise_key`: lowercase, map Portuguese diacritics (`áàãâ→a`, `éê→e`, `í→i`, `óõô→o`, `ú→u`, `ç→c`), replace `c/` with `com`, replace non-alphanumerics with `_`, collapse/trim `_`, then apply alias replacements (`peckdeck` → `peck_deck`, `puxada_alta_polia` → `puxada_alta`).
- Implement `estimate_1rm_epley`: returns `0.0` if `weight_kg <= 0.0 || reps == 0`, returns `weight_kg` if `reps == 1`, else `weight_kg * (1.0 + reps as f64 / 30.0)`.
- Write `crates/routine-server/migrations/0003_workouts.sql` matching Spec §5.1 verbatim (including `linked_time_block_created INTEGER NOT NULL DEFAULT 0` on `workout_sessions` and all 4 indexes).
- Append `time-hibrido-*.pdf` and `interface_atual.jpeg` to `.gitignore`.

- [ ] **Step 4: Run tests and verify migration + workspace compilation**

Run: `cargo test -p routine-core workouts && cargo check --workspace`
Expected: PASS (3/3 tests pass, entire workspace including `routine-desktop` compiles cleanly).

- [ ] **Step 5: Commit**

```bash
git add crates/routine-core/src/workouts.rs crates/routine-core/src/lib.rs crates/routine-server/migrations/0003_workouts.sql .gitignore
git commit -m "feat(workouts): add core workout models, canonical keys, and sqlite schema"
```

---

### Task 2: Pure-Rust Time Híbrido PDF Parser (`lopdf`)

**Files:**
- Modify: `crates/routine-server/Cargo.toml`
- Create: `crates/routine-server/src/workouts/mod.rs`
- Create: `crates/routine-server/src/workouts/pdf_parser.rs`
- Modify: `crates/routine-server/src/lib.rs:1-9`

**Interfaces:**
- Consumes: `routine_core::workouts::{ParsedWorkoutProgram, ParsedWorkoutTemplate, ParsedWorkoutBlock, ParsedWorkoutExercise, WorkoutMethod, canonicalize_exercise_key, infer_is_weighted}`.
- Produces in `routine_server::workouts::pdf_parser`:
  - `pub fn parse_time_hibrido_pdf(pdf_bytes: &[u8], source_filename: &str) -> anyhow::Result<ParsedWorkoutProgram>`
  - `pub fn parse_prescription_line(method: WorkoutMethod, raw: &str) -> Vec<ParsedWorkoutExercise>` (pure helper testable directly).

- [ ] **Step 1: Add `lopdf` dependency to `crates/routine-server/Cargo.toml` and write failing parser tests in `crates/routine-server/src/workouts/pdf_parser.rs`**

Write unit tests using synthetic `lopdf::Document` builders (zero PII!) plus prescription parser tests covering all Review Focus #2 cases:
- `test_parse_prescription_all_time_hibrido_patterns`:
  - `4 X 15 SUPINO INCLINADO C/ HALTERES` → 1 exercise, `target_sets = Some(4)`, `target_reps_text = "15"`, `is_weighted = true`.
  - `4X 10 PECK DECK INVERTIDO (CRUCIFIXO INVERTIDO)` → `target_sets = Some(4)`, `target_reps_text = "10"`.
  - `4 X PULLDOWN` → `target_sets = Some(4)`, `target_reps_text = ""`, `display_name = "PULLDOWN"`.
  - `4 X 15 4 DROPS CADEIRA EXTENSORA` → `target_sets = Some(4)`, `target_reps_text = "15 (4 drops)"`, `display_name = "CADEIRA EXTENSORA"`.
  - `4 X 6 PESADAS 12 LEVES AFUNDO NO SMITH` → `target_sets = Some(4)`, `target_reps_text = "6 pesadas + 12 leves"`, `display_name = "AFUNDO NO SMITH"`.
  - `4 X 15 LEG PRESS HORIZONTAL+ PASSADA` (BiSet) → 2 exercises (`LEG PRESS HORIZONTAL`, `PASSADA`), both `target_sets = Some(4)`.
  - `4 X 10 AGACHAMENTO LIVRE + CADEIRA CHINESA 1MIN` (BiSet) → 2 exercises; second has `display_name = "CADEIRA CHINESA"`, `target_reps_text = "1 min"`, `is_weighted = false`.
  - `2X SEQUÊNCIA TABATA` (Abdominal) → 1 exercise, `target_sets = Some(2)`, `target_reps_text = "Tabata"`, `is_weighted = false`.
- `test_parse_synthetic_pdf_side_by_side_blocks_links_and_non_workout_skip`:
  - Builds an in-memory 4-page `lopdf::Document` (page size `810 × 1440`):
    - Page 1: Cover/running `3KM` page (must be ignored).
    - Page 2: `1ª ETAPA BASE / MUSCULAÇÃO / SEMANA 1 / TREINO A / PEITO, OMBRO E BÍCEPS` with `BLOCO 01 - AQUECIMENTO`, `BLOCO 02 - BI-SET`, side-by-side `BLOCO 03 - META DE REPETIÇÕES` (left `x=50, y=900`) and `BLOCO 04 - META DE REPETIÇÕES` (right `x=450, y=900`), each with its own exercise text below it and `/Subtype /Link` `/URI` YouTube annotation inside each block's rectangle.
    - Page 3: `SEMANA 1 / TREINO B / MEMBROS INFERIORES + ABS` with `BLOCO 01 - AQUECIMENTO` containing 2 side-by-side items (`FLEXIBILIDADE E` + `MOBILIDADE INFERIORES` on left with YouTube link #1, `4 X 15 AGACHAMENTO C/ PESO DO CORPO` on right with YouTube link #2).
    - Page 4: Promo page with no `SEMANA`/`TREINO` (must be ignored).
  - Asserts: `templates.len() == 2`, `BLOCO 03` and `BLOCO 04` have distinct exercises & distinct YouTube URLs (zero cross-contamination), `TREINO B BLOCO 01` has 2 exercises with merged 2-line title `"FLEXIBILIDADE E MOBILIDADE INFERIORES"` and both YouTube URLs attached.
- `test_parse_invalid_pdf_returns_error`: passing non-PDF bytes returns an `Err` with a clear PT-BR message.

- [ ] **Step 2: Run parser tests to verify failure**

Run: `cargo test -p routine-server workouts::pdf_parser`
Expected: FAIL (unimplemented).

- [ ] **Step 3: Implement `crates/routine-server/src/workouts/pdf_parser.rs`**

Implementation approach:
- Add `lopdf` (version compatible with edition 2024, e.g. `0.36`) to `crates/routine-server/Cargo.toml`.
- For each page in `doc.get_pages()`:
  1. Decode page content stream (`doc.get_page_content(page_id)` → `Content::decode`) tracking text matrix `(x, y)` via `BT`/`ET`, `Tm`, `Td`, `TD`, `T*`, `TL`, `Tf` (active font name), and decoding string operands of `Tj`, `'`, `"`, `TJ` using the page font's `/ToUnicode` CMap (falling back to WinAnsi/Latin-1 decoding so Portuguese accents `ÃÇÂÉÍÓÚ` decode accurately).
  2. Group spans within vertical tolerance (`|dy| <= 6.0` pt) and close horizontal gap into text lines carrying `(x_min, x_max, y, text)`.
  3. Quick-filter page: require `MUSCULAÇÃO`, `SEMANA <N>`, and `TREINO <LETTER>` in the extracted text; skip all other pages immediately.
  4. Extract page header metadata: `stage_label` (e.g. `1ª ETAPA · BASE`), `week_number`, `code` (`A`/`B`/`C`), and `title` (muscle focus line directly below `TREINO <CODE>`).
  5. Identify `BLOCO NN - <METHOD>` header lines and compute each block's vertical band `[y_bottom, y_top]` and horizontal column band (`[0, mid_x]` / `[mid_x, page_width]` whenever two `BLOCO` headers share the same vertical band `|y1 - y2| < 25.0`, else full width `[0, page_width]`).
  6. Extract all `/Annots` with `/Subtype /Link` and `/A /URI` matching `youtube.com` or `youtu.be`, storing `(cx, cy, url)` from `/Rect`.
  7. Assign each non-header exercise line and each YouTube link to the block zone containing its center `(cx, cy)`. Inside a block that has multiple side-by-side items (like `TREINO B BLOCO 01`), cluster lines by horizontal column gap (`gap > 60pt`), merge vertically adjacent wrapped lines inside each cluster, and match each cluster to the nearest YouTube link in that cluster's horizontal band.
  8. Parse each clustered prescription text with `parse_prescription_line`, attach `video_url`, sort templates by `(week_number, code)`, and assign sequential `order_index` (`0..N-1`).
- Also run a one-off local smoke check against the untracked root PDF (`time-hibrido-5535910025159 (1).pdf`) via a temporary `#[ignore]` or `cargo test -- --ignored` verification — **do not** hardcode personal filenames or PII in committed code.

- [ ] **Step 4: Run parser tests (and verify real local PDF parses all 36 workouts + YouTube links cleanly)**

Run: `cargo test -p routine-server workouts::pdf_parser`
Expected: PASS (all unit tests pass; local verification confirms 12 weeks, 36 templates, 7–8 blocks each, YouTube URLs attached, zero warnings).

- [ ] **Step 5: Commit**

```bash
git add crates/routine-server/Cargo.toml Cargo.lock crates/routine-server/src/lib.rs crates/routine-server/src/workouts/mod.rs crates/routine-server/src/workouts/pdf_parser.rs
git commit -m "feat(workouts): add pure-rust coordinate-aware Time Hibrido PDF parser"
```

---

### Task 3: SQLite Workout Repository, "Anterior" Lookup & Chronological PR Engine

**Files:**
- Create: `crates/routine-server/src/db/workouts.rs`
- Modify: `crates/routine-server/src/db/mod.rs:1-20`

**Interfaces:**
- Consumes: `routine_core::workouts::*`, `crate::db::Database`.
- Produces on `Database` in `crates/routine-server/src/db/workouts.rs`:
  - Program CRUD: `insert_parsed_workout_program`, `get_workout_program`, `get_active_workout_program`, `get_latest_draft_workout_program`, `activate_workout_program`, `update_workout_program_settings`, `update_workout_program_cursor`, `delete_workout_program`, `list_workout_templates_for_program`, `get_workout_template_detail`.
  - Session CRUD: `get_active_workout_session`, `create_workout_session_from_template`, `get_workout_session_detail`, `list_recent_workout_sessions`, `upsert_workout_set_log`, `delete_workout_set_log`, `apply_session_block_action`, `complete_or_abandon_workout_session`, `delete_workout_session`.
  - History & metrics: `get_previous_sets_for_exercises(&self, canonical_keys: &[String], exclude_session_id: Option<Uuid>) -> Result<HashMap<String, Vec<PreviousSetHint>>>`, `recompute_exercise_prs(&self, canonical_key: &str) -> Result<()>`, `recompute_session_aggregates(&self, session_id: Uuid) -> Result<()>`, `list_tracked_exercise_summaries`, `get_exercise_history`, `compute_workout_consistency`.

- [ ] **Step 1: Write failing database tests (in `crates/routine-server/src/db/workouts.rs` `#[cfg(test)]`)**

Tests against `sqlite::memory:` covering:
- `test_program_draft_activate_archive_preserves_history`: inserting program 1 as draft, activating it, logging a completed session, importing + activating program 2 archives program 1 while keeping program 1's session & set logs intact and queryable by `canonical_key`.
- `test_previous_sets_and_chronological_pr_recomputation` (pins Review Focus #3):
  - Session 1 (completed): `voador` set 1 = `40 kg × 10` → `is_pr = false` (baseline first session!).
  - Session 2 (completed): `voador` set 1 = `500 kg × 10` (accidental typo!) → `is_pr = true`.
  - Session 3 (completed): `voador` set 1 = `45 kg × 10` → `is_pr = false` (blocked by typo).
  - Edit Session 2 set 1 to `42.5 kg × 10` and call `recompute_exercise_prs("voador")` + `recompute_session_aggregates`:
    - Session 1 `is_pr == false`, Session 2 `is_pr == true` (`42.5 > 40`), Session 3 `is_pr == true` (`45 > 42.5`)!
  - Also verify `get_previous_sets_for_exercises` excludes `in_progress` and `abandoned` sessions and returns the most recent completed session's sets.
- `test_block_defer_and_complete_gate`:
  - Completing a block with 0 completed sets returns a typed error (`Err` indicating ≥1 set required).
  - Checking 1 set allows completing the block; `defer` moves `queue_position` to `max + 1`; `skip` stores `skip_reason`; `reopen` restores `pending`.
- `test_consistency_sunday_first_week_and_full_streak`:
  - Completed sessions with `skipped_blocks == 0 && completed_blocks == total_blocks` increment `full_completion_streak`; a partial session (`skipped_blocks = 1`) breaks the streak; Sunday session counts in the new Sunday-first week.

- [ ] **Step 2: Run DB tests to verify failure**

Run: `cargo test -p routine-server db::workouts`
Expected: FAIL (unimplemented).

- [ ] **Step 3: Implement `crates/routine-server/src/db/workouts.rs` and wire into `crates/routine-server/src/db/mod.rs`**

- All multi-table writes (`insert_parsed_workout_program`, `activate_workout_program`, `create_workout_session_from_template`, `delete_workout_session`) run inside SQLite transactions (`self.pool.begin().await?`).
- `recompute_exercise_prs(canonical_key)` iterates all `completed = 1` sets belonging to `workout_sessions.status = 'completed'` ordered by `(sessions.started_at ASC, sets.set_number ASC)`:
  - All sets in the **first** chronological completed session for that `canonical_key` get `is_pr = 0` while initializing `best_weight` / `best_reps_at_best_weight`.
  - In subsequent sessions, any weighted set (`weight_kg > 0 && reps > 0`) that strictly beats `(best_weight, best_reps_at_best_weight)` gets `is_pr = 1` and updates the running best.
  - Updates `workout_sessions.pr_count` for all affected sessions.
- Also compute live `is_pr` when upserting a set inside an `in_progress` session by comparing against the all-time best from prior `completed` sessions (skipping if no prior completed session exists).

- [ ] **Step 4: Run DB tests to verify pass**

Run: `cargo test -p routine-server db::workouts`
Expected: PASS (all DB tests pass).

- [ ] **Step 5: Commit**

```bash
git add crates/routine-server/src/db/workouts.rs crates/routine-server/src/db/mod.rs
git commit -m "feat(workouts): add sqlite workout repository, anterior lookup, and PR engine"
```

---

### Task 4: Workout Service, Habit Reconciliation & HTTP Routes

**Files:**
- Create: `crates/routine-server/src/workouts/service.rs`
- Create: `crates/routine-server/src/http/workouts.rs`
- Modify: `crates/routine-server/src/workouts/mod.rs`
- Modify: `crates/routine-server/src/http/mod.rs:45-68`
- Create: `crates/routine-server/tests/workouts_integration_test.rs`

**Interfaces:**
- Consumes: `RoutineService`, `Database` workout methods, `pdf_parser::parse_time_hibrido_pdf`.
- Produces on `RoutineService` (in `crates/routine-server/src/workouts/service.rs`):
  - `pub async fn workout_dashboard(&self) -> Result<WorkoutDashboardResponse>`
  - `pub async fn import_workout_pdf(&self, pdf_bytes: &[u8], filename: &str) -> Result<WorkoutProgramPreview>`
  - `pub async fn activate_workout_program(&self, id: Uuid, req: ActivateProgramRequest) -> Result<WorkoutProgram>`
  - `pub async fn start_or_resume_workout_session(&self, req: StartSessionRequest) -> Result<WorkoutSessionDetail>`
  - `pub async fn upsert_workout_set(&self, session_id: Uuid, req: UpsertSetLogRequest) -> Result<UpsertSetLogResponse>`
  - `pub async fn delete_workout_set(&self, session_id: Uuid, set_id: Uuid) -> Result<WorkoutSessionDetail>`
  - `pub async fn apply_workout_block_action(&self, session_id: Uuid, block_id: Uuid, req: BlockActionRequest) -> Result<WorkoutSessionDetail>`
  - `pub async fn finish_workout_session(&self, session_id: Uuid, req: FinishSessionRequest) -> Result<WorkoutFinishSummary>`
  - `pub async fn delete_workout_session_and_reconcile(&self, session_id: Uuid) -> Result<bool>`
- Produces HTTP routes mounted under `/api/v1/workouts` (all behind `bearer_auth`, with `DefaultBodyLimit::max(64 * 1024 * 1024)` scoped to `/import-pdf`):
  - `GET /workouts/dashboard`, `POST /workouts/import-pdf`, `POST /workouts/programs/{id}/activate`, `PATCH /workouts/programs/{id}/settings`, `DELETE /workouts/programs/{id}`, `GET /workouts/exercises/{canonical_key}/history`, `POST /workouts/sessions`, `GET /workouts/sessions/{id}`, `PUT /workouts/sessions/{id}/sets`, `DELETE /workouts/sessions/{id}/sets/{set_id}`, `PATCH /workouts/sessions/{id}/blocks/{block_id}`, `POST /workouts/sessions/{id}/finish`, `DELETE /workouts/sessions/{id}`.

- [ ] **Step 1: Write failing HTTP integration tests in `crates/routine-server/tests/workouts_integration_test.rs`**

Cover end-to-end API behavior + Review Focus #3, #4, #5:
- `test_import_preview_activate_and_dashboard_flow`: multipart upload of synthetic Time Híbrido PDF → returns 200 `WorkoutProgramPreview` with `draft` status → activate with `start_template_order = 0` auto-links an active `"Academia"` habit → `GET /api/v1/workouts/dashboard` returns `active_program`, `next_workout`, `consistency`.
- `test_start_session_idempotent_on_double_tap` (Review Focus #5): two consecutive `POST /api/v1/workouts/sessions` calls without `force_new` return the exact same `session.id`.
- `test_block_complete_requires_one_set_returns_422`: calling `PATCH .../blocks/{id}` with `action: "complete"` and 0 checked sets returns `422 Unprocessable Entity`; upserting 1 checked set then completing returns `200 OK`.
- `test_spontaneous_sunday_workout_surgically_reconciles_habit_blocks` (Review Focus #4):
  - Setup `Academia` habit (`target_per_week = 3`), 3 unlocked `planned` blocks on Mon/Wed/Fri of that Sunday-first week, 1 locked `planned` task block on Fri, and NO block on Sunday.
  - Complete a workout on Sunday → verify:
    1. A locked `completed` `Habit` `TimeBlock` was inserted on Sunday (`linked_time_block_created == true`).
    2. Only the latest future unlocked `planned` `Academia` block (Friday) was deleted (Mon & Wed remain, so total for the Sunday-first week = 3).
    3. The locked task block on Friday is untouched and zero `ChangeSet`s / `class_skip` proposals were created.
- `test_post_finish_edit_and_delete_recomputes_prs_and_reverts_habit` (Review Focus #3):
  - Complete 2 sessions with a typo (`500 kg`) in session 2 → edit via `PUT .../sessions/{id}/sets` → verify `GET /api/v1/workouts/exercises/{key}/history` reflects corrected max weight and PRs → `DELETE /api/v1/workouts/sessions/{id}` removes session and deletes the ad-hoc `TimeBlock` (and test deleting a session linked to a pre-existing block reverts it to `planned`).
- `test_unauthorized_request_rejected`: calling `/api/v1/workouts/dashboard` without bearer token returns `401`.

- [ ] **Step 2: Run integration test to verify failure**

Run: `cargo test -p routine-server --test workouts_integration_test`
Expected: FAIL (routes/methods do not exist yet).

- [ ] **Step 3: Implement `crates/routine-server/src/workouts/service.rs`, `crates/routine-server/src/http/workouts.rs`, and mount in `crates/routine-server/src/http/mod.rs`**

- **Spontaneous habit reconciliation logic** in `finish_workout_session`:
  - Compute local Sunday-first week `[week_start_utc, week_end_utc)` using `self.config.local_tz_offset_minutes` (`days_since_sunday = local_date.weekday().num_days_from_sunday()`).
  - If an unlocked/planned/in-progress `Habit` block for `linked_habit_id` exists today (`local_date`), mark it `completed` (`linked_time_block_created = false`).
  - Else insert a locked `completed` `Habit` `TimeBlock` for `[started_at, finished_at]` (`linked_time_block_created = true`), then count all `completed` + future unlocked `planned` blocks for `linked_habit_id` inside `[week_start_utc, week_end_utc)`. While `count > habit.target_per_week`, delete the future unlocked `planned` block with the largest `start_at`.
  - Emit `SseEvent::ScheduleUpdated { changeset_id: None, summary_pt }`.
- **Auto-link habit helper** in `activate_workout_program`: when `req.linked_habit_id` is `None`, search active `RecurringHabit`s whose lowercased name contains `"academia"`, `"treino"`, or `"muscul"` and link the first match if any.
- Mount `/workouts/import-pdf` with `.layer(DefaultBodyLimit::max(64 * 1024 * 1024))` on that route only.

- [ ] **Step 4: Run integration tests + full Rust workspace test suite**

Run: `cargo test --workspace`
Expected: PASS (all new workout integration tests + all existing server/core tests pass; `routine-desktop` compiles cleanly).

- [ ] **Step 5: Commit**

```bash
git add crates/routine-server/src/workouts/service.rs crates/routine-server/src/workouts/mod.rs crates/routine-server/src/http/workouts.rs crates/routine-server/src/http/mod.rs crates/routine-server/tests/workouts_integration_test.rs
git commit -m "feat(workouts): add workout service, surgical habit sync, and HTTP API"
```

---

### Task 5: WhatsApp Daemon Reminders & Personal Agent Workout Tools

**Files:**
- Modify: `crates/routine-server/src/daemon/mod.rs:25-114`
- Modify: `crates/routine-server/src/agent/mod.rs` (tool specs, tool execution, system prompt snippet)
- Modify: `crates/routine-server/tests/workouts_integration_test.rs` (append daemon + agent tests)

**Interfaces:**
- Consumes: `RoutineService::workout_dashboard`, `Database::get_exercise_history`, `Database::list_tracked_exercise_summaries`.
- Produces:
  - Enriched WhatsApp morning briefing line (`🏋️ Na fila da academia: Semana {w} · Treino {code} ({title})`) when `active_program` exists and `workouts_this_week < weekly_target`.
  - Linked-habit reminder suppression when `trained_today == true`, and workout title enrichment when `trained_today == false`.
  - Agent tools: `get_workout_status` and `get_exercise_history` (`{ "exercise_query": string }`).

- [ ] **Step 1: Write failing tests in `crates/routine-server/tests/workouts_integration_test.rs`**

- `test_daemon_suppresses_gym_reminder_after_training_today_and_enriches_morning_briefing`:
  - With an active workout program linked to `Academia` habit:
    1. Morning briefing at configured `morning_briefing_time` includes `"Na fila da academia"` and `"Treino A"`.
    2. Upcoming `Academia` block reminder BEFORE training sends message containing `"Treino A"`.
    3. After finishing a workout today, a second upcoming `Academia` block reminder is suppressed (not sent to mock messenger).
- `test_agent_workout_tools_return_status_and_exercise_history`:
  - Invoke `PersonalAgent` with `MockLlm` emitting `ToolCall("get_workout_status")` and `ToolCall("get_exercise_history", {"exercise_query": "voador"})` → verify tool results contain the next queued workout and the logged exercise history JSON.

- [ ] **Step 2: Run new daemon & agent tests to verify failure**

Run: `cargo test -p routine-server --test workouts_integration_test daemon agent`
Expected: FAIL.

- [ ] **Step 3: Update `crates/routine-server/src/daemon/mod.rs` and `crates/routine-server/src/agent/mod.rs`**

- In `daemon::tick_once`: fetch `service.workout_dashboard().await.ok()` once per tick.
  - In upcoming block loop: if `b.kind == BlockKind::Habit` and `b.ref_id == active_program.linked_habit_id`: if `consistency.trained_today` → `continue` (suppress); else append `\n🏋️ Na fila: Semana {w} · Treino {code} — {title}` to the WhatsApp reminder text.
  - In morning briefing: if `active_program` is present and `next_workout` is present and `consistency.workouts_this_week < consistency.weekly_target`, append `\n🏋️ Na fila da academia: Semana {w} · Treino {code} ({title})`.
- In `agent/mod.rs`: register `get_workout_status` and `get_exercise_history` in `build_tool_specs()` and dispatch them in `execute_tool()`. Mention their availability in `build_system_prompt()`.

- [ ] **Step 4: Run tests**

Run: `cargo test --workspace`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/routine-server/src/daemon/mod.rs crates/routine-server/src/agent/mod.rs crates/routine-server/tests/workouts_integration_test.rs
git commit -m "feat(workouts): integrate workout queue with WhatsApp daemon and agent tools"
```

---

### Task 6: KMP Shared Workout Models, Helpers, API Client & Store

**Files:**
- Create: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/WorkoutModels.kt`
- Create: `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/WorkoutHelpersTest.kt`
- Modify: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/network/RoutineApiClient.kt`
- Modify: `mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/state/RoutineRepository.kt`

**Interfaces:**
- Produces in `com.pedro.routine.model` (`WorkoutModels.kt`):
  - `@Serializable` enums & DTOs matching `routine_core::workouts` JSON (`@SerialName` snake_case): `WorkoutProgramStatus`, `WorkoutMethod`, `WorkoutSessionStatus`, `WorkoutBlockStatus`, `WorkoutBlockAction`, `WorkoutProgram`, `WorkoutTemplate`, `WorkoutBlockExercise`, `WorkoutBlockWithExercises`, `WorkoutTemplateDetail`, `PreviousSetHint`, `WorkoutSetLog`, `WorkoutSessionExerciseDetail`, `WorkoutSessionBlockDetail`, `WorkoutSessionDetail`, `WorkoutConsistency`, `TrackedExerciseSummary`, `ExerciseHistoryPoint`, `ExerciseHistoryResponse`, `WorkoutDashboardResponse`, `WorkoutProgramPreview`, `WorkoutFinishSummary`, `WorkoutSessionSummary`.
  - Pure helper functions:
    - `fun parseDecimalWeight(input: String): Double?` (accepts `,` and `.`, trims whitespace, rejects `< 0.0` or NaN)
    - `fun formatWeightKg(weight: Double): String` (PT-BR clean formatting: `40` instead of `40.0`, `27,5` for halves)
    - `fun computeRestRemainingSeconds(endsAtEpochMs: Long?, nowEpochMs: Long): Long`
    - `fun selectActiveBlockIndex(blocks: List<WorkoutSessionBlockDetail>): Int` (first `PENDING` block by `queuePosition`, else last index)
    - `fun blockCompletedSetCount(block: WorkoutSessionBlockDetail): Int`
    - `fun canCompleteBlock(block: WorkoutSessionBlockDetail): Boolean` (`blockCompletedSetCount(block) >= 1`)
    - `fun isPartialWeightedBlock(block: WorkoutSessionBlockDetail): Boolean` (weighted block with `>= 1` checked set but fewer than total prescribed sets)
    - `enum class ExerciseChartMetric { MAX_WEIGHT, ESTIMATED_1RM, VOLUME }`
    - `fun extractChartSeries(points: List<ExerciseHistoryPoint>, metric: ExerciseChartMetric): List<Pair<String, Double>>`
- Produces on `RoutineApiClient`:
  - `workoutDashboard()`, `uploadWorkoutPdf(pdfBytes, fileName)`, `activateWorkoutProgram(id, startTemplateOrder, linkedHabitId)`, `updateWorkoutProgramSettings(id, currentTemplateOrder, linkedHabitId)`, `deleteWorkoutProgram(id)`, `exerciseHistory(canonicalKey)`, `startWorkoutSession(templateId, forceNew = false)`, `getWorkoutSession(id)`, `upsertWorkoutSet(sessionId, req)`, `deleteWorkoutSet(sessionId, setId)`, `applyWorkoutBlockAction(sessionId, blockId, action, skipReason = null)`, `finishWorkoutSession(sessionId, abandon = false, notes = "")`, `deleteWorkoutSession(sessionId)`.
- Produces on `RoutineUiState` & `RoutineStore`:
  - State fields: `workoutDashboard: WorkoutDashboardResponse?` (includes `activeSession` and `draftProgram`), `activeWorkoutSession: WorkoutSessionDetail?` (`null` when minimized; non-null opens the full-screen overlay), `isUploadingWorkoutPdf: Boolean`, `selectedExerciseHistory: ExerciseHistoryResponse?`, `editingCompletedSession: WorkoutSessionDetail?`, `workoutFinishSummary: WorkoutFinishSummary?`.
  - Store actions matching all API methods, plus `minimizeActiveWorkout()` (sets `activeWorkoutSession = null` while preserving `workoutDashboard.activeSession` so Today shows "Retomar") and `resumeActiveWorkout(sessionId)` (fetches `GET /sessions/{id}` and sets `activeWorkoutSession`), refreshing `workoutDashboard` inside `refreshAll()` and on `SseEvent.ScheduleUpdated`.

- [ ] **Step 1: Write failing KMP unit tests in `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/WorkoutHelpersTest.kt`**

Cover Review Focus #1 & #5:
- `parseDecimalWeightHandlesCommaDotAndInvalid`:
  - `"27,5"` → `27.5`, `" 40.25 "` → `40.25`, `"0"` → `0.0`, `""` → `null`, `"-10"` → `null`, `"abc"` → `null`.
- `formatWeightKgFormatsCleanPtBr`: `40.0` → `"40"`, `27.5` → `"27,5"`, `12.25` → `"12,25"`.
- `restTimerWallClockSurvivesBackgrounding`: `computeRestRemainingSeconds(endsAtEpochMs = 100_000L, nowEpochMs = 55_000L) == 45L`, and past end returns `0L`.
- `blockCompletionGateAndPartialDetection`:
  - Block with 0 checked sets → `canCompleteBlock == false`.
  - Block with 2 of 4 checked sets → `canCompleteBlock == true`, `isPartialWeightedBlock == true`.
  - Block with 4 of 4 checked sets → `canCompleteBlock == true`, `isPartialWeightedBlock == false`.
- `dashboardJsonRoundTripDeserialization`: decodes sample `/api/v1/workouts/dashboard` JSON payload via `RoutineJson` verifying snake_case enum & field mappings.

- [ ] **Step 2: Run KMP JVM test to verify failure**

Run: `cd mobile-kmp && ./gradlew :shared:jvmTest --tests com.pedro.routine.WorkoutHelpersTest`
Expected: FAIL (classes not defined yet).

- [ ] **Step 3: Implement `WorkoutModels.kt`, extend `RoutineApiClient.kt`, and extend `RoutineRepository.kt`**

- Add a dedicated `uploadClient` (or per-request `timeout { requestTimeoutMillis = 180_000; socketTimeoutMillis = 180_000 }`) on `uploadWorkoutPdf` so uploading a 38 MB PDF over Tailscale never hits the 60s default timeout.
- In `RoutineStore`:
  - `refreshAll()` fetches `overview()`, `chatHistory()`, and `workoutDashboard()` (degrading gracefully if workouts returns empty/null). If `workoutDashboard.activeSession != null` and `activeWorkoutSession == null`, keep `workoutDashboard.activeSession` ready so `TodayScreen` shows **"Retomar treino"**.
  - `upsertWorkoutSet(...)` applies an optimistic update to `activeWorkoutSession` (or `editingCompletedSession`) immediately and reconciles with server response (reverting + showing error banner on network failure).

- [ ] **Step 4: Run KMP shared tests**

Run: `cd mobile-kmp && ./gradlew :shared:jvmTest`
Expected: PASS (all existing shared tests + `WorkoutHelpersTest` pass).

- [ ] **Step 5: Commit**

```bash
git add mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/model/WorkoutModels.kt mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/WorkoutHelpersTest.kt mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/network/RoutineApiClient.kt mobile-kmp/shared/src/commonMain/kotlin/com/pedro/routine/state/RoutineRepository.kt
git commit -m "feat(mobile-shared): add workout models, helpers, API client, and store actions"
```

---

### Task 7: Guided Block-by-Block `WorkoutSessionScreen` (Mobile UI)

**Files:**
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/theme/RoutineIcons.kt`
- Create: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WorkoutSessionScreen.kt`

**Interfaces:**
- Consumes: `WorkoutSessionDetail`, `WorkoutSessionBlockDetail`, `WorkoutFinishSummary`, `parseDecimalWeight`, `formatWeightKg`, `computeRestRemainingSeconds`, `selectActiveBlockIndex`, `canCompleteBlock`, `isPartialWeightedBlock`, `RoutineTheme` tokens (`tactileCard`, `ExpressiveActionButton`, `TactileCircleIconButton`, `tabularMono`).
- Produces:
  ```kotlin
  @Composable
  fun WorkoutSessionScreen(
      session: WorkoutSessionDetail,
      finishSummary: WorkoutFinishSummary?,
      platformBackHandler: @Composable (enabled: Boolean, onBack: () -> Unit) -> Unit = { _, _ -> },
      onMinimize: () -> Unit,
      onUpsertSet: (exerciseId: String, setNumber: Int, weightKg: Double?, reps: Int?, note: String, completed: Boolean) -> Unit,
      onDeleteSet: (setId: String) -> Unit,
      onBlockAction: (blockId: String, action: WorkoutBlockAction, skipReason: String?) -> Unit,
      onFinishSession: (abandon: Boolean, notes: String) -> Unit,
      onDismissFinishSummary: () -> Unit,
  )
  ```

- [ ] **Step 1: Add workout vector icons to `RoutineIcons.kt` and implement `WorkoutSessionScreen.kt`**

Exact UX & behavioral requirements from Spec §6.2:
- **System Back & Minimize:** Intercepts `platformBackHandler` and top-left `[↓]` button to call `onMinimize()` (never accidentally discards the active workout; session stays `in_progress`).
- **Top Bar:**
  - Minimize button, live wall-clock session duration (`mm:ss` in `tabularMono`), tappable **Rest Timer pill** (`[⏱ 90s]` / live countdown using `computeRestRemainingSeconds`, opening a compact preset sheet: `45s / 60s / 90s / 2min / 3min` + toggle *"Iniciar descanso ao marcar série"*), and **`Mapa X/Y`** button opening the full workout map sheet.
- **Segmented Block Progress Strip:** 1 pill per block ordered by `queuePosition` (`completed` = success green, active = primary accent, `pending` = muted track, `skipped` = tertiary amber) + label `Bloco N de M`.
- **Active Block Card (`tactileCard`, scrollable center viewport):**
  - Method pill (`BI-SET`, `DROP-SET`, `6 PESADAS 12 LEVES`, `PIRÂMIDE`, `AQUECIMENTO`, `ABDOMINAL`, `META DE REPETIÇÕES`).
  - For each exercise in the block (2 exercises rendered cleanly together in `BI-SET`):
    - Title + target prescription (`4 × 15`, `4 × 6 pesadas + 12 leves`, etc.) + **1-tap `Vídeo` pill** (when `videoUrl != null`, calls `LocalUriHandler.current.openUri(videoUrl)`).
    - If `isWeighted`: Hevy-style set table (`SÉRIE | ANTERIOR | KG | REPS | ✓`), pre-filling editable inputs from matching `previousSets` (falling back to previous row or `targetRepsText` leading int). Checking `✓` parses via `parseDecimalWeight` and calls `onUpsertSet(..., completed = true)` immediately (and starts rest timer if auto-start enabled). Shows subtle `PR!` chip on sets with `isPr == true`, optional inline note toggle per exercise, and `+ Adicionar série` button (plus delete icon on unchecked/extra sets).
    - If `!isWeighted`: compact set-check pills (`Concluir · Mobilidade` / `Série 1`, `Série 2`) with optional *"Adicionar carga"* toggle.
- **Bottom Anti-Skip Action Bar:**
  - `Fazer depois` → calls `onBlockAction(block.id, WorkoutBlockAction.DEFER, null)`.
  - `Pular` → opens confirmation sheet *"Faltam X blocos para 100%. Quer mover para o final ou pular mesmo?"* with primary **`Mover para o final`** (`DEFER`) and secondary skip reason chips (`Sem tempo`, `Fadiga/desconforto`, `Outro` → `SKIP`).
  - `Próximo bloco →` (or `Finalizar Treino` on last pending block):
    - If `!canCompleteBlock(block)` (0 sets checked): disabled visual hint / snackbar *"Marque ao menos 1 série, ou escolha Fazer depois / Pular"*.
    - If `isPartialWeightedBlock(block)`: opens inline confirmation *"Você marcou K de N séries — continuar ou fechar o bloco assim?"* (`Continuar séries` vs. `Fechar com K séries`).
    - Otherwise calls `onBlockAction(block.id, WorkoutBlockAction.COMPLETE, null)` (never auto-checking unchecked sets).
- **Workout Map Sheet:** Lists all blocks with status chips; tap any block to jump focus to it, or reopen a skipped block (`REOPEN`); includes `Finalizar Treino` action (if pending blocks remain, lists their exact names with primary **`Fazer os que faltam`** and secondary **`Encerrar parcial (X/Y)`**, plus a subtle `Descartar treino` option with confirmation).
- **Finish Summary Sheet:** Renders when `finishSummary != null`, showing `7/7 · 100% Treino Completo!` (green) or honest `5/7 · Treino parcial (2 pulados)` (amber), duration, total volume kg, PR count, weekly progress (`2/3 na semana`), and `Hábito Academia concluído ✓` badge when `linkedHabitCompleted == true`.

- [ ] **Step 2: Verify Compose compilation for Android**

Run: `cd mobile-kmp && ./gradlew :composeApp:compileDebugKotlinAndroid`
Expected: PASS (zero compile errors or warnings in `WorkoutSessionScreen.kt` and `RoutineIcons.kt`).

- [ ] **Step 3: Commit**

```bash
git add mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/theme/RoutineIcons.kt mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WorkoutSessionScreen.kt
git commit -m "feat(mobile-ui): implement guided block-by-block WorkoutSessionScreen"
```

---

### Task 8: `Planos → Treinos` Hub, Canvas Progression Chart, Post-Finish Editor & `TodayScreen` Wiring

**Files:**
- Create: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WorkoutsTabContent.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/TodayScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/ProjectsAndCoursesScreen.kt`
- Modify: `mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt`
- Modify: `mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/MainActivity.kt`
- Modify: `mobile-kmp/composeApp/src/iosMain/kotlin/com/pedro/routine/ui/MainViewController.kt`

**Interfaces:**
- Consumes: `RoutineUiState` workout fields, `RoutineStore` workout actions, `WorkoutSessionScreen`, `extractChartSeries`, `formatWeightKg`, `parseDecimalWeight`.
- Produces:
  - `enum class PdfPickTarget { TIMETABLE, WORKOUT }` in `RoutineApp.kt` (passed to `onRequestPdfPick: (target: PdfPickTarget, hint: String?) -> Unit` across `MainActivity.kt` and `MainViewController.kt`).
  - `WorkoutsTabContent(...)` composable mounted as Tab index `3` (`Treinos`) inside `ProjectsAndCoursesScreen.kt`.
  - Compact **"Próximo Treino"** / **"Retomar Treino em Andamento"** bento card on `TodayScreen.kt` + launching workout session when tapping Focus on a `TimeBlock` matching `activeProgram.linkedHabitId`.

- [ ] **Step 1: Implement `WorkoutsTabContent.kt`**

Include all 6 sections from Spec §6.1:
1. **Empty / Draft Import Review Card:**
   - When `workoutDashboard?.draftProgram != null`: displays extracted stats (`totalWeeks`, `totalTemplates`, `totalBlocks`, `youtubeLinksCount`, `warnings`), starting week/workout selector, linked habit picker (auto-preselecting matched `Academia` habit), **`Ativar Ficha`**, and **`Descartar`**.
   - When no `activeProgram` and no draft: clean empty state with **`Importar PDF do Time Híbrido`** button (`onPickWorkoutPdf`).
2. **Consistência Bento Row (2 columns):** `Esta semana (X/Y)` + `Conclusão 30d (%)`, and `Sequência 100% (N treinos)` + last session volume.
3. **Programa Atual (Semanas 1–12):** Horizontal week chip selector (`Sem 1..N`, defaulting to `activeProgram.currentWeek`), rendering `Treino A / B / C` tactile cards with muscle title, block count, `"Próximo"` badge, and 1-tap **`Iniciar`**.
4. **Evolução de Carga:** Searchable/filterable list of `trackedExercises` (last weight, PR badge, delta `+2,5 kg`). Tapping calls `onLoadExerciseHistory(canonicalKey)` and opens the **Exercise Progression Bottom Sheet**:
   - Metric toggle pills: `Carga máx` | `1RM est.` | `Volume` (`ExerciseChartMetric`).
   - Custom Compose **`Canvas` line chart** drawing smooth polyline, subtle vertical gradient area fill, tapped/latest point callout bubble, and min/max `tabularMono` Y-axis labels (handles 0, 1, or N data points gracefully without division-by-zero!).
   - Scrollable session-by-session set history below the chart.
5. **Histórico Recente + Post-Finish Detail/Edit/Delete Sheet:**
   - Lists `recentSessions` with date, title, duration, volume, PR badge, and explicit completion pill (`7/7 · 100%` green vs. `5/7 · 2 pulados` amber).
   - Tapping a session loads `editingCompletedSession` (`GET /api/v1/workouts/sessions/{id}`) and opens a bottom sheet where Pedro can edit `kg`/`reps`/`nota` on any set (`PUT .../sets`) or **`Excluir treino`** (`DELETE .../sessions/{id}`, with confirmation dialog warning that PRs and linked habit block will be recalculated).
6. **Gerenciar Ficha:** Compact controls to import a new PDF, change linked `RecurringHabit`, or adjust current week/next workout cursor.

- [ ] **Step 2: Wire `TodayScreen.kt`, `ProjectsAndCoursesScreen.kt`, `RoutineApp.kt`, `MainActivity.kt`, and `MainViewController.kt`**

- `TodayScreen.kt`:
  - Render **"Retomar Treino em Andamento"** banner card at top if `workoutDashboard?.activeSession != null` (1-tap resume).
  - Else if `workoutDashboard?.nextWorkout != null`: render compact **"Próximo Treino"** bento card right below the Hero Focus Card (`Semana X · Treino A`, muscle title, weekly progress pill, `Começar` CTA button — works anytime regardless of scheduled blocks).
  - When tapping Focus on any `TimeBlock` where `block.kind == BlockKind.HABIT && block.refId == activeProgram?.linkedHabitId`, call `onStartNextWorkout()` instead of opening generic `FocusSessionScreen`.
- `ProjectsAndCoursesScreen.kt`:
  - Expand `SegmentedPillTabs` from `listOf("Projetos", "Hábitos", "Aulas")` to `listOf("Projetos", "Hábitos", "Aulas", "Treinos")` (clamp `initialTab` to `0..3`) and render `WorkoutsTabContent` on index `3`.
- `RoutineApp.kt`, `MainActivity.kt`, `MainViewController.kt`:
  - Introduce `PdfPickTarget` (`TIMETABLE`, `WORKOUT`) so `MainActivity.handlePickedPdf` routes to `store.uploadPdfTimetable(...)` or `store.uploadWorkoutPdf(...)` cleanly.
  - Render full-screen `WorkoutSessionScreen` overlay in `RoutineApp.kt` whenever `state.activeWorkoutSession != null || state.workoutFinishSummary != null` (hiding `FloatingDock` and handling Back cleanly).

- [ ] **Step 3: Build & test entire project (Rust + KMP shared tests + Android APK)**

Run:
```bash
cargo test --workspace && cd mobile-kmp && ./gradlew :shared:jvmTest :androidApp:assembleDebug
```
Expected: PASS (all Rust tests, KMP shared tests, and Android Debug APK build succeed cleanly with zero errors).

- [ ] **Step 4: Commit**

```bash
git add mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/WorkoutsTabContent.kt mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/TodayScreen.kt mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/screens/ProjectsAndCoursesScreen.kt mobile-kmp/composeApp/src/commonMain/kotlin/com/pedro/routine/ui/RoutineApp.kt mobile-kmp/androidApp/src/main/kotlin/com/pedro/routine/android/MainActivity.kt mobile-kmp/composeApp/src/iosMain/kotlin/com/pedro/routine/ui/MainViewController.kt
git commit -m "feat(mobile-ui): add Planos Treinos hub, load progression chart, and Today workout card"
```
