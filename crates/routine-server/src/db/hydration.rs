use anyhow::Result;
use chrono::{DateTime, Utc};
use routine_core::hydration::{HydrationSettings, WaterLogEntry};
use sqlx::Row;
use uuid::Uuid;

use super::{Database, parse_dt, parse_opt_dt, parse_uuid};

#[derive(Debug, Clone)]
pub struct HydrationSettingsRow {
    pub settings: HydrationSettings,
    pub last_reminded_at: Option<DateTime<Utc>>,
}

impl Database {
    pub async fn get_hydration_settings_row(&self) -> Result<HydrationSettingsRow> {
        let row = sqlx::query(
            r#"SELECT enabled, daily_goal_ml, default_cup_ml, reminder_interval_minutes,
                      active_start_minute, active_end_minute, respect_sleep_blocks,
                      last_reminded_at, updated_at
               FROM hydration_settings
               WHERE id = 1"#,
        )
        .fetch_optional(&self.pool)
        .await?;

        if let Some(r) = row {
            Ok(HydrationSettingsRow {
                settings: HydrationSettings {
                    enabled: r.get::<i64, _>("enabled") != 0,
                    daily_goal_ml: r.get::<i64, _>("daily_goal_ml").max(1) as u32,
                    default_cup_ml: r.get::<i64, _>("default_cup_ml").max(1) as u32,
                    reminder_interval_minutes: r
                        .get::<i64, _>("reminder_interval_minutes")
                        .max(15) as u32,
                    active_start_minute: r.get::<i64, _>("active_start_minute").clamp(0, 1439)
                        as u16,
                    active_end_minute: r.get::<i64, _>("active_end_minute").clamp(1, 1440) as u16,
                    respect_sleep_blocks: r.get::<i64, _>("respect_sleep_blocks") != 0,
                    updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
                },
                last_reminded_at: parse_opt_dt(r.get("last_reminded_at"))?,
            })
        } else {
            let defaults = HydrationSettings::default();
            self.save_hydration_settings(&defaults).await?;
            Ok(HydrationSettingsRow {
                settings: defaults,
                last_reminded_at: None,
            })
        }
    }

    pub async fn save_hydration_settings(&self, s: &HydrationSettings) -> Result<()> {
        sqlx::query(
            r#"INSERT INTO hydration_settings (
                   id, enabled, daily_goal_ml, default_cup_ml, reminder_interval_minutes,
                   active_start_minute, active_end_minute, respect_sleep_blocks, updated_at
               ) VALUES (1, ?, ?, ?, ?, ?, ?, ?, ?)
               ON CONFLICT(id) DO UPDATE SET
                   enabled = excluded.enabled,
                   daily_goal_ml = excluded.daily_goal_ml,
                   default_cup_ml = excluded.default_cup_ml,
                   reminder_interval_minutes = excluded.reminder_interval_minutes,
                   active_start_minute = excluded.active_start_minute,
                   active_end_minute = excluded.active_end_minute,
                   respect_sleep_blocks = excluded.respect_sleep_blocks,
                   updated_at = excluded.updated_at"#,
        )
        .bind(if s.enabled { 1i64 } else { 0i64 })
        .bind(s.daily_goal_ml as i64)
        .bind(s.default_cup_ml as i64)
        .bind(s.reminder_interval_minutes as i64)
        .bind(s.active_start_minute as i64)
        .bind(s.active_end_minute as i64)
        .bind(if s.respect_sleep_blocks { 1i64 } else { 0i64 })
        .bind(s.updated_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn set_hydration_last_reminded_at(&self, ts: DateTime<Utc>) -> Result<()> {
        sqlx::query("UPDATE hydration_settings SET last_reminded_at = ? WHERE id = 1")
            .bind(ts.to_rfc3339())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn insert_water_log(&self, entry: &WaterLogEntry) -> Result<()> {
        sqlx::query(
            r#"INSERT INTO water_logs (id, amount_ml, logged_at, note)
               VALUES (?, ?, ?, ?)"#,
        )
        .bind(entry.id.to_string())
        .bind(entry.amount_ml as i64)
        .bind(entry.logged_at.to_rfc3339())
        .bind(&entry.note)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn delete_water_log(&self, id: Uuid) -> Result<bool> {
        let res = sqlx::query("DELETE FROM water_logs WHERE id = ?")
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn list_water_logs_since(&self, since: DateTime<Utc>) -> Result<Vec<WaterLogEntry>> {
        let rows = sqlx::query(
            r#"SELECT id, amount_ml, logged_at, note
               FROM water_logs
               WHERE logged_at >= ?
               ORDER BY logged_at DESC"#,
        )
        .bind(since.to_rfc3339())
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(WaterLogEntry {
                id: parse_uuid(&r.get::<String, _>("id"))?,
                amount_ml: r.get::<i64, _>("amount_ml").max(0) as u32,
                logged_at: parse_dt(&r.get::<String, _>("logged_at"))?,
                note: r.get("note"),
            });
        }
        Ok(out)
    }
}
