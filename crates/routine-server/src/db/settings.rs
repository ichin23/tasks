use anyhow::Result;
use chrono::Utc;
use routine_core::settings::{AppSettings, FeatureModules, UpdateAppSettingsRequest};
use sqlx::Row;

use super::{Database, parse_dt};

fn opt_bool_i64(v: Option<bool>) -> Option<i64> {
    v.map(|b| if b { 1 } else { 0 })
}

impl Database {
    pub async fn get_app_settings(&self) -> Result<AppSettings> {
        let row = sqlx::query(
            r#"SELECT auto_reschedule_enabled,
                      module_agent, module_projects, module_habits, module_courses,
                      module_workouts, module_lists, module_hydration,
                      updated_at
               FROM app_settings
               WHERE id = 1"#,
        )
        .fetch_optional(&self.pool)
        .await?;

        if let Some(r) = row {
            Ok(AppSettings {
                auto_reschedule_enabled: r.get::<i64, _>("auto_reschedule_enabled") != 0,
                modules: FeatureModules {
                    agent: r.get::<i64, _>("module_agent") != 0,
                    projects: r.get::<i64, _>("module_projects") != 0,
                    habits: r.get::<i64, _>("module_habits") != 0,
                    courses: r.get::<i64, _>("module_courses") != 0,
                    workouts: r.get::<i64, _>("module_workouts") != 0,
                    lists: r.get::<i64, _>("module_lists") != 0,
                    hydration: r.get::<i64, _>("module_hydration") != 0,
                },
                updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
            })
        } else {
            let defaults = AppSettings::default();
            self.save_app_settings(&defaults).await?;
            Ok(defaults)
        }
    }

    pub async fn save_app_settings(&self, s: &AppSettings) -> Result<()> {
        sqlx::query(
            r#"INSERT INTO app_settings (
                   id, auto_reschedule_enabled,
                   module_agent, module_projects, module_habits, module_courses,
                   module_workouts, module_lists, module_hydration,
                   updated_at
               ) VALUES (1, ?, ?, ?, ?, ?, ?, ?, ?, ?)
               ON CONFLICT(id) DO UPDATE SET
                   auto_reschedule_enabled = excluded.auto_reschedule_enabled,
                   module_agent = excluded.module_agent,
                   module_projects = excluded.module_projects,
                   module_habits = excluded.module_habits,
                   module_courses = excluded.module_courses,
                   module_workouts = excluded.module_workouts,
                   module_lists = excluded.module_lists,
                   module_hydration = excluded.module_hydration,
                   updated_at = excluded.updated_at"#,
        )
        .bind(if s.auto_reschedule_enabled { 1i64 } else { 0i64 })
        .bind(if s.modules.agent { 1i64 } else { 0i64 })
        .bind(if s.modules.projects { 1i64 } else { 0i64 })
        .bind(if s.modules.habits { 1i64 } else { 0i64 })
        .bind(if s.modules.courses { 1i64 } else { 0i64 })
        .bind(if s.modules.workouts { 1i64 } else { 0i64 })
        .bind(if s.modules.lists { 1i64 } else { 0i64 })
        .bind(if s.modules.hydration { 1i64 } else { 0i64 })
        .bind(s.updated_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn update_app_settings(&self, req: &UpdateAppSettingsRequest) -> Result<AppSettings> {
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        let m = req.modules.as_ref();

        let mut tx = self.pool.begin().await?;
        sqlx::query(
            r#"INSERT OR IGNORE INTO app_settings (
                   id, auto_reschedule_enabled,
                   module_agent, module_projects, module_habits, module_courses,
                   module_workouts, module_lists, module_hydration,
                   updated_at
               ) VALUES (1, 1, 1, 1, 1, 1, 1, 1, 1, ?)"#,
        )
        .bind(&now_str)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            r#"UPDATE app_settings SET
                   auto_reschedule_enabled = COALESCE(?, auto_reschedule_enabled),
                   module_agent = COALESCE(?, module_agent),
                   module_projects = COALESCE(?, module_projects),
                   module_habits = COALESCE(?, module_habits),
                   module_courses = COALESCE(?, module_courses),
                   module_workouts = COALESCE(?, module_workouts),
                   module_lists = COALESCE(?, module_lists),
                   module_hydration = COALESCE(?, module_hydration),
                   updated_at = ?
               WHERE id = 1"#,
        )
        .bind(opt_bool_i64(req.auto_reschedule_enabled))
        .bind(opt_bool_i64(m.and_then(|x| x.agent)))
        .bind(opt_bool_i64(m.and_then(|x| x.projects)))
        .bind(opt_bool_i64(m.and_then(|x| x.habits)))
        .bind(opt_bool_i64(m.and_then(|x| x.courses)))
        .bind(opt_bool_i64(m.and_then(|x| x.workouts)))
        .bind(opt_bool_i64(m.and_then(|x| x.lists)))
        .bind(opt_bool_i64(m.and_then(|x| x.hydration)))
        .bind(&now_str)
        .execute(&mut *tx)
        .await?;

        let r = sqlx::query(
            r#"SELECT auto_reschedule_enabled,
                      module_agent, module_projects, module_habits, module_courses,
                      module_workouts, module_lists, module_hydration,
                      updated_at
               FROM app_settings
               WHERE id = 1"#,
        )
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;

        Ok(AppSettings {
            auto_reschedule_enabled: r.get::<i64, _>("auto_reschedule_enabled") != 0,
            modules: FeatureModules {
                agent: r.get::<i64, _>("module_agent") != 0,
                projects: r.get::<i64, _>("module_projects") != 0,
                habits: r.get::<i64, _>("module_habits") != 0,
                courses: r.get::<i64, _>("module_courses") != 0,
                workouts: r.get::<i64, _>("module_workouts") != 0,
                lists: r.get::<i64, _>("module_lists") != 0,
                hydration: r.get::<i64, _>("module_hydration") != 0,
            },
            updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
        })
    }
}
