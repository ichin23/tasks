-- Routine Agent initial schema (SQLite WAL)

CREATE TABLE IF NOT EXISTS projects (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    priority INTEGER NOT NULL DEFAULT 3,
    color_token TEXT NOT NULL DEFAULT 'primary',
    deadline_at TEXT NULL,
    status TEXT NOT NULL DEFAULT 'active',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS tasks (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    parent_task_id TEXT NULL REFERENCES tasks(id) ON DELETE SET NULL,
    title TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    estimated_minutes INTEGER NOT NULL,
    actual_minutes INTEGER NOT NULL DEFAULT 0,
    remaining_minutes INTEGER NOT NULL,
    deadline_at TEXT NULL,
    priority_override INTEGER NULL,
    min_chunk_minutes INTEGER NOT NULL DEFAULT 30,
    max_chunk_minutes INTEGER NOT NULL DEFAULT 120,
    status TEXT NOT NULL DEFAULT 'todo',
    depends_on_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_tasks_project_status ON tasks(project_id, status);

CREATE TABLE IF NOT EXISTS recurring_habits (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    priority INTEGER NOT NULL DEFAULT 3,
    duration_minutes INTEGER NOT NULL,
    target_per_week INTEGER NOT NULL DEFAULT 3,
    min_per_week INTEGER NOT NULL DEFAULT 2,
    max_per_day INTEGER NOT NULL DEFAULT 1,
    allowed_windows_json TEXT NOT NULL DEFAULT '[]',
    preferred_windows_json TEXT NOT NULL DEFAULT '[]',
    color_token TEXT NOT NULL DEFAULT 'secondary',
    active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS courses (
    id TEXT PRIMARY KEY NOT NULL,
    code TEXT NOT NULL,
    name TEXT NOT NULL,
    professor TEXT NOT NULL DEFAULT '',
    total_semester_classes INTEGER NOT NULL DEFAULT 60,
    max_absence_percent REAL NOT NULL DEFAULT 0.25,
    absences_used INTEGER NOT NULL DEFAULT 0,
    safety_buffer_classes INTEGER NOT NULL DEFAULT 1,
    importance INTEGER NOT NULL DEFAULT 3,
    room TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS course_sessions (
    id TEXT PRIMARY KEY NOT NULL,
    course_id TEXT NOT NULL REFERENCES courses(id) ON DELETE CASCADE,
    weekday INTEGER NOT NULL,
    start_minute INTEGER NOT NULL,
    end_minute INTEGER NOT NULL,
    absence_weight INTEGER NOT NULL DEFAULT 2,
    semester_start TEXT NULL,
    semester_end TEXT NULL
);

CREATE TABLE IF NOT EXISTS fixed_routines (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    weekdays_json TEXT NOT NULL DEFAULT '[]',
    start_minute INTEGER NOT NULL,
    end_minute INTEGER NOT NULL,
    active INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS time_blocks (
    id TEXT PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL,
    ref_id TEXT NULL,
    course_id TEXT NULL REFERENCES courses(id) ON DELETE SET NULL,
    title TEXT NOT NULL,
    start_at TEXT NOT NULL,
    end_at TEXT NOT NULL,
    is_locked INTEGER NOT NULL DEFAULT 0,
    is_skipped INTEGER NOT NULL DEFAULT 0,
    absence_weight INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'planned'
);

CREATE INDEX IF NOT EXISTS idx_time_blocks_range ON time_blocks(start_at, end_at);

CREATE TABLE IF NOT EXISTS pending_proposals (
    id TEXT PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL,
    summary_pt TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS change_sets (
    id TEXT PRIMARY KEY NOT NULL,
    source TEXT NOT NULL,
    summary_pt TEXT NOT NULL,
    before_blocks_json TEXT NOT NULL,
    after_blocks_json TEXT NOT NULL,
    reverted INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS chat_messages (
    id TEXT PRIMARY KEY NOT NULL,
    source TEXT NOT NULL,
    role TEXT NOT NULL,
    content TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sent_notifications (
    dedupe_key TEXT PRIMARY KEY NOT NULL,
    sent_at TEXT NOT NULL
);
