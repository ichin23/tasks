CREATE TABLE IF NOT EXISTS hydration_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    enabled INTEGER NOT NULL DEFAULT 1,
    daily_goal_ml INTEGER NOT NULL DEFAULT 2500,
    default_cup_ml INTEGER NOT NULL DEFAULT 250,
    reminder_interval_minutes INTEGER NOT NULL DEFAULT 90,
    active_start_minute INTEGER NOT NULL DEFAULT 480,
    active_end_minute INTEGER NOT NULL DEFAULT 1320,
    respect_sleep_blocks INTEGER NOT NULL DEFAULT 1,
    last_reminded_at TEXT,
    updated_at TEXT NOT NULL
);

INSERT OR IGNORE INTO hydration_settings (
    id, enabled, daily_goal_ml, default_cup_ml, reminder_interval_minutes,
    active_start_minute, active_end_minute, respect_sleep_blocks, last_reminded_at, updated_at
) VALUES (
    1, 1, 2500, 250, 90, 480, 1320, 1, NULL, '2026-01-01T00:00:00Z'
);

CREATE TABLE IF NOT EXISTS water_logs (
    id TEXT PRIMARY KEY,
    amount_ml INTEGER NOT NULL,
    logged_at TEXT NOT NULL,
    note TEXT
);

CREATE INDEX IF NOT EXISTS idx_water_logs_logged_at ON water_logs(logged_at DESC);
