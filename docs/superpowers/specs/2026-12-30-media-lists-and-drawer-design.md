# Media Lists (Ler / Ouvir / Assistir) & Scaled Perspective Drawer Navigation

**Date:** 2026-12-30
**Scope:** Backend (`crates/routine-core`, `crates/routine-server`) + Mobile KMP (`mobile-kmp/shared`, `mobile-kmp/composeApp`). Desktop (`crates/routine-desktop`) is out of scope for UI and must continue compiling cleanly with zero breaking changes.

---

## 1. Intent & Why

Pedro frequently comes across books, podcasts, videos, articles, and movies he wants to read, listen to, or watch later. Standard bookmarking or "watch later" lists fail because they strip away **context**: weeks later, a bare title no longer tells him *why* he cared about it.

This feature introduces a lean personal consumption queue (**Listas**) where every saved item carries the **reason why it was added**. The core payoff is conversational recommendation across all his AI agents (in-app chat, WhatsApp, and external Claude/ChatGPT/Gemini clients connected over MCP): when Pedro asks *"quero ler um livro que trata sobre X questão"*, any agent can inspect his active list and recommend the best matches based on his own saved reasons.

In parallel, the mobile app has grown into three distinct domains — **Planos** (Projetos, Hábitos, Aulas), **Academia** (Treinos), and now **Listas** (Ler, Ouvir, Assistir). Cramming all of them as sub-tabs inside `Planos` no longer scales. This design introduces a **scaled perspective slide-out drawer** (the active screen shifts right and scales down over the drawer backdrop) to cleanly separate the three domains, while keeping **Hoje (Home)** as the unified hub referencing all three and streamlining the bottom dock to the 3 daily-driver destinations (`Hoje`, `Semana`, `Agente`) plus the global `+` quick-add button.

---

## 2. Goals, Non-Goals, and Anti-Goals

### Goals
1. **Lean Consumption Queue Backend (`routine-core`, `routine-server`):**
   - SQLite persistence (`0004_media_items.sql`) storing `title`, `kind` (`read` | `listen` | `watch`), required `reason`, optional `url`, optional `tags`, and `status` (`queued` | `in_progress` | `done`) with timestamps.
   - Authenticated REST endpoints under `/api/v1/media` with real-time SSE sync to mobile clients.
2. **Universal Agent & MCP Retrieval (`PersonalAgent`, WhatsApp, `/mcp`):**
   - Expose 4 shared tools in `build_tool_specs()`: `add_media_item`, `list_media_items`, `update_media_item`, and `delete_media_item`.
   - Enable semantic recommendations by returning active items (with full `title`, `reason`, `tags`, `url`, and `status`) so the calling LLM matches Pedro's question semantically against his reasons rather than relying solely on rigid keyword matches.
   - Add a zero-LLM deterministic command (`listas`, `/listas`, `fila`, `/fila`) in `PersonalAgent` for quick WhatsApp/chat inspection.
3. **Scaled Perspective Drawer & Lean Mobile Navigation (`mobile-kmp`):**
   - Custom `PerspectiveDrawerScaffold` in `commonMain`: the drawer menu lives behind the active screen; opening it springs the active screen to the right, scales it down (`0.84x`), adds rounded corners (`28.dp`) and soft elevation shadow, with interactive edge-drag + `☰` button + tap-to-close scrim + back-button handling.
   - Drawer cleanly separates `Hoje` (Home), the 3 domains (`Planos`, `Academia`, `Listas`), and `Ajustes` in the footer.
   - Lean 3-tab `FloatingDockBar` (`Hoje`, `Semana`, `Agente`) + detached `+` button (`QuickAddSheet`).
   - `Planos` returns to 3 clean sub-tabs (`Projetos`, `Hábitos`, `Aulas`); `Academia` becomes a dedicated top-level `WorkoutsScreen` reusing `WorkoutsTabContent`.
   - `Hoje` (Home) retains its existing references to `Planos` and `Academia` (Próximo Treino) and adds a compact **Listas** reference card.
4. **Dedicated `MediaListsScreen` & Fast Capture:**
   - Dedicated `Listas` screen with category filters (`Todos`, `Ler`, `Ouvir`, `Assistir`), `Ativos / Concluídos` switch, instant local search, reason-forward cards, clickable links, 1-tap status progression, create/edit/delete sheet, and a 1-tap **"Pedir recomendação"** shortcut to `Agente`.
   - Fast capture tab **`Lista`** added directly inside `QuickAddSheet` (`+`) so items can be saved from any screen in seconds.

### Non-Goals
- **No Desktop UI** (`crates/routine-desktop` stays unchanged except keeping workspace compilation green).
- **No rich media diary fields** in v1: no author/creator column, no sub-type taxonomy (book vs. article vs. podcast vs. movie), no 1–5 star ratings, and no post-consumption review notes (explicitly excluded in favor of a lean queue).
- **No Android Share Sheet (`ACTION_SEND`)** integration in v1.
- **No vector database or external embedding API** for search/recommendations.
- **No server-side URL metadata scraping** (no automatic OpenGraph/HTML fetching on save; user or agent supplies title and reason directly).
- **No automatic calendar/scheduler blocking** (media items do not generate `TimeBlock`s or trigger `reschedule_horizon`).

### Anti-Goals
- Allowing items to be saved without a `reason` (defeats the entire purpose of contextual agent recommendations).
- Guiding agents to use overly narrow SQL substring queries when recommending — which would miss conceptual matches (e.g., searching `"ansiedade"` and missing a book whose reason says `"lidar com estresse e foco"`).
- Breaking `ScheduleOverview` or `SseEvent` serialization/matching in `crates/routine-desktop`.
- Letting the drawer intercept taps on the scaled-down screen (causing accidental actions) or appear above full-screen immersive overlays (`FocusSessionScreen`, `WorkoutSessionScreen`, `SettingsScreen`).

---

## 3. Constraints

- **Backend stack:** Rust 2024 edition (`routine-core`, `routine-server`), Axum 0.8, SQLx 0.8 (SQLite WAL), Tokio, single-binary Docker deployment.
- **Desktop compatibility:** `crates/routine-desktop` exhaustively matches `routine_core::api::SseEvent` and deserializes `ScheduleOverview`. Keep `ScheduleOverview` and `SseEvent` enum variants unchanged (emit `SseEvent::ScheduleUpdated { changeset_id: None, summary_pt }` on media mutations, following the existing `workouts` pattern).
- **Mobile stack:** Kotlin Multiplatform (`mobile-kmp/shared`, `mobile-kmp/composeApp`, `mobile-kmp/androidApp`), Compose Multiplatform `1.10.3`, Material3, `kotlinx-datetime`, Ktor client. All new UI and state code must live in `commonMain` (Android + iOS compatible).
- **Visual language:** Follow the existing "Airy Tactile Bento" design system (`RoutineTheme`, `tactileCard`, `ExpressiveSprings`, `SegmentedPillTabs`, `RoutineIcons`, `Plus Jakarta Sans` + `JetBrains Mono` tabular numerals) with full Dark (default) and Light mode parity. All user-facing copy in natural Brazilian Portuguese (PT-BR).

---

## 4. Approaches Considered

### 4.1 Agent Recommendation Strategy
| Approach | Summary | Trade-offs |
|---|---|---|
| **LLM-First Structured Retrieval** *(Chosen)* | `list_media_items` returns active items (filtered optionally by `kind` and `status`, with full `title`, `reason`, `tags`, `url`) so the calling LLM (built-in agent or external MCP client) ranks and recommends semantically. Optional `query` substring filter remains available for explicit lookup. | Zero extra infrastructure, zero embedding API cost/latency, works identically for Claude/ChatGPT/Gemini via MCP and built-in Gemini/OpenAI-compat agent, excels at nuanced personal queues up to hundreds of items. |
| **Embeddings / Vector Search** | Compute and store embeddings per item on save; embed user query on search. | Unnecessary operational complexity, external embedding dependency/cost, and overkill for a personal queue of tens to a few hundred items. |

### 4.2 Mobile Navigation & Placement
| Approach | Summary | Trade-offs |
|---|---|---|
| **Scaled Perspective Drawer (3 domains) + Lean 3-tab Dock** *(Chosen)* | Backdrop drawer separates `Hoje`, `Planos` (`Projetos · Hábitos · Aulas`), `Academia` (Treinos), `Listas` (`Ler · Ouvir · Assistir`), and `Ajustes`; active screen slides right and scales down (`0.84x`) with rounded corners over the drawer. Bottom dock holds `Hoje`, `Semana`, `Agente` + `+`. Home keeps reference cards to all 3 domains. | Cleanly scales the app's growing domain footprint without crowding `Planos` or the bottom dock; gives `Academia` and `Listas` first-class space; feels cohesive with M3 Expressive spring physics. Navigating to `Planos` takes a drawer open or a tap on a Home card instead of a permanent dock pill. |
| **5th Sub-Tab in `Planos` (+ optional Android Share)** | Keep 4-tab dock (`Hoje`, `Semana`, `Planos`, `Agente`) and add `Lista` as a scrollable 5th tab inside `Planos`. | Minimal navigation refactor, but `Planos` becomes a catch-all drawer for unrelated domains (`Treinos`, `Aulas`, `Listas`). |
| **5th Icon in `FloatingDockBar`** | Keep `Planos` at 4 tabs and add `Lista` directly to the bottom dock (`5 tabs + `+` button`). | 1-tap access, but crowds the floating pill dock on compact phones and still leaves `Treinos` buried inside `Planos`. |
| **Drawer + Keeping `Planos` in Bottom Dock** | Put all 3 areas in the drawer while leaving `Planos` as a 4th dock icon. | Preserves 1-tap `Planos` access, but duplicates `Planos` across both drawer and dock, breaking symmetry with `Academia` and `Listas`. |

**Decision:** Pedro selected the **lean queue model**, **Backend + Mobile KMP scope**, and the **Scaled Perspective Drawer separating Planos, Academia, and Listas + Lean 3-tab Dock (`Hoje`, `Semana`, `Agente` + `+`)**.

---

## 5. Backend Architecture & Domain Design

### 5.1 Shared Core Models (`crates/routine-core/src/media.rs`)

Export `pub mod media;` from `crates/routine-core/src/lib.rs` (and re-export key types if helpful).

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Read,   // "read"   — Ler
    Listen, // "listen" — Ouvir
    Watch,  // "watch"  — Assistir
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaStatus {
    Queued,     // "queued"      — Na fila
    InProgress, // "in_progress" — Em andamento
    Done,       // "done"        — Concluído
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaItem {
    pub id: Uuid,
    pub kind: MediaKind,
    pub title: String,
    pub reason: String,
    pub url: Option<String>,
    pub tags: Vec<String>,
    pub status: MediaStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaCounts {
    pub total_active: usize,  // queued + in_progress
    pub in_progress: usize,
    pub active_read: usize,   // queued + in_progress with kind == read
    pub active_listen: usize, // queued + in_progress with kind == listen
    pub active_watch: usize,  // queued + in_progress with kind == watch
    pub done: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaListResponse {
    pub items: Vec<MediaItem>,
    pub counts: MediaCounts,
}
```

**Request DTOs & Validation (`crates/routine-core/src/media.rs`):**
- `CreateMediaItemRequest`:
  - `kind: MediaKind`
  - `title: String` (trimmed; required non-empty; max 200 chars)
  - `reason: String` (trimmed; required non-empty; max 2000 chars)
  - `url: Option<String>` (trimmed; empty string normalized to `None`; if `Some`, must start with `http://` or `https://` and max 1000 chars)
  - `tags: Vec<String>` (`#[serde(default)]`; each trimmed, lowercased, empty entries removed, deduplicated preserving order, max 10 tags, each max 40 chars)
  - `status: Option<MediaStatus>` (defaults to `MediaStatus::Queued`)
- `UpdateMediaItemRequest`:
  - `kind: Option<MediaKind>`
  - `title: Option<String>` (if `Some`, same non-empty + max 200 validation)
  - `reason: Option<String>` (if `Some`, same non-empty + max 2000 validation)
  - `url: Option<String>` (if `None` -> keep existing; if `Some("")` or whitespace-only -> clear to `None`; if `Some(non_empty)` -> validate `http://`/`https://` and set)
  - `tags: Option<Vec<String>>` (if `Some`, replaces tags after normalization)
  - `status: Option<MediaStatus>`
- Status transition rules (applied consistently in service/DB layer):
  - When `status` becomes `Done`: set `completed_at = existing.completed_at.or(Some(now))`.
  - When `status` is `Queued` or `InProgress`: set `completed_at = None`.
  - On creation with `status == Done`: set `completed_at = Some(now)`.
  - Every mutation updates `updated_at = now`.

### 5.2 SQLite Schema (`crates/routine-server/migrations/0004_media_items.sql`)

```sql
CREATE TABLE IF NOT EXISTS media_items (
    id TEXT PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL,            -- 'read' | 'listen' | 'watch'
    title TEXT NOT NULL,
    reason TEXT NOT NULL,
    url TEXT NULL,
    tags_json TEXT NOT NULL DEFAULT '[]',
    status TEXT NOT NULL DEFAULT 'queued', -- 'queued' | 'in_progress' | 'done'
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    completed_at TEXT NULL
);

CREATE INDEX IF NOT EXISTS idx_media_items_status_kind_created
    ON media_items(status, kind, created_at DESC);
```

### 5.3 Database & Service Layer (`crates/routine-server/src/db/media.rs`)

Expose methods on `Database`:
- `insert_media_item(&self, item: &MediaItem) -> Result<()>`
- `get_media_item(&self, id: Uuid) -> Result<Option<MediaItem>>`
- `list_media_items(&self, kind: Option<MediaKind>, status_filter: MediaStatusFilter, query: Option<&str>, limit: Option<usize>) -> Result<Vec<MediaItem>>`
  - `MediaStatusFilter`: `Active` (`queued` + `in_progress`), `Queued`, `InProgress`, `Done`, `All`.
  - **Ordering:**
    - Active/All list: `in_progress` first (`CASE status WHEN 'in_progress' THEN 0 WHEN 'queued' THEN 1 ELSE 2 END`), then for active statuses `created_at DESC`, and for `done` `COALESCE(completed_at, updated_at) DESC`.
  - **Query matching (`q`):** Case-insensitive substring match against `title`, `reason`, and serialized tags (diacritic-insensitive normalization optional/nice-to-have in Rust filtering since personal lists are small).
- `compute_media_counts(&self) -> Result<MediaCounts>` (computed over all rows in `media_items` regardless of the active query filter, so UI badges always stay accurate).
- `update_media_item(&self, id: Uuid, updated: &MediaItem) -> Result<bool>`
- `delete_media_item(&self, id: Uuid) -> Result<bool>`

Add thin helper methods on `RoutineService` (e.g. `create_media_item`, `list_media_items`, `update_media_item`, `delete_media_item`) that apply validation, timestamps, DB writes, and emit `SseEvent::ScheduleUpdated { changeset_id: None, summary_pt }` on every create/update/delete so mobile clients sync immediately when an item is modified via WhatsApp, in-app Agent, or MCP.

### 5.4 HTTP API (`crates/routine-server/src/http/media.rs`)

Mounted under `/api/v1/media` (protected by existing `bearer_auth` middleware):

| Method | Path | Behavior |
|---|---|---|
| `GET` | `/api/v1/media` | Query params: `kind` (`read\|listen\|watch`), `status` (`active\|queued\|in_progress\|done\|all`, default `all`), `q` (optional search string), `limit` (optional `1..=500`). Returns `200 OK` with `MediaListResponse { items, counts }`. |
| `POST` | `/api/v1/media` | Body: `CreateMediaItemRequest`. Validates non-empty `title` and `reason` (returns `400 Bad Request` on invalid input). Returns `200 OK` with created `MediaItem`. |
| `PATCH` | `/api/v1/media/{id}` | Body: `UpdateMediaItemRequest`. Partial update; returns `404 Not Found` if `id` does not exist, `400 Bad Request` on invalid fields, `200 OK` with updated `MediaItem`. |
| `DELETE` | `/api/v1/media/{id}` | Returns `200 OK` with `{ "deleted": true\|false }`. |

### 5.5 Agent, WhatsApp & MCP Tools (`agent/mod.rs` & `mcp/mod.rs`)

Add 4 tools to `build_tool_specs()` (automatically exposed to in-app `PersonalAgent`, WhatsApp WAHA webhook, and `/mcp`):

1. **`add_media_item`**
   - Parameters: `kind` (`"read" | "listen" | "watch"`, required), `title` (string, required), `reason` (string, required — *"Motivo pelo qual o usuário quer ler/ouvir/assistir este item"*), `url` (string, optional), `tags` (array of strings, optional), `status` (`"queued" | "in_progress" | "done"`, optional, default `"queued"`).
   - Behavior: Validates and creates item via `RoutineService`, emits SSE, returns `{ "item": MediaItem }`.
   - Tool description instructs the agent to infer helpful concise tags if none are given and always preserve a clear, meaningful `reason` (never empty).

2. **`list_media_items`**
   - Parameters: `kind` (`"read" | "listen" | "watch"`, optional), `status` (`"active" | "queued" | "in_progress" | "done" | "all"`, optional, default `"active"`), `query` (string, optional), `limit` (integer `1..=200`, optional, default `100`).
   - Behavior: Returns `MediaListResponse` (`items` + `counts`).
   - **Critical tool description for recommendations:** Explicitly instructs any LLM: *"Lista a fila pessoal de coisas para ler, ouvir ou assistir com o motivo (`reason`) de cada item. Quando o usuário pedir uma recomendação sobre um tema/questão (ex.: 'quero um livro sobre X'), filtre apenas por `kind` (se especificado) e deixe `query` vazio para receber todos os itens ativos e escolher semanticamente pelos motivos (`reason`). Use `query` apenas para busca exata de um título ou tag específico."*

3. **`update_media_item`**
   - Parameters: `item_id` (UUID string, required), optional `kind`, `title`, `reason`, `url` (empty string `""` removes link), `tags`, `status`.
   - Behavior: Updates item via `RoutineService`, emits SSE, returns `{ "item": MediaItem }`.

4. **`delete_media_item`**
   - Parameters: `item_id` (UUID string, required).
   - Behavior: Deletes item via `RoutineService`, emits SSE, returns `{ "deleted": bool }`.

**System Prompt & MCP Instructions Updates:**
- In `PersonalAgent::build_system_prompt()`:
  - Add Rule 10: explain that for saving/recommending/updating books, articles, podcasts, videos, movies, or music to read/listen/watch, always use `add_media_item`, `list_media_items`, `update_media_item`, `delete_media_item`, never losing the `reason`, and call `list_media_items` without a narrow `query` when recommending by topic.
  - Add a compact 1-line summary in `ESTADO ATUAL`: `Listas (Ler/Ouvir/Assistir): X ativos (Y em andamento — Ler: a, Ouvir: b, Assistir: c)`.
- In `mcp/mod.rs` (`initialize` instructions):
  - Append a sentence noting the personal reading/listening/watching queue tools (`add_media_item`, `list_media_items`, `update_media_item`, `delete_media_item`) and the semantic recommendation pattern.
- In `try_handle_deterministic_command()`:
  - Add zero-LLM command matching `listas | /listas | lista | /lista | fila | /fila`: replies with up to 20 active items formatted clearly (`• [Ler · Em andamento] Título — motivo...`) plus overflow note if more exist. Update `/ajuda` text to include `listas`.

---

## 6. Mobile KMP Architecture & UI Design

### 6.1 Shared State & Networking (`mobile-kmp/shared`)

- **New file `model/MediaModels.kt`:**
  - `enum class MediaKind` (`READ`, `LISTEN`, `WATCH`) with `@SerialName("read" | "listen" | "watch")` and PT-BR labels (`"Ler"`, `"Ouvir"`, `"Assistir"`).
  - `enum class MediaStatus` (`QUEUED`, `IN_PROGRESS`, `DONE`) with `@SerialName("queued" | "in_progress" | "done")` and PT-BR labels (`"Na fila"`, `"Em andamento"`, `"Concluído"`).
  - `@Serializable data class MediaItem`, `MediaCounts`, `MediaListResponse`, `CreateMediaItemRequest`, `UpdateMediaItemRequest`.
  - Pure helper functions (tested in `commonTest`):
    - `filterMediaItems(items, kindFilter, showDone, query)`
    - `parseTagsInput(raw: String): List<String>`
    - `formatTagsInput(tags: List<String>): String`
    - `buildMediaHomeHighlight(items: List<MediaItem>, counts: MediaCounts): MediaHomeSummary`
- **`network/RoutineApiClient.kt`:**
  - `listMediaItems(kind: MediaKind? = null, status: String = "all", query: String? = null): MediaListResponse`
  - `createMediaItem(req: CreateMediaItemRequest): MediaItem`
  - `updateMediaItem(id: String, req: UpdateMediaItemRequest): MediaItem`
  - `deleteMediaItem(id: String): Boolean`
- **`state/RoutineRepository.kt`:**
  - Add `mediaItems: List<MediaItem> = emptyList()`, `mediaCounts: MediaCounts = MediaCounts()` to `RoutineUiState`.
  - `refreshAll()` fetches `client.listMediaItems(status = "all")` via `runCatching` alongside `overview` and `workoutDashboard`.
  - Add `inFlightMedia = InFlightGuard()` and store actions:
    - `createMediaItem(kind, title, reason, url, tags)`
    - `updateMediaItem(id, kind, title, reason, url, tags, status)`
    - `setMediaItemStatus(id, newStatus)` (fast 1-tap progression)
    - `deleteMediaItem(id)`
  - Each mutation refreshes the media list and shows a concise `BannerFeedback` (e.g., `"Salvo na lista de leitura."`, `"Marcado como concluído."`).

### 6.2 Navigation Architecture & Scaled Perspective Drawer (`mobile-kmp/composeApp`)

#### Destinations & Bottom Dock
Replace `MobileDestination` with two clean concepts in `RoutineApp.kt`:
- `AppDestination`:
  - `TODAY("Hoje")`
  - `WEEK("Semana")`
  - `AGENT("Agente")`
  - `PLANS("Planos")`
  - `WORKOUTS("Academia")`
  - `LISTS("Listas")`
- `DockDestination` (the 3 daily-driver items rendered in `FloatingDockBar`):
  - `TODAY`, `WEEK`, `AGENT` (plus the detached `+` quick-add circle button).
  - When `currentDestination` is `PLANS`, `WORKOUTS`, or `LISTS`, `FloatingDockBar` renders with `selected = null` (all 3 pills neutral, no false highlight), allowing instant 1-tap return to `Hoje`, `Semana`, or `Agente`, and keeping `+` always reachable.

#### Scaled Perspective Slide-Out Drawer (`ui/components/PerspectiveDrawerScaffold.kt`)
```text
┌────────────────────────────────────────────────────────┐
│  [Backdrop Drawer]             ╭─────────────────────╮ │
│                                │                     │ │
│  Routine                       │   Active Screen     │ │
│  ● Online                      │   (scaled 0.84x,    │ │
│                                │    rounded 28.dp,   │ │
│  [ Hoje ]                      │    shifted right,   │ │
│                                │    elevated card)   │ │
│  ÁREAS                         │                     │ │
│    Planos         3 proj.      │   Tap anywhere      │ │
│    Academia      Treino A      │   here to close     │ │
│    Listas        12 itens      │                     │ │
│                                │                     │ │
│  ──────────────────            │                     │ │
│    Ajustes                     │                     │ │
│                                ╰─────────────────────╯ │
└────────────────────────────────────────────────────────┘
```

**Exact Behavior & Motion Details:**
- **Layers (bottom to top):**
  1. **Backdrop Drawer Layer:** Full-size surface with a deeper tonal backdrop (`cs.surfaceContainerLowest` in dark mode / `cs.surfaceContainerHigh` in light mode, subtly contrasted from the active screen's atmospheric canvas so the scaled screen stands out cleanly). Left-aligned column constrained to `min(maxWidth * 0.66f, 280.dp)` with `statusBarsPadding()` and `navigationBarsPadding()`:
     - Brand header: `"Routine"` + live connection dot/label (`Online`, `Sincronizando...`, `Offline`, `Não configurado`).
     - Primary link: **Hoje** (with pending proposal dot if `pendingCount > 0`).
     - Subtle section caption `"Áreas"`:
       - **Planos** (subtitle/count: active projects count or `"Projetos · Hábitos · Aulas"`)
       - **Academia** (subtitle/count: next workout code e.g. `"Treino A"` or `"Treinos"`)
       - **Listas** (subtitle/count: `"$totalActive ativos"` or `"Ler · Ouvir · Assistir"`)
     - Active destination receives a tactile pill highlight (`ext.pillActiveBg` / `ext.pillActiveFg` or `cs.primaryContainer` / `cs.onPrimaryContainer`).
     - Bottom-pinned footer: **Ajustes** (opens `SettingsScreen` and closes drawer).
  2. **Foreground Scaled Screen Layer:** Wraps the active screen + `FloatingDockBar`:
     - Driven by `drawerProgress: Animatable<Float>` (`0f` closed, `1f` open) settled with `ExpressiveSprings.defaultSpatial()`.
     - At progress `p`:
       - `targetOffsetPx = min(screenWidthPx * 0.66f, 290.dp.toPx())`
       - `translationX = p * targetOffsetPx`
       - `scale = lerp(1f, 0.84f, p)` (centered vertically via `TransformOrigin(0f, 0.5f)` or centered origin — with `TransformOrigin(0f, 0.5f)` so `translationX` maps cleanly to the exact left edge of the scaled screen without extra math!)
       - `cornerRadius = lerp(0f, 28f, p).dp`
       - `shadowElevation = lerp(0f, 24f, p).dp` + subtle `1.dp` border (`ext.cardBorder.copy(alpha = p)`) when `p > 0.01f` so the edge reads sharply in Dark Mode.
     - **Gestures & Accessibility:**
       - Left-edge horizontal swipe (`<= 28.dp` from left edge when closed; anywhere on the foreground card when open) scrubs `drawerProgress` smoothly and settles open if `progress > 0.35f` or fling velocity right is strong, otherwise snaps closed.
       - While `p > 0.05f`, an invisible touch-capture overlay sits over the scaled foreground so tapping anywhere on it closes the drawer cleanly (preventing accidental clicks on shrunk content).
       - `platformBackHandler(enabled = drawerOpen && !fullScreenOverlayVisible)` closes the drawer on Android back press/gesture.
       - Clicking a drawer item sets the destination and springs the drawer closed smoothly.
  3. **Full-Screen Overlays & Global Feedback Banner (rendered ABOVE `PerspectiveDrawerScaffold`):**
     - `SettingsScreen`, `FocusSessionScreen`, `WorkoutSessionScreen`, and modal sheets (`QuickAddSheet`, `MediaItemSheet`). While any full-screen overlay is visible, drawer gestures are disabled.
     - `FeedbackBannerBar` remains at the root `Box` level **above** both `PerspectiveDrawerScaffold` and all full-screen overlays (matching existing `RoutineApp.kt` behavior so mid-workout, focus-session, and Settings error/success banners stay visible).

#### Header `☰` Entry Point Across Screens
Add a new `RoutineIcons.Menu` (3 clean rounded horizontal bars) plus media icons (`RoutineIcons.Lists`, `RoutineIcons.ReadBook`, `RoutineIcons.Headphones`, `RoutineIcons.PlayVideo`, `RoutineIcons.ExternalLink`, `RoutineIcons.Dumbbell` / existing workout icon) in `RoutineIcons.kt`.
- Every top-level screen (`TodayScreen`, `WeekScreen`, `AgentChatScreen`, `ProjectsAndCoursesScreen`, `WorkoutsScreen`, `MediaListsScreen`) shows a `TactileCircleIconButton(icon = RoutineIcons.Menu, contentDescription = "Abrir menu")` at the top-left of its header next to the screen title/greeting.
- `TodayScreen` header keeps `Undo` (when available) and `Refresh` on the top-right; `Ajustes` moves cleanly to the drawer footer (while the unconfigured setup card on `TodayScreen` keeps its direct `"Abrir Ajustes"` button).

### 6.3 Home (`TodayScreen`) Reference Card for Listas

Alongside the existing **Próximo Treino** card (now routing to `AppDestination.WORKOUTS`) and Projects/Habits/Courses references (routing to `AppDestination.PLANS` with tab `0`, `1`, or `2`), `TodayScreen` includes a compact **Listas** reference card:
- **Header:** `"Listas"` + active count pill (`"${counts.totalActive} ativos"`, or `"Vazia"`).
- **Body:**
  - If there are `IN_PROGRESS` items: displays up to 2 compact rows (kind badge `Ler`/`Ouvir`/`Assistir` + title + 1-line reason preview).
  - Else if there are `QUEUED` items: displays the category summary line (`X ler · Y ouvir · Z assistir`) + the most recently added item (title + 1-line reason preview).
  - Else (empty): concise helper text (*"Salve livros, podcasts ou vídeos com o motivo para pedir recomendações aos agentes."*).
- **Actions:** Tapping the card opens `AppDestination.LISTS`; a compact secondary action pill `"Pedir indicação"` opens `AppDestination.AGENT` prefilled with a recommendation prompt.

### 6.4 Dedicated `WorkoutsScreen` & Cleaned-Up `Planos`

- **`ProjectsAndCoursesScreen` (`Planos`):**
  - `SegmentedPillTabs` returns to 3 tabs: `listOf("Projetos", "Hábitos", "Aulas")`.
  - Top header includes `☰` button + `"Planos"`.
  - Removes workout callbacks and `WorkoutsTabContent` branch from `ProjectsAndCoursesScreen`.
- **New `WorkoutsScreen.kt` (`Academia`):**
  - Top header with `☰` button + `"Academia"` title.
  - Embeds the existing `WorkoutsTabContent` directly below, keeping 100% of workout functionality intact.

### 6.5 Dedicated `MediaListsScreen` & `MediaItemSheet`

- **`MediaListsScreen.kt`:**
  - **Header:** `☰` button + `"Listas"` title + `"Indicar"` pill chip (with agent sparkle icon → opens `AGENT` with prefilled prompt `"Baseado na minha lista de coisas para ler, ouvir e assistir, me recomende algo sobre: "`) + circular `+` button (opens `MediaItemSheet` in create mode).
  - **Category filter row:** Horizontally scrollable filter pills: `Todos`, `Ler`, `Ouvir`, `Assistir` (showing active count per category).
  - **Status toggle + local search:** Compact `SegmentedPillTabs` (`Ativos`, `Concluídos`) + clean `OutlinedTextField` search input (`"Buscar por título, motivo ou tag..."`).
  - **Item Cards (`tactileCard(RoundedCornerShape(RoutineRadius.XL))`):**
    - Top row: color-tinted category badge (`Ler` = `cs.primary`, `Ouvir` = `cs.secondary`, `Assistir` = `cs.tertiary`) + status pill (`Em andamento` accented when active; `Concluído` in `ext.success` when done) + edit icon button.
    - **Title:** `titleMedium` bold, max 2 lines.
    - **Reason box:** Recessed/tinted inner callout block highlighting *why* the item was saved (`bodyMedium`, up to 4 lines; tapping card opens `MediaItemSheet` to view/edit full text).
    - **Metadata row (when present):** Clickable `"Abrir link"` pill (uses `LocalUriHandler.current.openUri` wrapped in `runCatching`) + compact tag pills.
    - **Quick actions row:**
      - `QUEUED`: `"Começar"` (→ `IN_PROGRESS`) + `"Concluir"` (→ `DONE`)
      - `IN_PROGRESS`: `"Concluir"` (→ `DONE`) + `"Na fila"` (→ `QUEUED`)
      - `DONE`: `"Reabrir"` (→ `QUEUED`)
  - **Empty states:** Distinct, helpful empty state for no items yet (with CTA `"Adicionar primeiro item"`) vs. no matches for current filter/search.
- **`MediaItemSheet.kt` (ModalBottomSheet for Create & Edit):**
  - Category selector (`Ler` / `Ouvir` / `Assistir` pills)
  - `Título` field (required)
  - `Por que você salvou?` multi-line field (required, placeholder: *"Ex.: para entender arquitetura de sistemas distribuídos / lidar melhor com ansiedade"*)
  - `Link (opcional)` field
  - `Tags (opcional, separadas por vírgula)` field
  - In Edit mode: status selector (`Na fila` / `Em andamento` / `Concluído`) + `"Excluir"` button with inline confirmation step + `"Salvar alterações"`.
  - Submit button disabled until both `title` and `reason` are non-blank.

### 6.6 `QuickAddSheet` (`+`) Integration

- Update `QuickAddSheet` `SegmentedPillTabs` from `listOf("Tarefa", "Agente", "Mais")` to `listOf("Tarefa", "Lista", "Agente", "Mais")`.
- The **`Lista`** tab provides the lean inline capture form:
  - Category pills (`Ler` / `Ouvir` / `Assistir`)
  - `Título` (required)
  - `Por que você salvou?` (required, 2–3 lines)
  - `Link (opcional)` + `Tags (opcional)`
  - Primary CTA `"Salvar na lista"` → calls `store.createMediaItem(...)` and dismisses sheet.

---

## 7. What's Left to the Builder

- Exact visual micro-tokens (exact icon path coordinates for `Menu`, `Lists`, `ReadBook`, `Headphones`, `PlayVideo`, `ExternalLink`; subtle backdrop surface alpha/color tuning in dark & light mode).
- Exact diacritic-insensitive matching helper in Rust/Kotlin search (simple lowercase substring or ASCII-folded lowercase matching).
- Internal decomposition of `MediaListsScreen.kt` and `PerspectiveDrawerScaffold.kt` composables.

### Design Calls Made Without Asking (for quick review)
- **`MediaCounts` per-category fields (`active_read` / `active_listen` / `active_watch`):** Count all active (`queued` + `in_progress`) items per category rather than only `queued`, so the agent prompt summary, Home card, and `Listas` filter-pill badges share one consistent source of truth.
- **No automatic URL metadata scraping on the server:** User or agent supplies `title` and `reason` directly to avoid flaky external HTTP fetches, timeouts, and paywalls.
- **Reuse `SseEvent::ScheduleUpdated` for live media sync:** Keeps `routine-core::api::SseEvent` and `ScheduleOverview` 100% backward-compatible with `routine-desktop`.
- **Keep `FeedbackBannerBar` above full-screen overlays:** Preserves existing error/toast visibility inside `WorkoutSessionScreen`, `FocusSessionScreen`, and `SettingsScreen`.

---

## 8. Verification Plan

1. **Backend tests (`cargo test --workspace`):**
   - Unit tests in `routine-core` for `MediaKind`/`MediaStatus` serde, tag normalization, URL validation, and non-empty `title`/`reason` validation.
   - Integration tests in `crates/routine-server/tests/media_integration_test.rs`:
     - REST CRUD lifecycle (`POST /api/v1/media`, `GET` with `kind`/`status`/`q`, `PATCH` partial updates including clearing `url` and status transitions updating `completed_at`, `DELETE`).
     - Validation error responses (`400 Bad Request` for empty `reason` / `title` / invalid URL; `404 Not Found` on unknown UUID).
     - Agent tool calls (`add_media_item`, `list_media_items`, `update_media_item`, `delete_media_item`) via `PersonalAgent::execute_tool_value` and via `/mcp` JSON-RPC `tools/list` + `tools/call`.
     - Zero-LLM deterministic command (`listas`, `/fila`).
   - Workspace compilation check confirming `crates/routine-desktop` compiles with zero errors.
2. **Mobile shared & Android build (`./gradlew :shared:testDebugUnitTest :androidApp:assembleDebug`):**
   - Unit tests in `mobile-kmp/shared/src/commonTest/kotlin/com/pedro/routine/MediaHelpersTest.kt` covering JSON serialization, filtering, sorting, tag parsing, and home summary helper.
   - Full Android debug APK build verifying `commonMain` + `androidApp` compilation across the new drawer scaffold, `WorkoutsScreen`, `MediaListsScreen`, `TodayScreen`, `ProjectsAndCoursesScreen`, and `QuickAddSheet`.
