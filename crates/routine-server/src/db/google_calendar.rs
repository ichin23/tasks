use std::collections::HashSet;

use anyhow::Result;
use chrono::{DateTime, Utc};
use routine_core::google_calendar::{
    GoogleCalendarEntry, GoogleCalendarSettings, GoogleProjectCalendarMap, GooglePushMode,
    UpdateGoogleCalendarSettingsRequest, is_writable_access_role,
};
use sqlx::Row;
use uuid::Uuid;

use super::{Database, parse_dt, parse_uuid};

#[derive(Debug, Clone)]
pub struct GoogleAccountRow {
    pub account_email: String,
    pub access_token: String,
    pub refresh_token: String,
    pub token_expires_at: DateTime<Utc>,
    pub settings: GoogleCalendarSettings,
    pub last_sync_at: Option<DateTime<Utc>>,
    pub last_sync_error: Option<String>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct GoogleCalendarRow {
    pub entry: GoogleCalendarEntry,
    pub sync_token: Option<String>,
}

#[derive(Debug, Clone)]
pub struct GoogleEventLinkRow {
    pub id: Uuid,
    pub block_id: Option<Uuid>,
    pub origin: String,
    pub reconcile_key: Option<String>,
    pub google_calendar_id: String,
    pub google_event_id: String,
    pub google_etag: Option<String>,
    pub google_updated_at: Option<DateTime<Utc>>,
    pub local_payload_hash: String,
    pub local_updated_at: Option<DateTime<Utc>>,
    pub pending_remote_update: bool,
    pub pending_remote_delete: bool,
    pub last_synced_at: DateTime<Utc>,
}

fn opt_bool_i64(v: Option<bool>) -> Option<i64> {
    v.map(|b| if b { 1 } else { 0 })
}

fn map_account_row(r: &sqlx::sqlite::SqliteRow) -> Result<GoogleAccountRow> {
    Ok(GoogleAccountRow {
        account_email: r.get("account_email"),
        access_token: r.get("access_token"),
        refresh_token: r.get("refresh_token"),
        token_expires_at: parse_dt(&r.get::<String, _>("token_expires_at"))?,
        settings: GoogleCalendarSettings {
            enabled: r.get::<i64, _>("enabled") != 0,
            pull_enabled: r.get::<i64, _>("pull_enabled") != 0,
            push_enabled: r.get::<i64, _>("push_enabled") != 0,
            push_mode: GooglePushMode::from_str(&r.get::<String, _>("push_mode")),
            default_push_calendar_id: r.get("default_push_calendar_id"),
            push_tasks: r.get::<i64, _>("push_tasks") != 0,
            push_courses: r.get::<i64, _>("push_courses") != 0,
            push_habits: r.get::<i64, _>("push_habits") != 0,
            push_fixed: r.get::<i64, _>("push_fixed") != 0,
            push_sleep: r.get::<i64, _>("push_sleep") != 0,
        },
        last_sync_at: r
            .get::<Option<String>, _>("last_sync_at")
            .as_deref()
            .map(parse_dt)
            .transpose()?,
        last_sync_error: r.get("last_sync_error"),
        updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
    })
}

fn map_link_row(r: &sqlx::sqlite::SqliteRow) -> Result<GoogleEventLinkRow> {
    Ok(GoogleEventLinkRow {
        id: parse_uuid(&r.get::<String, _>("id"))?,
        block_id: r
            .get::<Option<String>, _>("block_id")
            .as_deref()
            .map(parse_uuid)
            .transpose()?,
        origin: r.get("origin"),
        reconcile_key: r.get("reconcile_key"),
        google_calendar_id: r.get("google_calendar_id"),
        google_event_id: r.get("google_event_id"),
        google_etag: r.get("google_etag"),
        google_updated_at: r
            .get::<Option<String>, _>("google_updated_at")
            .as_deref()
            .map(parse_dt)
            .transpose()?,
        local_payload_hash: r.get("local_payload_hash"),
        local_updated_at: r
            .get::<Option<String>, _>("local_updated_at")
            .as_deref()
            .map(parse_dt)
            .transpose()?,
        pending_remote_update: r.get::<i64, _>("pending_remote_update") != 0,
        pending_remote_delete: r.get::<i64, _>("pending_remote_delete") != 0,
        last_synced_at: parse_dt(&r.get::<String, _>("last_synced_at"))?,
    })
}

impl Database {
    // ---------------- OAuth CSRF States ----------------

    pub async fn create_google_oauth_state(
        &self,
        state: &str,
        expires_at: DateTime<Utc>,
    ) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        // Opportunistically clean up expired states
        let _ = sqlx::query("DELETE FROM google_oauth_states WHERE expires_at < ?")
            .bind(&now)
            .execute(&self.pool)
            .await;

        sqlx::query(
            "INSERT INTO google_oauth_states (state, created_at, expires_at) VALUES (?, ?, ?)",
        )
        .bind(state)
        .bind(&now)
        .bind(expires_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn consume_google_oauth_state(
        &self,
        state: &str,
        now: DateTime<Utc>,
    ) -> Result<bool> {
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query("SELECT expires_at FROM google_oauth_states WHERE state = ?")
            .bind(state)
            .fetch_optional(&mut *tx)
            .await?;

        let Some(r) = row else {
            return Ok(false);
        };
        let expires_at = parse_dt(&r.get::<String, _>("expires_at"))?;
        sqlx::query("DELETE FROM google_oauth_states WHERE state = ?")
            .bind(state)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(expires_at > now)
    }

    // ---------------- Google Account & Settings ----------------

    pub async fn get_google_account(&self) -> Result<Option<GoogleAccountRow>> {
        let row = sqlx::query(
            r#"SELECT account_email, access_token, refresh_token, token_expires_at,
                      enabled, pull_enabled, push_enabled, push_mode, default_push_calendar_id,
                      push_tasks, push_courses, push_habits, push_fixed, push_sleep,
                      last_sync_at, last_sync_error, updated_at
               FROM google_calendar_account WHERE id = 1"#,
        )
        .fetch_optional(&self.pool)
        .await?;

        row.as_ref().map(map_account_row).transpose()
    }

    pub async fn upsert_google_account_tokens(
        &self,
        email: &str,
        access_token: &str,
        refresh_token: &str,
        token_expires_at: DateTime<Utc>,
    ) -> Result<GoogleAccountRow> {
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            r#"INSERT INTO google_calendar_account (
                   id, account_email, access_token, refresh_token, token_expires_at,
                   enabled, pull_enabled, push_enabled, push_mode, default_push_calendar_id,
                   push_tasks, push_courses, push_habits, push_fixed, push_sleep,
                   last_sync_at, last_sync_error, updated_at
               ) VALUES (1, ?, ?, ?, ?, 1, 1, 1, 'single_calendar', NULL, 1, 1, 1, 1, 0, NULL, NULL, ?)
               ON CONFLICT(id) DO UPDATE SET
                   account_email = excluded.account_email,
                   access_token = excluded.access_token,
                   refresh_token = CASE WHEN excluded.refresh_token != '' THEN excluded.refresh_token ELSE google_calendar_account.refresh_token END,
                   token_expires_at = excluded.token_expires_at,
                   enabled = 1,
                   last_sync_error = NULL,
                   updated_at = excluded.updated_at"#,
        )
        .bind(email)
        .bind(access_token)
        .bind(refresh_token)
        .bind(token_expires_at.to_rfc3339())
        .bind(&now)
        .execute(&self.pool)
        .await?;

        self.get_google_account()
            .await?
            .ok_or_else(|| anyhow::anyhow!("failed to read back google account"))
    }

    pub async fn update_google_access_token(
        &self,
        access_token: &str,
        refresh_token: Option<&str>,
        token_expires_at: DateTime<Utc>,
    ) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            r#"UPDATE google_calendar_account
               SET access_token = ?,
                   refresh_token = COALESCE(?, refresh_token),
                   token_expires_at = ?,
                   updated_at = ?
               WHERE id = 1"#,
        )
        .bind(access_token)
        .bind(refresh_token.filter(|s| !s.is_empty()))
        .bind(token_expires_at.to_rfc3339())
        .bind(&now)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn update_google_sync_state(
        &self,
        last_sync_at: Option<DateTime<Utc>>,
        last_sync_error: Option<&str>,
    ) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            r#"UPDATE google_calendar_account
               SET last_sync_at = COALESCE(?, last_sync_at),
                   last_sync_error = ?,
                   updated_at = ?
               WHERE id = 1"#,
        )
        .bind(last_sync_at.map(|d| d.to_rfc3339()))
        .bind(last_sync_error)
        .bind(&now)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn update_google_calendar_settings(
        &self,
        req: &UpdateGoogleCalendarSettingsRequest,
    ) -> Result<Option<GoogleAccountRow>> {
        let now = Utc::now().to_rfc3339();
        let mut tx = self.pool.begin().await?;
        let exists = sqlx::query("SELECT 1 FROM google_calendar_account WHERE id = 1")
            .fetch_optional(&mut *tx)
            .await?
            .is_some();
        if !exists {
            return Ok(None);
        }

        let (update_default_cal, default_cal_val): (i64, Option<&str>) =
            match &req.default_push_calendar_id {
                Some(Some(id)) => (1, Some(id.as_str())),
                Some(None) => (1, None),
                None => (0, None),
            };

        sqlx::query(
            r#"UPDATE google_calendar_account SET
                   enabled = COALESCE(?, enabled),
                   pull_enabled = COALESCE(?, pull_enabled),
                   push_enabled = COALESCE(?, push_enabled),
                   push_mode = COALESCE(?, push_mode),
                   default_push_calendar_id = CASE WHEN ? = 1 THEN ? ELSE default_push_calendar_id END,
                   push_tasks = COALESCE(?, push_tasks),
                   push_courses = COALESCE(?, push_courses),
                   push_habits = COALESCE(?, push_habits),
                   push_fixed = COALESCE(?, push_fixed),
                   push_sleep = COALESCE(?, push_sleep),
                   updated_at = ?
               WHERE id = 1"#,
        )
        .bind(opt_bool_i64(req.enabled))
        .bind(opt_bool_i64(req.pull_enabled))
        .bind(opt_bool_i64(req.push_enabled))
        .bind(req.push_mode.map(|m| m.as_str()))
        .bind(update_default_cal)
        .bind(default_cal_val)
        .bind(opt_bool_i64(req.push_tasks))
        .bind(opt_bool_i64(req.push_courses))
        .bind(opt_bool_i64(req.push_habits))
        .bind(opt_bool_i64(req.push_fixed))
        .bind(opt_bool_i64(req.push_sleep))
        .bind(&now)
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        self.get_google_account().await
    }

    pub async fn set_google_default_push_calendar(&self, calendar_id: &str) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            "UPDATE google_calendar_account SET default_push_calendar_id = ?, updated_at = ? WHERE id = 1",
        )
        .bind(calendar_id)
        .bind(&now)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    // ---------------- Google Calendars ----------------

    pub async fn upsert_google_calendars(
        &self,
        entries: &[GoogleCalendarEntry],
        default_select_primary: bool,
    ) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        let mut tx = self.pool.begin().await?;

        let existing_count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM google_calendars WHERE pull_enabled = 1")
                .fetch_one(&mut *tx)
                .await?;
        let should_default_primary = default_select_primary && existing_count == 0;

        for e in entries {
            let initial_pull = if e.linity_owned {
                0i64
            } else if e.pull_enabled || (should_default_primary && e.is_primary) {
                1i64
            } else {
                0i64
            };
            sqlx::query(
                r#"INSERT INTO google_calendars (
                       calendar_id, summary, background_color, is_primary, access_role,
                       linity_owned, pull_enabled, sync_token, updated_at
                   ) VALUES (?, ?, ?, ?, ?, ?, ?, NULL, ?)
                   ON CONFLICT(calendar_id) DO UPDATE SET
                       summary = excluded.summary,
                       background_color = excluded.background_color,
                       is_primary = excluded.is_primary,
                       access_role = excluded.access_role,
                       linity_owned = CASE WHEN google_calendars.linity_owned = 1 THEN 1 ELSE excluded.linity_owned END,
                       pull_enabled = CASE WHEN google_calendars.linity_owned = 1 OR excluded.linity_owned = 1 THEN 0 ELSE google_calendars.pull_enabled END,
                       updated_at = excluded.updated_at"#,
            )
            .bind(&e.calendar_id)
            .bind(&e.summary)
            .bind(&e.background_color)
            .bind(if e.is_primary { 1i64 } else { 0i64 })
            .bind(&e.access_role)
            .bind(if e.linity_owned { 1i64 } else { 0i64 })
            .bind(initial_pull)
            .bind(&now)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;
        Ok(())
    }

    pub async fn list_google_calendars(&self) -> Result<Vec<GoogleCalendarRow>> {
        let rows = sqlx::query(
            r#"SELECT calendar_id, summary, background_color, is_primary, access_role,
                      linity_owned, pull_enabled, sync_token
               FROM google_calendars
               ORDER BY is_primary DESC, linity_owned ASC, summary ASC"#,
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(GoogleCalendarRow {
                entry: GoogleCalendarEntry {
                    calendar_id: r.get("calendar_id"),
                    summary: r.get("summary"),
                    background_color: r.get("background_color"),
                    is_primary: r.get::<i64, _>("is_primary") != 0,
                    access_role: r.get("access_role"),
                    linity_owned: r.get::<i64, _>("linity_owned") != 0,
                    pull_enabled: r.get::<i64, _>("pull_enabled") != 0,
                },
                sync_token: r.get("sync_token"),
            });
        }
        Ok(out)
    }

    /// Updates which non-linity-owned calendars have `pull_enabled = 1`.
    /// Resets `sync_token` for newly enabled calendars and returns calendar IDs that were deselected.
    pub async fn set_google_pull_calendars(
        &self,
        pull_calendar_ids: &[String],
    ) -> Result<Vec<String>> {
        let wanted: HashSet<&str> = pull_calendar_ids.iter().map(String::as_str).collect();
        let now = Utc::now().to_rfc3339();
        let mut tx = self.pool.begin().await?;

        let rows = sqlx::query(
            "SELECT calendar_id, linity_owned, pull_enabled FROM google_calendars",
        )
        .fetch_all(&mut *tx)
        .await?;

        let mut deselected = Vec::new();
        for r in rows {
            let cid: String = r.get("calendar_id");
            let linity_owned = r.get::<i64, _>("linity_owned") != 0;
            let was_enabled = r.get::<i64, _>("pull_enabled") != 0;
            let now_enabled = !linity_owned && wanted.contains(cid.as_str());

            if was_enabled != now_enabled {
                if !now_enabled {
                    deselected.push(cid.clone());
                }
                sqlx::query(
                    r#"UPDATE google_calendars
                       SET pull_enabled = ?, sync_token = NULL, updated_at = ?
                       WHERE calendar_id = ?"#,
                )
                .bind(if now_enabled { 1i64 } else { 0i64 })
                .bind(&now)
                .bind(&cid)
                .execute(&mut *tx)
                .await?;
            }
        }

        tx.commit().await?;
        Ok(deselected)
    }

    pub async fn set_google_calendar_sync_token(
        &self,
        calendar_id: &str,
        sync_token: Option<&str>,
    ) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            "UPDATE google_calendars SET sync_token = ?, updated_at = ? WHERE calendar_id = ?",
        )
        .bind(sync_token)
        .bind(&now)
        .bind(calendar_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    // ---------------- Project Calendar Maps ----------------

    pub async fn list_google_project_maps(&self) -> Result<Vec<GoogleProjectCalendarMap>> {
        let rows = sqlx::query(
            "SELECT project_id, google_calendar_id, auto_created, is_explicit_override FROM google_project_calendar_maps",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(GoogleProjectCalendarMap {
                project_id: parse_uuid(&r.get::<String, _>("project_id"))?,
                google_calendar_id: r.get("google_calendar_id"),
                auto_created: r.get::<i64, _>("auto_created") != 0,
                is_explicit_override: r.get::<i64, _>("is_explicit_override") != 0,
            });
        }
        Ok(out)
    }

    pub async fn upsert_google_project_map(&self, map: &GoogleProjectCalendarMap) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            r#"INSERT INTO google_project_calendar_maps (project_id, google_calendar_id, auto_created, is_explicit_override, updated_at)
               VALUES (?, ?, ?, ?, ?)
               ON CONFLICT(project_id) DO UPDATE SET
                   google_calendar_id = excluded.google_calendar_id,
                   auto_created = excluded.auto_created,
                   is_explicit_override = excluded.is_explicit_override,
                   updated_at = excluded.updated_at"#,
        )
        .bind(map.project_id.to_string())
        .bind(&map.google_calendar_id)
        .bind(if map.auto_created { 1i64 } else { 0i64 })
        .bind(if map.is_explicit_override { 1i64 } else { 0i64 })
        .bind(&now)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn delete_google_project_map(&self, project_id: Uuid) -> Result<()> {
        sqlx::query("DELETE FROM google_project_calendar_maps WHERE project_id = ?")
            .bind(project_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    // ---------------- Event Links ----------------

    pub async fn list_google_event_links(&self) -> Result<Vec<GoogleEventLinkRow>> {
        let rows = sqlx::query(
            r#"SELECT id, block_id, origin, reconcile_key, google_calendar_id, google_event_id,
                      google_etag, google_updated_at, local_payload_hash, local_updated_at,
                      pending_remote_update, pending_remote_delete, last_synced_at
               FROM google_event_links"#,
        )
        .fetch_all(&self.pool)
        .await?;

        rows.iter().map(map_link_row).collect()
    }

    pub async fn find_google_link_by_block_id(
        &self,
        block_id: Uuid,
    ) -> Result<Option<GoogleEventLinkRow>> {
        let row = sqlx::query(
            r#"SELECT id, block_id, origin, reconcile_key, google_calendar_id, google_event_id,
                      google_etag, google_updated_at, local_payload_hash, local_updated_at,
                      pending_remote_update, pending_remote_delete, last_synced_at
               FROM google_event_links WHERE block_id = ?"#,
        )
        .bind(block_id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.as_ref().map(map_link_row).transpose()
    }

    pub async fn find_google_link_by_remote(
        &self,
        calendar_id: &str,
        event_id: &str,
    ) -> Result<Option<GoogleEventLinkRow>> {
        let row = sqlx::query(
            r#"SELECT id, block_id, origin, reconcile_key, google_calendar_id, google_event_id,
                      google_etag, google_updated_at, local_payload_hash, local_updated_at,
                      pending_remote_update, pending_remote_delete, last_synced_at
               FROM google_event_links
               WHERE google_calendar_id = ? AND google_event_id = ?"#,
        )
        .bind(calendar_id)
        .bind(event_id)
        .fetch_optional(&self.pool)
        .await?;

        row.as_ref().map(map_link_row).transpose()
    }

    pub async fn upsert_google_event_link(&self, link: &GoogleEventLinkRow) -> Result<()> {
        sqlx::query(
            r#"INSERT INTO google_event_links (
                   id, block_id, origin, reconcile_key, google_calendar_id, google_event_id,
                   google_etag, google_updated_at, local_payload_hash, local_updated_at,
                   pending_remote_update, pending_remote_delete, last_synced_at
               ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
               ON CONFLICT(id) DO UPDATE SET
                   block_id = excluded.block_id,
                   origin = excluded.origin,
                   reconcile_key = excluded.reconcile_key,
                   google_calendar_id = excluded.google_calendar_id,
                   google_event_id = excluded.google_event_id,
                   google_etag = excluded.google_etag,
                   google_updated_at = excluded.google_updated_at,
                   local_payload_hash = excluded.local_payload_hash,
                   local_updated_at = excluded.local_updated_at,
                   pending_remote_update = excluded.pending_remote_update,
                   pending_remote_delete = excluded.pending_remote_delete,
                   last_synced_at = excluded.last_synced_at"#,
        )
        .bind(link.id.to_string())
        .bind(link.block_id.map(|u| u.to_string()))
        .bind(&link.origin)
        .bind(&link.reconcile_key)
        .bind(&link.google_calendar_id)
        .bind(&link.google_event_id)
        .bind(&link.google_etag)
        .bind(link.google_updated_at.map(|d| d.to_rfc3339()))
        .bind(&link.local_payload_hash)
        .bind(link.local_updated_at.map(|d| d.to_rfc3339()))
        .bind(if link.pending_remote_update { 1i64 } else { 0i64 })
        .bind(if link.pending_remote_delete { 1i64 } else { 0i64 })
        .bind(link.last_synced_at.to_rfc3339())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn mark_google_link_pending_update(
        &self,
        block_id: Uuid,
        local_updated_at: DateTime<Utc>,
    ) -> Result<bool> {
        let res = sqlx::query(
            r#"UPDATE google_event_links
               SET pending_remote_update = 1, local_updated_at = ?
               WHERE block_id = ?"#,
        )
        .bind(local_updated_at.to_rfc3339())
        .bind(block_id.to_string())
        .execute(&self.pool)
        .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn mark_google_link_pending_delete(
        &self,
        block_id: Uuid,
    ) -> Result<Option<GoogleEventLinkRow>> {
        let Some(mut link) = self.find_google_link_by_block_id(block_id).await? else {
            return Ok(None);
        };
        link.pending_remote_delete = true;
        link.pending_remote_update = false;
        link.block_id = None;
        self.upsert_google_event_link(&link).await?;
        Ok(Some(link))
    }

    pub async fn delete_google_event_link(&self, link_id: Uuid) -> Result<()> {
        sqlx::query("DELETE FROM google_event_links WHERE id = ?")
            .bind(link_id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Local-only purge when a user unchecks a calendar from `pull_calendar_ids`:
    /// removes future `origin='google'` time_blocks and all `origin='google'` links for `calendar_id`,
    /// clears `sync_token`, and NEVER queues `pending_remote_delete`.
    pub async fn purge_local_pulled_calendar_data(
        &self,
        calendar_id: &str,
        from_utc: DateTime<Utc>,
    ) -> Result<u32> {
        let mut tx = self.pool.begin().await?;
        let rows = sqlx::query(
            r#"SELECT l.id AS link_id, l.block_id, b.start_at
               FROM google_event_links l
               LEFT JOIN time_blocks b ON b.id = l.block_id
               WHERE l.origin = 'google' AND l.google_calendar_id = ?"#,
        )
        .bind(calendar_id)
        .fetch_all(&mut *tx)
        .await?;

        let mut removed_blocks = 0u32;
        for r in rows {
            let link_id: String = r.get("link_id");
            let block_id: Option<String> = r.get("block_id");
            let start_at_str: Option<String> = r.get("start_at");
            let mut should_delete_link = true;
            if let (Some(bid), Some(s_str)) = (block_id, start_at_str) {
                if let Ok(start_at) = parse_dt(&s_str) {
                    if start_at >= from_utc {
                        let del = sqlx::query("DELETE FROM time_blocks WHERE id = ?")
                            .bind(&bid)
                            .execute(&mut *tx)
                            .await?;
                        removed_blocks += del.rows_affected() as u32;
                    } else {
                        // Keep link for retained past block so re-enabling this calendar
                        // within GOOGLE_SYNC_PAST_DAYS never creates duplicate past blocks.
                        should_delete_link = false;
                    }
                }
            }
            if should_delete_link {
                sqlx::query("DELETE FROM google_event_links WHERE id = ?")
                    .bind(&link_id)
                    .execute(&mut *tx)
                    .await?;
            }
        }

        sqlx::query("UPDATE google_calendars SET sync_token = NULL WHERE calendar_id = ?")
            .bind(calendar_id)
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;
        Ok(removed_blocks)
    }

    pub async fn disable_google_calendar_pull(&self, calendar_id: &str) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            "UPDATE google_calendars SET pull_enabled = 0, sync_token = NULL, updated_at = ? WHERE calendar_id = ?",
        )
        .bind(&now)
        .bind(calendar_id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Prunes cached calendars no longer returned by Google `calendarList.list` and
    /// clears any dangling `default_push_calendar_id` or `google_project_calendar_maps` references.
    pub async fn prune_missing_google_calendars(&self, valid_ids: &[String]) -> Result<()> {
        let keep: HashSet<&str> = valid_ids.iter().map(String::as_str).collect();
        let mut tx = self.pool.begin().await?;
        let existing: Vec<String> = sqlx::query_scalar("SELECT calendar_id FROM google_calendars")
            .fetch_all(&mut *tx)
            .await?;

        for cid in existing {
            if !keep.contains(cid.as_str()) {
                sqlx::query("DELETE FROM google_calendars WHERE calendar_id = ?")
                    .bind(&cid)
                    .execute(&mut *tx)
                    .await?;
                sqlx::query(
                    "DELETE FROM google_project_calendar_maps WHERE google_calendar_id = ?",
                )
                .bind(&cid)
                .execute(&mut *tx)
                .await?;
                sqlx::query(
                    "UPDATE google_calendar_account SET default_push_calendar_id = NULL WHERE id = 1 AND default_push_calendar_id = ?",
                )
                .bind(&cid)
                .execute(&mut *tx)
                .await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn is_block_from_read_only_google_calendar(&self, block_id: Uuid) -> Result<bool> {
        let row = sqlx::query(
            r#"SELECT c.access_role
               FROM google_event_links l
               JOIN google_calendars c ON c.calendar_id = l.google_calendar_id
               WHERE l.block_id = ? AND l.origin = 'google'"#,
        )
        .bind(block_id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        Ok(match row {
            Some(r) => !is_writable_access_role(&r.get::<String, _>("access_role")),
            None => false,
        })
    }

    pub async fn list_read_only_google_block_ids(&self) -> Result<Vec<Uuid>> {
        let rows = sqlx::query(
            r#"SELECT l.block_id, c.access_role
               FROM google_event_links l
               JOIN google_calendars c ON c.calendar_id = l.google_calendar_id
               WHERE l.origin = 'google' AND l.block_id IS NOT NULL"#,
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::new();
        for r in rows {
            let role: String = r.get("access_role");
            if !is_writable_access_role(&role) {
                if let Some(bid) = r.get::<Option<String>, _>("block_id") {
                    if let Ok(u) = parse_uuid(&bid) {
                        out.push(u);
                    }
                }
            }
        }
        Ok(out)
    }

    pub async fn clear_google_calendar_connection(
        &self,
        remove_future_pulled_blocks: bool,
        now: DateTime<Utc>,
    ) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        if remove_future_pulled_blocks {
            let rows = sqlx::query(
                r#"SELECT l.block_id, b.start_at
                   FROM google_event_links l
                   JOIN time_blocks b ON b.id = l.block_id
                   WHERE l.origin = 'google'"#,
            )
            .fetch_all(&mut *tx)
            .await?;
            for r in rows {
                let bid: String = r.get("block_id");
                let start_at = parse_dt(&r.get::<String, _>("start_at"))?;
                if start_at >= now {
                    sqlx::query("DELETE FROM time_blocks WHERE id = ?")
                        .bind(&bid)
                        .execute(&mut *tx)
                        .await?;
                }
            }
        }

        sqlx::query("DELETE FROM google_event_links")
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM google_project_calendar_maps")
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM google_calendars")
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM google_oauth_states")
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM google_calendar_account")
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use chrono::{Duration, Utc};
    use routine_core::google_calendar::GoogleCalendarEntry;
    use routine_core::{BlockKind, BlockStatus, TimeBlock};
    use uuid::Uuid;

    #[tokio::test]
    async fn google_event_links_survive_apply_schedule_with_changeset() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let now = Utc::now();
        let block = TimeBlock {
            id: Uuid::new_v4(),
            kind: BlockKind::Personal,
            ref_id: None,
            course_id: None,
            title: "Dentista".into(),
            start_at: now + Duration::hours(2),
            end_at: now + Duration::hours(3),
            is_locked: true,
            is_skipped: false,
            absence_weight: 0,
            status: BlockStatus::Planned,
        };
        db.insert_time_block(&block).await.unwrap();
        let link = GoogleEventLinkRow {
            id: Uuid::new_v4(),
            block_id: Some(block.id),
            origin: "google".into(),
            reconcile_key: Some(format!("fixed:{}", block.id)),
            google_calendar_id: "primary".into(),
            google_event_id: "ev-1".into(),
            google_etag: Some("etag-1".into()),
            google_updated_at: Some(now),
            local_payload_hash: "hash-1".into(),
            local_updated_at: None,
            pending_remote_update: false,
            pending_remote_delete: false,
            last_synced_at: now,
        };
        db.upsert_google_event_link(&link).await.unwrap();

        db.apply_schedule_with_changeset("test", "replan", &[block.clone()])
            .await
            .unwrap();

        let found = db
            .find_google_link_by_block_id(block.id)
            .await
            .unwrap()
            .expect("link must survive apply_schedule_with_changeset");
        assert_eq!(found.google_event_id, "ev-1");
    }

    #[tokio::test]
    async fn oauth_state_is_single_use_and_rejects_expired() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let now = Utc::now();
        db.create_google_oauth_state("valid-state", now + Duration::minutes(10))
            .await
            .unwrap();
        assert!(db.consume_google_oauth_state("valid-state", now).await.unwrap());
        assert!(!db.consume_google_oauth_state("valid-state", now).await.unwrap());

        db.create_google_oauth_state("expired-state", now - Duration::seconds(1))
            .await
            .unwrap();
        assert!(!db.consume_google_oauth_state("expired-state", now).await.unwrap());
    }

    #[tokio::test]
    async fn purge_local_pulled_calendar_removes_future_blocks_without_remote_delete_tombstone() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let now = Utc::now();
        db.upsert_google_calendars(
            &[
                GoogleCalendarEntry {
                    calendar_id: "cal_a".into(),
                    summary: "A".into(),
                    background_color: None,
                    is_primary: true,
                    access_role: "owner".into(),
                    linity_owned: false,
                    pull_enabled: true,
                },
                GoogleCalendarEntry {
                    calendar_id: "cal_b".into(),
                    summary: "B".into(),
                    background_color: None,
                    is_primary: false,
                    access_role: "reader".into(),
                    linity_owned: false,
                    pull_enabled: true,
                },
            ],
            false,
        )
        .await
        .unwrap();
        db.set_google_calendar_sync_token("cal_a", Some("tok-a"))
            .await
            .unwrap();

        let past_a = TimeBlock {
            id: Uuid::new_v4(),
            kind: BlockKind::Personal,
            ref_id: None,
            course_id: None,
            title: "Passado A".into(),
            start_at: now - Duration::hours(3),
            end_at: now - Duration::hours(2),
            is_locked: true,
            is_skipped: false,
            absence_weight: 0,
            status: BlockStatus::Planned,
        };
        let future_a = TimeBlock {
            id: Uuid::new_v4(),
            title: "Futuro A".into(),
            start_at: now + Duration::hours(3),
            end_at: now + Duration::hours(4),
            ..past_a.clone()
        };
        let future_b = TimeBlock {
            id: Uuid::new_v4(),
            title: "Futuro B".into(),
            start_at: now + Duration::hours(5),
            end_at: now + Duration::hours(6),
            ..past_a.clone()
        };
        for b in [&past_a, &future_a, &future_b] {
            db.insert_time_block(b).await.unwrap();
        }
        for (b, cal, eid) in [
            (&past_a, "cal_a", "ev-past-a"),
            (&future_a, "cal_a", "ev-fut-a"),
            (&future_b, "cal_b", "ev-fut-b"),
        ] {
            db.upsert_google_event_link(&GoogleEventLinkRow {
                id: Uuid::new_v4(),
                block_id: Some(b.id),
                origin: "google".into(),
                reconcile_key: Some(format!("fixed:{}", b.id)),
                google_calendar_id: cal.into(),
                google_event_id: eid.into(),
                google_etag: None,
                google_updated_at: None,
                local_payload_hash: "h".into(),
                local_updated_at: None,
                pending_remote_update: false,
                pending_remote_delete: false,
                last_synced_at: now,
            })
            .await
            .unwrap();
        }

        assert!(db.is_block_from_read_only_google_calendar(future_b.id).await.unwrap());
        assert!(!db.is_block_from_read_only_google_calendar(future_a.id).await.unwrap());
        assert_eq!(
            db.list_read_only_google_block_ids().await.unwrap(),
            vec![future_b.id]
        );

        let removed = db.purge_local_pulled_calendar_data("cal_a", now).await.unwrap();
        assert_eq!(removed, 1);
        assert!(db.get_time_block(past_a.id).await.unwrap().is_some());
        assert!(db.get_time_block(future_a.id).await.unwrap().is_none());
        assert!(db.get_time_block(future_b.id).await.unwrap().is_some());

        let links = db.list_google_event_links().await.unwrap();
        // Future cal_a link removed; retained past_a link and cal_b link remain intact without remote delete tombstones
        assert_eq!(links.len(), 2);
        assert!(links.iter().all(|l| !l.pending_remote_delete));
        assert!(links.iter().all(|l| l.google_event_id != "ev-fut-a"));

        let cals = db.list_google_calendars().await.unwrap();
        let cal_a = cals.iter().find(|c| c.entry.calendar_id == "cal_a").unwrap();
        assert!(cal_a.sync_token.is_none());
    }
}
