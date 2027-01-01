CREATE TABLE IF NOT EXISTS app_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    auto_reschedule_enabled INTEGER NOT NULL DEFAULT 1,
    module_agent INTEGER NOT NULL DEFAULT 1,
    module_projects INTEGER NOT NULL DEFAULT 1,
    module_habits INTEGER NOT NULL DEFAULT 1,
    module_courses INTEGER NOT NULL DEFAULT 1,
    module_workouts INTEGER NOT NULL DEFAULT 1,
    module_lists INTEGER NOT NULL DEFAULT 1,
    module_hydration INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL
);

INSERT OR IGNORE INTO app_settings (
    id,
    auto_reschedule_enabled,
    module_agent,
    module_projects,
    module_habits,
    module_courses,
    module_workouts,
    module_lists,
    module_hydration,
    updated_at
) VALUES (1, 1, 1, 1, 1, 1, 1, 1, 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
