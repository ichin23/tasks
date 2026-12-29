CREATE TABLE IF NOT EXISTS workout_programs (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    source_filename TEXT NOT NULL DEFAULT '',
    total_weeks INTEGER NOT NULL DEFAULT 1,
    linked_habit_id TEXT NULL REFERENCES recurring_habits(id) ON DELETE SET NULL,
    current_template_order INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'draft',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS workout_templates (
    id TEXT PRIMARY KEY NOT NULL,
    program_id TEXT NOT NULL REFERENCES workout_programs(id) ON DELETE CASCADE,
    week_number INTEGER NOT NULL,
    stage_label TEXT NOT NULL DEFAULT '',
    code TEXT NOT NULL,
    title TEXT NOT NULL,
    order_index INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_workout_templates_program_order
    ON workout_templates(program_id, order_index);

CREATE TABLE IF NOT EXISTS workout_blocks (
    id TEXT PRIMARY KEY NOT NULL,
    template_id TEXT NOT NULL REFERENCES workout_templates(id) ON DELETE CASCADE,
    block_number INTEGER NOT NULL,
    method TEXT NOT NULL,
    method_label TEXT NOT NULL,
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
    status TEXT NOT NULL DEFAULT 'in_progress',
    started_at TEXT NOT NULL,
    finished_at TEXT NULL,
    total_blocks INTEGER NOT NULL DEFAULT 0,
    completed_blocks INTEGER NOT NULL DEFAULT 0,
    skipped_blocks INTEGER NOT NULL DEFAULT 0,
    total_volume_kg REAL NOT NULL DEFAULT 0.0,
    pr_count INTEGER NOT NULL DEFAULT 0,
    linked_time_block_id TEXT NULL REFERENCES time_blocks(id) ON DELETE SET NULL,
    linked_time_block_created INTEGER NOT NULL DEFAULT 0,
    notes TEXT NOT NULL DEFAULT ''
);
CREATE INDEX IF NOT EXISTS idx_workout_sessions_status_started
    ON workout_sessions(status, started_at DESC);
CREATE UNIQUE INDEX IF NOT EXISTS idx_workout_sessions_single_in_progress
    ON workout_sessions(status) WHERE status = 'in_progress';

CREATE TABLE IF NOT EXISTS workout_session_blocks (
    id TEXT PRIMARY KEY NOT NULL,
    session_id TEXT NOT NULL REFERENCES workout_sessions(id) ON DELETE CASCADE,
    template_block_id TEXT NULL REFERENCES workout_blocks(id) ON DELETE SET NULL,
    block_number INTEGER NOT NULL,
    method TEXT NOT NULL,
    method_label TEXT NOT NULL,
    queue_position INTEGER NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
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
