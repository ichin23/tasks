use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration as StdDuration;

use anyhow::{Context, Result, bail};
use chrono::{DateTime, Datelike, Duration, FixedOffset, Utc};
use rand::RngCore;
use routine_core::api::SseEvent;
use routine_core::google_calendar::{
    GoogleCalendarEntry, GoogleCalendarSettings, GoogleCalendarStatus, GoogleProjectCalendarMap,
    GooglePushMode, GoogleSyncSummary, UpdateGoogleCalendarSettingsRequest, compute_reconcile_key,
    google_color_id_for_block,
};
use routine_core::{BlockKind, BlockStatus, TimeBlock};
use sha2::{Digest, Sha256};
use tokio::sync::{Mutex, Notify};
use tracing::{error, info, warn};
use uuid::Uuid;

use crate::db::{GoogleAccountRow, GoogleEventLinkRow};
use crate::google_calendar::client::{
    GoogleApiError, GoogleCalendarApi, ListEventsQuery, UpsertRemoteEventRequest,
    build_google_oauth_url,
};
use crate::service::RoutineService;

#[derive(Clone)]
pub struct GoogleCalendarSyncer {
    service: RoutineService,
    api: Arc<dyn GoogleCalendarApi>,
    sync_lock: Arc<Mutex<()>>,
    push_notify: Arc<Notify>,
    full_sync_notify: Arc<Notify>,
}

impl GoogleCalendarSyncer {
    pub fn new(service: RoutineService, api: Arc<dyn GoogleCalendarApi>) -> Self {
        let push_notify = service.google_push_notify.clone();
        Self {
            service,
            api,
            sync_lock: Arc::new(Mutex::new(())),
            push_notify,
            full_sync_notify: Arc::new(Notify::new()),
        }
    }

    pub async fn status(&self) -> Result<GoogleCalendarStatus> {
        let configured = self.service.config.is_google_calendar_configured();
        let account = self.service.db.get_google_account().await?;
        match account {
            Some(acc) => {
                let calendars = self
                    .service
                    .db
                    .list_google_calendars()
                    .await?
                    .into_iter()
                    .map(|r| r.entry)
                    .collect();
                let project_maps = self.service.db.list_google_project_maps().await?;
                let read_only_block_ids = self.service.db.list_read_only_google_block_ids().await?;
                let oauth_client_id = configured
                    .then(|| self.service.config.google_client_id.trim().to_string())
                    .filter(|s| !s.is_empty());
                Ok(GoogleCalendarStatus {
                    configured_on_server: configured,
                    oauth_client_id,
                    connected: true,
                    account_email: Some(acc.account_email),
                    settings: acc.settings,
                    calendars,
                    project_maps,
                    read_only_block_ids,
                    last_sync_at: acc.last_sync_at,
                    last_sync_error: acc.last_sync_error,
                })
            }
            None => Ok(GoogleCalendarStatus {
                configured_on_server: configured,
                oauth_client_id: configured
                    .then(|| self.service.config.google_client_id.trim().to_string())
                    .filter(|s| !s.is_empty()),
                connected: false,
                account_email: None,
                settings: GoogleCalendarSettings::default(),
                calendars: Vec::new(),
                project_maps: Vec::new(),
                read_only_block_ids: Vec::new(),
                last_sync_at: None,
                last_sync_error: None,
            }),
        }
    }

    pub async fn create_auth_url(&self) -> Result<(String, String)> {
        let (auth_url, _state, redirect_uri) = self.create_auth_url_inner().await?;
        Ok((auth_url, redirect_uri))
    }

    #[cfg(test)]
    async fn create_auth_url_with_state(&self) -> Result<(String, String)> {
        let (auth_url, state, _) = self.create_auth_url_inner().await?;
        Ok((auth_url, state))
    }

    async fn create_auth_url_inner(&self) -> Result<(String, String, String)> {
        if !self.service.config.is_google_calendar_configured() {
            bail!(
                "Google Agenda não configurado no servidor (defina GOOGLE_CLIENT_ID, GOOGLE_CLIENT_SECRET e MCP_PUBLIC_BASE_URL ou GOOGLE_REDIRECT_URI)."
            );
        }
        let redirect_uri = self
            .service
            .config
            .resolved_google_redirect_uri()
            .context("redirect URI do Google ausente")?;
        let mut bytes = [0u8; 32];
        rand::rng().fill_bytes(&mut bytes);
        let state = hex::encode(bytes);
        let expires_at = Utc::now() + Duration::minutes(15);
        self.service
            .db
            .create_google_oauth_state(&state, expires_at)
            .await?;

        let auth_url =
            build_google_oauth_url(&self.service.config.google_client_id, &redirect_uri, &state)?;
        Ok((auth_url, state, redirect_uri))
    }

    pub async fn complete_oauth_callback(
        &self,
        code: &str,
        state: &str,
    ) -> Result<GoogleCalendarStatus> {
        let _guard = self.sync_lock.lock().await;
        if !self.service.config.is_google_calendar_configured() {
            bail!("Google Agenda não configurado no servidor.");
        }
        let valid = self
            .service
            .db
            .consume_google_oauth_state(state, Utc::now())
            .await?;
        if !valid {
            bail!("Estado OAuth inválido ou expirado. Tente conectar novamente pelo app.");
        }
        let redirect_uri = self
            .service
            .config
            .resolved_google_redirect_uri()
            .context("redirect URI ausente")?;

        let tokens = self
            .api
            .exchange_code(
                &self.service.config.google_client_id,
                &self.service.config.google_client_secret,
                &redirect_uri,
                code,
            )
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))?;

        self.finish_oauth_token_exchange(tokens).await
    }

    /// Exchanges a `serverAuthCode` obtained natively via Android Google Play Services
    /// `AuthorizationClient` (uses empty `redirect_uri` per Google OAuth 2.0 spec).
    pub async fn complete_native_auth_code(&self, code: &str) -> Result<GoogleCalendarStatus> {
        let _guard = self.sync_lock.lock().await;
        if !self.service.config.is_google_calendar_configured() {
            bail!("Google Agenda não configurado no servidor (defina GOOGLE_CLIENT_ID e GOOGLE_CLIENT_SECRET).");
        }
        let trimmed = code.trim();
        if trimmed.is_empty() {
            bail!("Código de autorização do Google vazio.");
        }
        let tokens = self
            .api
            .exchange_code(
                &self.service.config.google_client_id,
                &self.service.config.google_client_secret,
                "",
                trimmed,
            )
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))?;

        self.finish_oauth_token_exchange(tokens).await
    }

    async fn finish_oauth_token_exchange(
        &self,
        tokens: crate::google_calendar::client::OAuthTokenResponse,
    ) -> Result<GoogleCalendarStatus> {
        let email = self
            .api
            .get_userinfo_email(&tokens.access_token)
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))?;

        // If reconnecting with a different Google account without explicit disconnect,
        // clear old account calendars/maps/links so two accounts never mix.
        if let Some(existing) = self.service.db.get_google_account().await? {
            if !existing.account_email.eq_ignore_ascii_case(&email) {
                self.service
                    .db
                    .clear_google_calendar_connection(false, Utc::now())
                    .await?;
            }
        }

        let expires_at = Utc::now() + Duration::seconds(tokens.expires_in.max(60));
        let refresh = tokens.refresh_token.unwrap_or_default();
        self.service
            .db
            .upsert_google_account_tokens(&email, &tokens.access_token, &refresh, expires_at)
            .await?;

        let remote_cals = self
            .api
            .list_calendars(&tokens.access_token)
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let entries: Vec<GoogleCalendarEntry> = remote_cals
            .into_iter()
            .map(|c| GoogleCalendarEntry {
                calendar_id: c.id,
                summary: c.summary,
                background_color: c.background_color,
                is_primary: c.primary,
                access_role: c.access_role,
                linity_owned: false,
                pull_enabled: false,
            })
            .collect();
        self.service
            .db
            .upsert_google_calendars(&entries, true)
            .await?;

        let status = self.status().await?;
        self.emit_status(&status);
        Ok(status)
    }

    pub async fn refresh_calendars(&self) -> Result<GoogleCalendarStatus> {
        let _guard = self.sync_lock.lock().await;
        let Some(acc) = self.service.db.get_google_account().await? else {
            bail!("Conta Google Agenda não conectada.");
        };
        let access_token = self.ensure_access_token(&acc).await?;
        let remote_cals = self
            .api
            .list_calendars(&access_token)
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let valid_ids: Vec<String> = remote_cals.iter().map(|c| c.id.clone()).collect();
        let entries: Vec<GoogleCalendarEntry> = remote_cals
            .into_iter()
            .map(|c| GoogleCalendarEntry {
                calendar_id: c.id,
                summary: c.summary,
                background_color: c.background_color,
                is_primary: c.primary,
                access_role: c.access_role,
                linity_owned: false,
                pull_enabled: false,
            })
            .collect();
        self.service
            .db
            .upsert_google_calendars(&entries, false)
            .await?;
        self.service
            .db
            .prune_missing_google_calendars(&valid_ids)
            .await?;
        let status = self.status().await?;
        self.emit_status(&status);
        Ok(status)
    }

    pub async fn update_settings(
        &self,
        req: UpdateGoogleCalendarSettingsRequest,
    ) -> Result<GoogleCalendarStatus> {
        let _guard = self.sync_lock.lock().await;
        let Some(acc) = self.service.db.update_google_calendar_settings(&req).await? else {
            bail!("Conta Google Agenda não conectada.");
        };

        if let Some(ref pull_ids) = req.pull_calendar_ids {
            let deselected = self.service.db.set_google_pull_calendars(pull_ids).await?;
            let now = Utc::now();
            let mut total_purged = 0u32;
            for cid in deselected {
                total_purged += self
                    .service
                    .db
                    .purge_local_pulled_calendar_data(&cid, now)
                    .await?;
            }
            if total_purged > 0 {
                let _ = self
                    .service
                    .maybe_auto_reschedule("google_sync", 14)
                    .await;
                self.service.emit(SseEvent::ScheduleUpdated {
                    changeset_id: None,
                    summary_pt: format!(
                        "Calendário desmarcado do Google Agenda ({total_purged} bloco(s) futuros removidos localmente)."
                    ),
                });
            }
        }

        if let Some(ref assignments) = req.project_maps {
            let existing_maps: HashMap<Uuid, GoogleProjectCalendarMap> = self
                .service
                .db
                .list_google_project_maps()
                .await?
                .into_iter()
                .map(|m| (m.project_id, m))
                .collect();
            let projects: HashMap<Uuid, String> = self
                .service
                .db
                .list_projects()
                .await?
                .into_iter()
                .map(|p| (p.id, p.name))
                .collect();

            let mut cached_token: Option<String> = None;

            for a in assignments {
                match a.google_calendar_id.as_deref().map(str::trim) {
                    None | Some("") => {
                        if let Some(existing) = existing_maps.get(&a.project_id) {
                            if existing.auto_created {
                                let mut cleared = existing.clone();
                                cleared.is_explicit_override = false;
                                self.service.db.upsert_google_project_map(&cleared).await?;
                            } else {
                                self.service
                                    .db
                                    .delete_google_project_map(a.project_id)
                                    .await?;
                            }
                        }
                    }
                    Some("__auto__") => {
                        if let Some(existing) = existing_maps.get(&a.project_id)
                            && existing.auto_created
                        {
                            let mut explicit = existing.clone();
                            explicit.is_explicit_override = true;
                            self.service.db.upsert_google_project_map(&explicit).await?;
                        } else {
                            let token = match cached_token {
                                Some(ref t) => t.clone(),
                                None => {
                                    let t = self.ensure_access_token(&acc).await?;
                                    cached_token = Some(t.clone());
                                    t
                                }
                            };
                            let pname = projects
                                .get(&a.project_id)
                                .map(String::as_str)
                                .unwrap_or("Projeto");
                            let created = self
                                .create_linity_calendar(&token, &format!("Linity · {pname}"))
                                .await?;
                            self.service
                                .db
                                .upsert_google_project_map(&GoogleProjectCalendarMap {
                                    project_id: a.project_id,
                                    google_calendar_id: created,
                                    auto_created: true,
                                    is_explicit_override: true,
                                })
                                .await?;
                        }
                    }
                    Some(cal_id) => {
                        self.service
                            .db
                            .upsert_google_project_map(&GoogleProjectCalendarMap {
                                project_id: a.project_id,
                                google_calendar_id: cal_id.to_string(),
                                auto_created: false,
                                is_explicit_override: true,
                            })
                            .await?;
                    }
                }
            }
        }

        let status = self.status().await?;
        self.emit_status(&status);
        Ok(status)
    }

    pub async fn sync_now(&self) -> Result<(GoogleSyncSummary, GoogleCalendarStatus)> {
        let _guard = self.sync_lock.lock().await;
        let summary = self.sync_inner(true, true).await?;
        let status = self.status().await?;
        self.emit_status(&status);
        Ok((summary, status))
    }

    pub async fn push_only_serialized(&self) -> Result<GoogleSyncSummary> {
        let _guard = self.sync_lock.lock().await;
        let summary = self.sync_inner(false, true).await?;
        let status = self.status().await?;
        self.emit_status(&status);
        Ok(summary)
    }

    pub fn notify_background_push(&self) {
        self.push_notify.notify_one();
    }

    pub fn notify_background_sync(&self, include_pull: bool) {
        if include_pull {
            self.full_sync_notify.notify_one();
        } else {
            self.push_notify.notify_one();
        }
    }

    /// Non-blocking HTTP hook: persists `pending_remote_update` synchronously in SQLite
    /// and dispatches the remote Google PATCH on a background task so HTTP responses never stall.
    pub async fn sync_block_updated_background(&self, block_id: Uuid) -> Result<()> {
        let Some(link) = self.service.db.find_google_link_by_block_id(block_id).await? else {
            self.notify_background_push();
            return Ok(());
        };
        if link.origin == "google" {
            self.service
                .db
                .mark_google_link_pending_update(block_id, Utc::now())
                .await?;
            let syncer = self.clone();
            tokio::spawn(async move {
                let _guard = syncer.sync_lock.lock().await;
                let Some(acc) = syncer.service.db.get_google_account().await.ok().flatten() else {
                    return;
                };
                if !acc.settings.enabled {
                    return;
                }
                if let Ok(token) = syncer.ensure_access_token(&acc).await {
                    if let Err(e) = syncer.drain_single_pending_update(&token, block_id).await {
                        warn!("deferred google patch for block {block_id}: {e:?}");
                        let _ = syncer
                            .service
                            .db
                            .update_google_sync_state(None, Some(&e.to_string()))
                            .await;
                    }
                }
            });
        } else {
            self.notify_background_push();
        }
        Ok(())
    }

    /// Non-blocking HTTP hook: persists `pending_remote_delete = 1` synchronously BEFORE local delete
    /// and dispatches the remote Google DELETE on a background task.
    pub async fn sync_block_deleted_background(&self, block_id: Uuid) -> Result<()> {
        let Some(link) = self
            .service
            .db
            .mark_google_link_pending_delete(block_id)
            .await?
        else {
            return Ok(());
        };
        let syncer = self.clone();
        tokio::spawn(async move {
            let _guard = syncer.sync_lock.lock().await;
            let Some(acc) = syncer.service.db.get_google_account().await.ok().flatten() else {
                return;
            };
            if !acc.settings.enabled {
                return;
            }
            if let Ok(token) = syncer.ensure_access_token(&acc).await {
                match syncer
                    .api
                    .delete_event(&token, &link.google_calendar_id, &link.google_event_id)
                    .await
                {
                    Ok(()) | Err(GoogleApiError::NotFound404) | Err(GoogleApiError::Gone410) => {
                        let _ = syncer.service.db.delete_google_event_link(link.id).await;
                    }
                    Err(e) => {
                        warn!(
                            "deferred google delete for event {}/{}: {e:?}",
                            link.google_calendar_id, link.google_event_id
                        );
                        let _ = syncer
                            .service
                            .db
                            .update_google_sync_state(None, Some(&e.to_string()))
                            .await;
                    }
                }
            }
        });
        Ok(())
    }

    /// Immediately attempts to propagate an edited block to Google Calendar.
    /// If the block is `origin = 'google'` and the remote call fails (e.g. offline),
    /// `pending_remote_update = 1` remains persisted so Phase 0 drains it on the next sync.
    pub async fn sync_block_updated(&self, block_id: Uuid) -> Result<()> {
        let Some(link) = self.service.db.find_google_link_by_block_id(block_id).await? else {
            self.notify_background_push();
            return Ok(());
        };

        if link.origin == "google" {
            let now = Utc::now();
            self.service
                .db
                .mark_google_link_pending_update(block_id, now)
                .await?;

            let _guard = self.sync_lock.lock().await;
            if let Some(acc) = self.service.db.get_google_account().await? {
                if !acc.settings.enabled {
                    return Ok(());
                }
                match self.ensure_access_token(&acc).await {
                    Ok(token) => {
                        if let Err(e) = self.drain_single_pending_update(&token, block_id).await {
                            warn!("deferred google patch for block {block_id}: {e:?}");
                            let _ = self
                                .service
                                .db
                                .update_google_sync_state(None, Some(&e.to_string()))
                                .await;
                        }
                    }
                    Err(e) => {
                        warn!("token refresh failed on block update {block_id}: {e:?}");
                    }
                }
            }
        } else {
            self.notify_background_push();
        }
        Ok(())
    }

    /// Tombstones the link BEFORE local deletion and attempts immediate remote deletion.
    /// If offline, `pending_remote_delete = 1` stays persisted for Phase 0.
    pub async fn sync_block_deleted(&self, block_id: Uuid) -> Result<()> {
        let Some(link) = self
            .service
            .db
            .mark_google_link_pending_delete(block_id)
            .await?
        else {
            return Ok(());
        };

        let _guard = self.sync_lock.lock().await;
        let Some(acc) = self.service.db.get_google_account().await? else {
            return Ok(());
        };
        if !acc.settings.enabled {
            return Ok(());
        }
        if let Ok(token) = self.ensure_access_token(&acc).await {
            match self
                .api
                .delete_event(&token, &link.google_calendar_id, &link.google_event_id)
                .await
            {
                Ok(()) | Err(GoogleApiError::NotFound404) | Err(GoogleApiError::Gone410) => {
                    self.service.db.delete_google_event_link(link.id).await?;
                }
                Err(e) => {
                    warn!(
                        "deferred google delete for event {}/{}: {e:?}",
                        link.google_calendar_id, link.google_event_id
                    );
                    let _ = self
                        .service
                        .db
                        .update_google_sync_state(None, Some(&e.to_string()))
                        .await;
                }
            }
        }
        Ok(())
    }

    pub async fn disconnect(
        &self,
        delete_pushed_events: bool,
        remove_pulled_blocks: bool,
    ) -> Result<GoogleCalendarStatus> {
        let _guard = self.sync_lock.lock().await;
        if delete_pushed_events {
            if let Some(acc) = self.service.db.get_google_account().await? {
                if let Ok(token) = self.ensure_access_token(&acc).await {
                    let links = self.service.db.list_google_event_links().await?;
                    for link in links.into_iter().filter(|l| l.origin == "linity") {
                        match self
                            .api
                            .delete_event(&token, &link.google_calendar_id, &link.google_event_id)
                            .await
                        {
                            Ok(())
                            | Err(GoogleApiError::NotFound404)
                            | Err(GoogleApiError::Gone410) => {}
                            Err(e) => {
                                warn!(
                                    "failed to delete pushed event {} on disconnect: {e:?}",
                                    link.google_event_id
                                );
                            }
                        }
                    }
                }
            }
        }

        let now = Utc::now();
        self.service
            .db
            .clear_google_calendar_connection(remove_pulled_blocks, now)
            .await?;

        if remove_pulled_blocks {
            let _ = self
                .service
                .maybe_auto_reschedule("google_sync", 14)
                .await;
            self.service.emit(SseEvent::ScheduleUpdated {
                changeset_id: None,
                summary_pt: "Google Agenda desconectado e blocos futuros importados removidos."
                    .to_string(),
            });
        }

        let status = self.status().await?;
        self.emit_status(&status);
        Ok(status)
    }

    pub fn spawn_background_workers(&self) {
        let periodic = self.clone();
        let interval_secs = self.service.config.google_sync_interval_secs.max(30);
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(StdDuration::from_secs(interval_secs));
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            // Skip immediate boot tick so startup stays instantaneous
            ticker.tick().await;
            loop {
                ticker.tick().await;
                let has_account = periodic
                    .service
                    .db
                    .get_google_account()
                    .await
                    .ok()
                    .flatten()
                    .map(|a| a.settings.enabled)
                    .unwrap_or(false);
                if !has_account {
                    continue;
                }
                if let Err(e) = periodic.sync_now().await {
                    error!("periodic google calendar sync failed: {e:?}");
                }
            }
        });

        let pusher = self.clone();
        tokio::spawn(async move {
            loop {
                pusher.push_notify.notified().await;
                // Coalesce burst mutations (e.g., batch task creation + reschedule)
                tokio::time::sleep(StdDuration::from_millis(1200)).await;
                let should_push = pusher
                    .service
                    .db
                    .get_google_account()
                    .await
                    .ok()
                    .flatten()
                    .map(|a| a.settings.enabled && a.settings.push_enabled)
                    .unwrap_or(false);
                if !should_push {
                    continue;
                }
                if let Err(e) = pusher.push_only_serialized().await {
                    error!("background google calendar push failed: {e:?}");
                }
            }
        });

        let full_syncer = self.clone();
        tokio::spawn(async move {
            loop {
                full_syncer.full_sync_notify.notified().await;
                tokio::time::sleep(StdDuration::from_millis(600)).await;
                let enabled = full_syncer
                    .service
                    .db
                    .get_google_account()
                    .await
                    .ok()
                    .flatten()
                    .map(|a| a.settings.enabled)
                    .unwrap_or(false);
                if !enabled {
                    continue;
                }
                if let Err(e) = full_syncer.sync_now().await {
                    error!("background google calendar full sync failed: {e:?}");
                }
            }
        });
    }

    // ---------------- Core Sync Pipeline (caller holds sync_lock) ----------------

    async fn sync_inner(&self, do_pull: bool, do_push: bool) -> Result<GoogleSyncSummary> {
        let Some(acc) = self.service.db.get_google_account().await? else {
            bail!("Conta Google Agenda não conectada.");
        };
        if !acc.settings.enabled {
            return Ok(GoogleSyncSummary {
                synced_at: Utc::now(),
                ..Default::default()
            });
        }

        let access_token = self.ensure_access_token(&acc).await?;
        let mut summary = GoogleSyncSummary {
            synced_at: Utc::now(),
            ..Default::default()
        };

        // Phase 0: Drain pending offline deletes and updates
        if let Err(e) = self.drain_pending_mutations(&access_token).await {
            self.record_sync_error(&acc, &e).await;
            return Err(e);
        }

        // Phase 1: Pull incremental from Google -> Linity
        if do_pull && acc.settings.pull_enabled {
            match self.pull_from_google(&access_token).await {
                Ok((upserted, deleted, cal_count)) => {
                    summary.pulled_upserted = upserted;
                    summary.pulled_deleted = deleted;
                    summary.calendar_count = cal_count;
                }
                Err(e) => {
                    self.record_sync_error(&acc, &e).await;
                    return Err(e);
                }
            }
        }

        // Reload account in case settings/default_push_calendar updated
        let acc = self
            .service
            .db
            .get_google_account()
            .await?
            .unwrap_or(acc);

        // Phase 2: Push reconciled Linity -> Google
        if do_push && acc.settings.push_enabled {
            match self.push_to_google(&access_token, &acc).await {
                Ok((created, updated, deleted)) => {
                    summary.pushed_created = created;
                    summary.pushed_updated = updated;
                    summary.pushed_deleted = deleted;
                }
                Err(e) => {
                    self.record_sync_error(&acc, &e).await;
                    return Err(e);
                }
            }
        }

        let finished = Utc::now();
        summary.synced_at = finished;
        self.service
            .db
            .update_google_sync_state(Some(finished), None)
            .await?;
        info!(
            "google calendar sync complete: pulled +{} -{}, pushed +{} ~{} -{}",
            summary.pulled_upserted,
            summary.pulled_deleted,
            summary.pushed_created,
            summary.pushed_updated,
            summary.pushed_deleted
        );
        Ok(summary)
    }

    async fn ensure_access_token(&self, acc: &GoogleAccountRow) -> Result<String> {
        let now = Utc::now();
        if acc.token_expires_at > now + Duration::seconds(120) {
            return Ok(acc.access_token.clone());
        }
        if acc.refresh_token.trim().is_empty() {
            let msg = "Autorização do Google expirou — reconecte sua conta em Ajustes.";
            self.service
                .db
                .update_google_sync_state(None, Some(msg))
                .await?;
            let status = self.status().await?;
            self.emit_status(&status);
            bail!("{msg}");
        }

        match self
            .api
            .refresh_access_token(
                &self.service.config.google_client_id,
                &self.service.config.google_client_secret,
                &acc.refresh_token,
            )
            .await
        {
            Ok(resp) => {
                let new_exp = now + Duration::seconds(resp.expires_in.max(60));
                self.service
                    .db
                    .update_google_access_token(
                        &resp.access_token,
                        resp.refresh_token.as_deref(),
                        new_exp,
                    )
                    .await?;
                Ok(resp.access_token)
            }
            Err(GoogleApiError::InvalidGrant(_)) | Err(GoogleApiError::Unauthorized(_)) => {
                let msg = "Autorização do Google expirou — reconecte sua conta em Ajustes.";
                self.service
                    .db
                    .update_google_sync_state(None, Some(msg))
                    .await?;
                let status = self.status().await?;
                self.emit_status(&status);
                bail!("{msg}");
            }
            Err(e) => {
                let msg = e.to_string();
                self.service
                    .db
                    .update_google_sync_state(None, Some(&msg))
                    .await?;
                bail!("{msg}");
            }
        }
    }

    async fn drain_pending_mutations(&self, access_token: &str) -> Result<()> {
        let links = self.service.db.list_google_event_links().await?;
        for link in links {
            if link.pending_remote_delete {
                match self
                    .api
                    .delete_event(access_token, &link.google_calendar_id, &link.google_event_id)
                    .await
                {
                    Ok(()) | Err(GoogleApiError::NotFound404) | Err(GoogleApiError::Gone410) => {
                        self.service.db.delete_google_event_link(link.id).await?;
                    }
                    Err(e) => return Err(anyhow::anyhow!("{e}")),
                }
            } else if link.pending_remote_update && link.origin == "google" {
                if let Some(bid) = link.block_id {
                    self.drain_single_pending_update(access_token, bid).await?;
                } else {
                    self.service.db.delete_google_event_link(link.id).await?;
                }
            }
        }
        Ok(())
    }

    async fn drain_single_pending_update(&self, access_token: &str, block_id: Uuid) -> Result<()> {
        let Some(mut link) = self.service.db.find_google_link_by_block_id(block_id).await? else {
            return Ok(());
        };
        if !link.pending_remote_update || link.origin != "google" {
            return Ok(());
        }
        let Some(block) = self.service.db.get_time_block(block_id).await? else {
            self.service.db.delete_google_event_link(link.id).await?;
            return Ok(());
        };

        // Last-write-wins check against remote event
        match self
            .api
            .get_event(access_token, &link.google_calendar_id, &link.google_event_id)
            .await
        {
            Ok(remote) => {
                if remote.status == "cancelled" {
                    // Remote was deleted while offline; remove locally, reschedule, and notify
                    self.service.db.delete_time_block(block_id).await?;
                    self.service.db.delete_google_event_link(link.id).await?;
                    let _ = self.service.maybe_auto_reschedule("google_sync", 14).await;
                    self.service.emit(SseEvent::ScheduleUpdated {
                        changeset_id: None,
                        summary_pt: "Evento removido no Google Agenda foi sincronizado.".into(),
                    });
                    return Ok(());
                }
                if let (Some(rem_upd), Some(loc_upd)) = (remote.updated, link.local_updated_at) {
                    if rem_upd > loc_upd {
                        // Remote wins: immediately apply remote's newer version locally so callers
                        // never stay diverged even when pull doesn't follow.
                        let mut updated_blk = block.clone();
                        if let Some(title) = remote
                            .summary
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                        {
                            updated_blk.title = title.to_string();
                        }
                        if let (Some(s), Some(e)) = (remote.start_dt, remote.end_dt)
                            && e > s
                        {
                            updated_blk.start_at = s;
                            updated_blk.end_at = e;
                        }
                        self.service.db.update_time_block(&updated_blk).await?;
                        let now = Utc::now();
                        link.google_etag = remote.etag;
                        link.google_updated_at = Some(rem_upd);
                        link.local_payload_hash = compute_google_origin_hash(
                            &link.google_calendar_id,
                            &updated_blk.title,
                            updated_blk.start_at,
                            updated_blk.end_at,
                        );
                        link.pending_remote_update = false;
                        link.last_synced_at = now;
                        self.service.db.upsert_google_event_link(&link).await?;
                        let _ = self.service.maybe_auto_reschedule("google_sync", 14).await;
                        self.service.emit(SseEvent::ScheduleUpdated {
                            changeset_id: None,
                            summary_pt: "Versão mais recente do Google Agenda aplicada.".into(),
                        });
                        return Ok(());
                    }
                }
            }
            Err(GoogleApiError::NotFound404) | Err(GoogleApiError::Gone410) => {
                // Consistent with status == "cancelled": remove orphaned local block and link
                self.service.db.delete_time_block(block_id).await?;
                self.service.db.delete_google_event_link(link.id).await?;
                let _ = self.service.maybe_auto_reschedule("google_sync", 14).await;
                self.service.emit(SseEvent::ScheduleUpdated {
                    changeset_id: None,
                    summary_pt: "Evento ausente no Google Agenda foi removido localmente.".into(),
                });
                return Ok(());
            }
            Err(e) => return Err(anyhow::anyhow!("{e}")),
        }

        let req = UpsertRemoteEventRequest {
            summary: block.title.clone(),
            start_at: block.start_at,
            end_at: block.end_at,
            color_id: None,
            linity_managed: false,
            linity_origin: None,
            linity_block_id: None,
        };
        let patched = self
            .api
            .patch_event(
                access_token,
                &link.google_calendar_id,
                &link.google_event_id,
                &req,
            )
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))?;

        let now = Utc::now();
        link.google_etag = patched.etag;
        link.google_updated_at = patched.updated.or(Some(now));
        link.local_payload_hash = compute_google_origin_hash(
            &link.google_calendar_id,
            &block.title,
            block.start_at,
            block.end_at,
        );
        link.pending_remote_update = false;
        link.last_synced_at = now;
        self.service.db.upsert_google_event_link(&link).await?;
        Ok(())
    }

    async fn pull_from_google(&self, access_token: &str) -> Result<(u32, u32, u32)> {
        let now = Utc::now();
        let time_min = now - Duration::days(self.service.config.google_sync_past_days);
        let time_max = now + Duration::days(self.service.config.google_sync_future_days);

        let cals = self.service.db.list_google_calendars().await?;
        let pulled_cals: Vec<_> = cals
            .into_iter()
            .filter(|c| c.entry.pull_enabled && !c.entry.linity_owned)
            .collect();

        let mut upserted = 0u32;
        let mut deleted = 0u32;

        for cal in &pulled_cals {
            let cal_id = &cal.entry.calendar_id;
            let page_res = if let Some(ref st) = cal.sync_token {
                match self
                    .api
                    .list_events(
                        access_token,
                        cal_id,
                        &ListEventsQuery {
                            time_min: None,
                            time_max: None,
                            sync_token: Some(st.clone()),
                        },
                    )
                    .await
                {
                    Ok(p) => Ok(p),
                    Err(GoogleApiError::Gone410) => {
                        warn!("google sync_token expired (410) for {cal_id}; falling back to full window");
                        self.service
                            .db
                            .set_google_calendar_sync_token(cal_id, None)
                            .await?;
                        self.api
                            .list_events(
                                access_token,
                                cal_id,
                                &ListEventsQuery {
                                    time_min: Some(time_min),
                                    time_max: Some(time_max),
                                    sync_token: None,
                                },
                            )
                            .await
                    }
                    Err(e) => Err(e),
                }
            } else {
                self.api
                    .list_events(
                        access_token,
                        cal_id,
                        &ListEventsQuery {
                            time_min: Some(time_min),
                            time_max: Some(time_max),
                            sync_token: None,
                        },
                    )
                    .await
            };

            let page = match page_res {
                Ok(p) => p,
                Err(GoogleApiError::NotFound404) => {
                    warn!("google calendar {cal_id} returned 404 (deleted remotely); disabling pull");
                    let _ = self.service.db.disable_google_calendar_pull(cal_id).await;
                    continue;
                }
                Err(e) => return Err(anyhow::anyhow!("{e}")),
            };

            for ev in page.events {
                // Anti-loop: never import Linity-managed outbound events
                if ev.linity_managed {
                    continue;
                }

                let existing_link = self
                    .service
                    .db
                    .find_google_link_by_remote(cal_id, &ev.id)
                    .await?;

                if ev.status == "cancelled" {
                    if let Some(link) = existing_link {
                        if link.origin == "google" {
                            if let Some(bid) = link.block_id {
                                if self.service.db.delete_time_block(bid).await? {
                                    deleted += 1;
                                }
                            }
                            self.service.db.delete_google_event_link(link.id).await?;
                        }
                    }
                    continue;
                }

                // Ignore all-day events so we never lock 24h of the schedule
                if ev.is_all_day {
                    continue;
                }
                let (Some(start_at), Some(end_at)) = (ev.start_dt, ev.end_dt) else {
                    continue;
                };
                if end_at <= start_at {
                    continue;
                }

                let title = ev
                    .summary
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Compromisso (Google)")
                    .to_string();
                let new_hash = compute_google_origin_hash(cal_id, &title, start_at, end_at);

                if let Some(mut link) = existing_link {
                    if link.origin != "google"
                        || link.pending_remote_delete
                        || link.pending_remote_update
                    {
                        continue;
                    }
                    if let Some(bid) = link.block_id {
                        if let Some(mut blk) = self.service.db.get_time_block(bid).await? {
                            if link.local_payload_hash != new_hash
                                || blk.title != title
                                || blk.start_at != start_at
                                || blk.end_at != end_at
                            {
                                blk.title = title;
                                blk.start_at = start_at;
                                blk.end_at = end_at;
                                blk.is_locked = true;
                                self.service.db.update_time_block(&blk).await?;
                                link.google_etag = ev.etag;
                                link.google_updated_at = ev.updated;
                                link.local_payload_hash = new_hash;
                                link.last_synced_at = now;
                                self.service.db.upsert_google_event_link(&link).await?;
                                upserted += 1;
                            }
                        } else {
                            // Local block disappeared unexpectedly -> recreate
                            let new_blk = TimeBlock {
                                id: Uuid::new_v4(),
                                kind: BlockKind::Personal,
                                ref_id: None,
                                course_id: None,
                                title,
                                start_at,
                                end_at,
                                is_locked: true,
                                is_skipped: false,
                                absence_weight: 0,
                                status: BlockStatus::Planned,
                            };
                            self.service.db.insert_time_block(&new_blk).await?;
                            link.block_id = Some(new_blk.id);
                            link.reconcile_key = Some(format!("fixed:{}", new_blk.id));
                            link.google_etag = ev.etag;
                            link.google_updated_at = ev.updated;
                            link.local_payload_hash = new_hash;
                            link.last_synced_at = now;
                            self.service.db.upsert_google_event_link(&link).await?;
                            upserted += 1;
                        }
                    }
                } else {
                    let block = TimeBlock {
                        id: Uuid::new_v4(),
                        kind: BlockKind::Personal,
                        ref_id: None,
                        course_id: None,
                        title,
                        start_at,
                        end_at,
                        is_locked: true,
                        is_skipped: false,
                        absence_weight: 0,
                        status: BlockStatus::Planned,
                    };
                    self.service.db.insert_time_block(&block).await?;
                    self.service
                        .db
                        .upsert_google_event_link(&GoogleEventLinkRow {
                            id: Uuid::new_v4(),
                            block_id: Some(block.id),
                            origin: "google".into(),
                            reconcile_key: Some(format!("fixed:{}", block.id)),
                            google_calendar_id: cal_id.clone(),
                            google_event_id: ev.id,
                            google_etag: ev.etag,
                            google_updated_at: ev.updated,
                            local_payload_hash: new_hash,
                            local_updated_at: None,
                            pending_remote_update: false,
                            pending_remote_delete: false,
                            last_synced_at: now,
                        })
                        .await?;
                    upserted += 1;
                }
            }

            if let Some(next_tok) = page.next_sync_token {
                self.service
                    .db
                    .set_google_calendar_sync_token(cal_id, Some(&next_tok))
                    .await?;
            }
        }

        if upserted > 0 || deleted > 0 {
            let _ = self.service.maybe_auto_reschedule("google_sync", 14).await;
            self.service.emit(SseEvent::ScheduleUpdated {
                changeset_id: None,
                summary_pt: format!(
                    "Google Agenda sincronizado ({upserted} atualizado(s), {deleted} removido(s))."
                ),
            });
        }

        Ok((upserted, deleted, pulled_cals.len() as u32))
    }

    async fn push_to_google(
        &self,
        access_token: &str,
        acc: &GoogleAccountRow,
    ) -> Result<(u32, u32, u32)> {
        let now = Utc::now();
        let window_start = now - Duration::days(self.service.config.google_sync_past_days);
        let window_end = now + Duration::days(self.service.config.google_sync_future_days);
        let tz_offset = self.service.config.local_tz_offset_minutes;
        let offset = FixedOffset::east_opt(tz_offset * 60)
            .unwrap_or_else(|| FixedOffset::east_opt(-180 * 60).unwrap());

        let all_links = self.service.db.list_google_event_links().await?;
        let google_origin_blocks: HashSet<Uuid> = all_links
            .iter()
            .filter(|l| l.origin == "google")
            .filter_map(|l| l.block_id)
            .collect();

        let mut remaining_linity_links: Vec<GoogleEventLinkRow> = all_links
            .into_iter()
            .filter(|l| l.origin == "linity" && !l.pending_remote_delete)
            .collect();

        let all_time_blocks = self.service.db.list_time_blocks().await?;
        let all_blocks_by_id: HashMap<Uuid, &TimeBlock> =
            all_time_blocks.iter().map(|b| (b.id, b)).collect();

        let mut blocks: Vec<TimeBlock> = all_time_blocks
            .iter()
            .filter(|b| {
                !b.is_skipped
                    && b.status != BlockStatus::Skipped
                    && b.end_at > window_start
                    && b.start_at < window_end
                    && !google_origin_blocks.contains(&b.id)
                    && acc.settings.should_push_kind(b.kind)
            })
            .cloned()
            .collect();
        blocks.sort_by_key(|b| b.start_at);

        let tasks_by_id: HashMap<Uuid, Uuid> = self
            .service
            .db
            .list_tasks()
            .await?
            .into_iter()
            .map(|t| (t.id, t.project_id))
            .collect();
        let projects_by_id: HashMap<Uuid, (String, String)> = self
            .service
            .db
            .list_projects()
            .await?
            .into_iter()
            .map(|p| (p.id, (p.name, p.color_token)))
            .collect();
        let mut project_maps: HashMap<Uuid, GoogleProjectCalendarMap> = self
            .service
            .db
            .list_google_project_maps()
            .await?
            .into_iter()
            .map(|m| (m.project_id, m))
            .collect();

        let mut default_cal_id = acc.settings.default_push_calendar_id.clone();

        let mut task_counters: HashMap<Uuid, usize> = HashMap::new();
        let mut habit_counters: HashMap<(Uuid, i32, u32), usize> = HashMap::new();

        let mut created = 0u32;
        let mut updated = 0u32;
        let mut deleted = 0u32;

        for block in &blocks {
            let occ_index = match (block.kind, block.ref_id) {
                (BlockKind::Task, Some(tid)) => {
                    let c = task_counters.entry(tid).or_insert(0);
                    let idx = *c;
                    *c += 1;
                    idx
                }
                (BlockKind::Habit, Some(hid)) => {
                    let iso = block.start_at.with_timezone(&offset).date_naive().iso_week();
                    let c = habit_counters.entry((hid, iso.year(), iso.week())).or_insert(0);
                    let idx = *c;
                    *c += 1;
                    idx
                }
                _ => 0,
            };
            let reconcile_key = compute_reconcile_key(block, occ_index, tz_offset);

            let project_info = if block.kind == BlockKind::Task {
                block
                    .ref_id
                    .and_then(|tid| tasks_by_id.get(&tid).copied())
                    .map(|pid| (pid, projects_by_id.get(&pid).cloned()))
            } else {
                None
            };
            let project_color = project_info
                .as_ref()
                .and_then(|(_, opt)| opt.as_ref().map(|(_, c)| c.as_str()));

            // Resolve target calendar ID
            let target_calendar_id = if let Some((pid, ref opt_proj)) = project_info {
                if let Some(m) = project_maps.get(&pid)
                    && m.is_explicit_override
                {
                    m.google_calendar_id.clone()
                } else if acc.settings.push_mode == GooglePushMode::PerProject {
                    if let Some(m) = project_maps.get(&pid) {
                        m.google_calendar_id.clone()
                    } else {
                        let pname = opt_proj
                            .as_ref()
                            .map(|(n, _)| n.as_str())
                            .unwrap_or("Projeto");
                        let new_cal_id = self
                            .create_linity_calendar(access_token, &format!("Linity · {pname}"))
                            .await?;
                        let new_map = GoogleProjectCalendarMap {
                            project_id: pid,
                            google_calendar_id: new_cal_id.clone(),
                            auto_created: true,
                            is_explicit_override: false,
                        };
                        self.service.db.upsert_google_project_map(&new_map).await?;
                        project_maps.insert(pid, new_map);
                        new_cal_id
                    }
                } else {
                    self.ensure_default_push_calendar(access_token, &mut default_cal_id)
                        .await?
                }
            } else {
                self.ensure_default_push_calendar(access_token, &mut default_cal_id)
                    .await?
            };

            let color_id = google_color_id_for_block(block.kind, project_color);
            let payload_hash = compute_linity_payload_hash(
                &target_calendar_id,
                &block.title,
                block.start_at,
                block.end_at,
                color_id,
                block.status,
            );

            // Match existing linity link: first by exact block_id, then by stable reconcile_key
            let matched_pos = remaining_linity_links
                .iter()
                .position(|l| l.block_id == Some(block.id))
                .or_else(|| {
                    remaining_linity_links
                        .iter()
                        .position(|l| l.reconcile_key.as_deref() == Some(reconcile_key.as_str()))
                });

            let req = UpsertRemoteEventRequest {
                summary: block.title.clone(),
                start_at: block.start_at,
                end_at: block.end_at,
                color_id: Some(color_id.to_string()),
                linity_managed: true,
                linity_origin: Some("linity".into()),
                linity_block_id: Some(block.id),
            };

            if let Some(pos) = matched_pos {
                let mut link = remaining_linity_links.swap_remove(pos);
                if link.google_calendar_id == target_calendar_id
                    && link.local_payload_hash == payload_hash
                {
                    // Zero Google API calls — just refresh block_id / reconcile_key in SQLite if UUID churned
                    if link.block_id != Some(block.id)
                        || link.reconcile_key.as_deref() != Some(reconcile_key.as_str())
                    {
                        link.block_id = Some(block.id);
                        link.reconcile_key = Some(reconcile_key);
                        self.service.db.upsert_google_event_link(&link).await?;
                    }
                    continue;
                }

                if link.google_calendar_id == target_calendar_id {
                    match self
                        .api
                        .patch_event(
                            access_token,
                            &link.google_calendar_id,
                            &link.google_event_id,
                            &req,
                        )
                        .await
                    {
                        Ok(patched) => {
                            link.block_id = Some(block.id);
                            link.reconcile_key = Some(reconcile_key);
                            link.google_etag = patched.etag;
                            link.google_updated_at = patched.updated.or(Some(now));
                            link.local_payload_hash = payload_hash;
                            link.last_synced_at = now;
                            self.service.db.upsert_google_event_link(&link).await?;
                            updated += 1;
                        }
                        Err(GoogleApiError::NotFound404) | Err(GoogleApiError::Gone410) => {
                            let recreated = self
                                .api
                                .create_event(access_token, &target_calendar_id, &req)
                                .await
                                .map_err(|e| anyhow::anyhow!("{e}"))?;
                            link.block_id = Some(block.id);
                            link.reconcile_key = Some(reconcile_key);
                            link.google_event_id = recreated.id;
                            link.google_etag = recreated.etag;
                            link.google_updated_at = recreated.updated.or(Some(now));
                            link.local_payload_hash = payload_hash;
                            link.last_synced_at = now;
                            self.service.db.upsert_google_event_link(&link).await?;
                            created += 1;
                        }
                        Err(e) => return Err(anyhow::anyhow!("{e}")),
                    }
                } else {
                    // Calendar changed (mode switch or project remap): create in new calendar, delete from old
                    let moved = self
                        .api
                        .create_event(access_token, &target_calendar_id, &req)
                        .await
                        .map_err(|e| anyhow::anyhow!("{e}"))?;
                    match self
                        .api
                        .delete_event(
                            access_token,
                            &link.google_calendar_id,
                            &link.google_event_id,
                        )
                        .await
                    {
                        Ok(())
                        | Err(GoogleApiError::NotFound404)
                        | Err(GoogleApiError::Gone410) => {}
                        Err(e) => warn!("failed to remove old moved event: {e:?}"),
                    }
                    link.block_id = Some(block.id);
                    link.reconcile_key = Some(reconcile_key);
                    link.google_calendar_id = target_calendar_id;
                    link.google_event_id = moved.id;
                    link.google_etag = moved.etag;
                    link.google_updated_at = moved.updated.or(Some(now));
                    link.local_payload_hash = payload_hash;
                    link.last_synced_at = now;
                    self.service.db.upsert_google_event_link(&link).await?;
                    updated += 1;
                }
            } else {
                let remote = self
                    .api
                    .create_event(access_token, &target_calendar_id, &req)
                    .await
                    .map_err(|e| anyhow::anyhow!("{e}"))?;
                self.service
                    .db
                    .upsert_google_event_link(&GoogleEventLinkRow {
                        id: Uuid::new_v4(),
                        block_id: Some(block.id),
                        origin: "linity".into(),
                        reconcile_key: Some(reconcile_key),
                        google_calendar_id: target_calendar_id,
                        google_event_id: remote.id,
                        google_etag: remote.etag,
                        google_updated_at: remote.updated.or(Some(now)),
                        local_payload_hash: payload_hash,
                        local_updated_at: None,
                        pending_remote_update: false,
                        pending_remote_delete: false,
                        last_synced_at: now,
                    })
                    .await?;
                created += 1;
            }
        }

        // Remove stale linity-pushed events inside the sync window that are no longer eligible.
        // NEVER delete historical pushed events whose block ended before `window_start`.
        for stale in remaining_linity_links {
            let is_historical = stale
                .block_id
                .and_then(|bid| all_blocks_by_id.get(&bid))
                .map(|b| {
                    b.end_at <= window_start
                        && !b.is_skipped
                        && b.status != BlockStatus::Skipped
                        && acc.settings.should_push_kind(b.kind)
                })
                .unwrap_or(false);
            if is_historical {
                continue;
            }
            match self
                .api
                .delete_event(
                    access_token,
                    &stale.google_calendar_id,
                    &stale.google_event_id,
                )
                .await
            {
                Ok(()) | Err(GoogleApiError::NotFound404) | Err(GoogleApiError::Gone410) => {
                    self.service.db.delete_google_event_link(stale.id).await?;
                    deleted += 1;
                }
                Err(e) => return Err(anyhow::anyhow!("{e}")),
            }
        }

        Ok((created, updated, deleted))
    }

    async fn ensure_default_push_calendar(
        &self,
        access_token: &str,
        cached: &mut Option<String>,
    ) -> Result<String> {
        if let Some(ref cid) = *cached {
            return Ok(cid.clone());
        }
        let created_id = self.create_linity_calendar(access_token, "Linity").await?;
        self.service
            .db
            .set_google_default_push_calendar(&created_id)
            .await?;
        *cached = Some(created_id.clone());
        Ok(created_id)
    }

    async fn create_linity_calendar(&self, access_token: &str, summary: &str) -> Result<String> {
        let tz = google_tz_name(self.service.config.local_tz_offset_minutes);
        let remote = self
            .api
            .create_calendar(access_token, summary, tz)
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        self.service
            .db
            .upsert_google_calendars(
                &[GoogleCalendarEntry {
                    calendar_id: remote.id.clone(),
                    summary: remote.summary,
                    background_color: remote.background_color,
                    is_primary: false,
                    access_role: "owner".into(),
                    linity_owned: true,
                    pull_enabled: false,
                }],
                false,
            )
            .await?;
        Ok(remote.id)
    }

    async fn record_sync_error(&self, acc: &GoogleAccountRow, err: &anyhow::Error) {
        let msg = err.to_string();
        let _ = self
            .service
            .db
            .update_google_sync_state(None, Some(&msg))
            .await;
        self.service.emit(SseEvent::GoogleCalendarUpdated {
            connected: true,
            account_email: Some(acc.account_email.clone()),
            last_sync_at: acc.last_sync_at,
            last_sync_error: Some(msg),
        });
    }

    fn emit_status(&self, status: &GoogleCalendarStatus) {
        self.service.emit(SseEvent::GoogleCalendarUpdated {
            connected: status.connected,
            account_email: status.account_email.clone(),
            last_sync_at: status.last_sync_at,
            last_sync_error: status.last_sync_error.clone(),
        });
    }
}

fn google_tz_name(offset_minutes: i32) -> &'static str {
    match offset_minutes {
        -180 => "America/Sao_Paulo",
        -240 => "America/Manaus",
        -300 => "America/Bogota",
        0 => "UTC",
        _ => "America/Sao_Paulo",
    }
}

fn compute_google_origin_hash(
    calendar_id: &str,
    title: &str,
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(calendar_id.as_bytes());
    hasher.update(b"|");
    hasher.update(title.as_bytes());
    hasher.update(b"|");
    hasher.update(start_at.timestamp().to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(end_at.timestamp().to_string().as_bytes());
    hex::encode(hasher.finalize())
}

fn compute_linity_payload_hash(
    calendar_id: &str,
    title: &str,
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
    color_id: &str,
    status: BlockStatus,
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(calendar_id.as_bytes());
    hasher.update(b"|");
    hasher.update(title.as_bytes());
    hasher.update(b"|");
    hasher.update(start_at.timestamp().to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(end_at.timestamp().to_string().as_bytes());
    hasher.update(b"|");
    hasher.update(color_id.as_bytes());
    hasher.update(b"|");
    hasher.update(status.as_str().as_bytes());
    hex::encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use async_trait::async_trait;
    use chrono::{Duration, Utc};
    use routine_core::api::SseEvent;
    use routine_core::google_calendar::{
        GooglePushMode, ProjectCalendarAssignment, UpdateGoogleCalendarSettingsRequest,
    };
    use routine_core::{
        BlockKind, BlockStatus, Priority, Project, ProjectStatus, Task, TaskStatus, TimeBlock,
    };
    use uuid::Uuid;

    use crate::config::AppConfig;
    use crate::db::Database;
    use crate::google_calendar::client::{
        GoogleApiError, GoogleCalendarApi, ListEventsQuery, OAuthTokenResponse, RemoteCalendar,
        RemoteEvent, RemoteEventsPage, UpsertRemoteEventRequest,
    };
    use crate::service::RoutineService;

    #[derive(Default)]
    struct MockState {
        email: String,
        calendars: Vec<RemoteCalendar>,
        events: HashMap<String, Vec<RemoteEvent>>,
        fail_sync_token_410: bool,
        fail_network: bool,
        fail_invalid_grant: bool,
        created_events: u32,
        patched_events: u32,
        deleted_events: u32,
        created_calendars: Vec<String>,
        next_id: u32,
    }

    struct MockGoogleApi {
        state: Mutex<MockState>,
    }

    impl MockGoogleApi {
        fn new() -> Self {
            let mut s = MockState {
                email: "pedro@example.com".into(),
                ..Default::default()
            };
            s.calendars.push(RemoteCalendar {
                id: "primary".into(),
                summary: "Principal".into(),
                background_color: Some("#4285F4".into()),
                primary: true,
                access_role: "owner".into(),
            });
            s.calendars.push(RemoteCalendar {
                id: "cal_work".into(),
                summary: "Trabalho".into(),
                background_color: Some("#0B8043".into()),
                primary: false,
                access_role: "writer".into(),
            });
            Self {
                state: Mutex::new(s),
            }
        }
    }

    #[async_trait]
    impl GoogleCalendarApi for MockGoogleApi {
        async fn exchange_code(
            &self,
            _client_id: &str,
            _client_secret: &str,
            _redirect_uri: &str,
            _code: &str,
        ) -> Result<OAuthTokenResponse, GoogleApiError> {
            Ok(OAuthTokenResponse {
                access_token: "acc-1".into(),
                refresh_token: Some("ref-1".into()),
                expires_in: 3600,
            })
        }

        async fn refresh_access_token(
            &self,
            _client_id: &str,
            _client_secret: &str,
            _refresh_token: &str,
        ) -> Result<OAuthTokenResponse, GoogleApiError> {
            let s = self.state.lock().unwrap();
            if s.fail_invalid_grant {
                return Err(GoogleApiError::InvalidGrant("token revoked".into()));
            }
            Ok(OAuthTokenResponse {
                access_token: "acc-refreshed".into(),
                refresh_token: None,
                expires_in: 3600,
            })
        }

        async fn get_userinfo_email(&self, _access_token: &str) -> Result<String, GoogleApiError> {
            Ok(self.state.lock().unwrap().email.clone())
        }

        async fn list_calendars(
            &self,
            _access_token: &str,
        ) -> Result<Vec<RemoteCalendar>, GoogleApiError> {
            let s = self.state.lock().unwrap();
            if s.fail_network {
                return Err(GoogleApiError::Other("offline".into()));
            }
            Ok(s.calendars.clone())
        }

        async fn create_calendar(
            &self,
            _access_token: &str,
            summary: &str,
            _time_zone: &str,
        ) -> Result<RemoteCalendar, GoogleApiError> {
            let mut s = self.state.lock().unwrap();
            if s.fail_network {
                return Err(GoogleApiError::Other("offline".into()));
            }
            s.next_id += 1;
            let cal = RemoteCalendar {
                id: format!("linity-cal-{}", s.next_id),
                summary: summary.to_string(),
                background_color: Some("#7986CB".into()),
                primary: false,
                access_role: "owner".into(),
            };
            s.created_calendars.push(summary.to_string());
            s.calendars.push(cal.clone());
            Ok(cal)
        }

        async fn list_events(
            &self,
            _access_token: &str,
            calendar_id: &str,
            query: &ListEventsQuery,
        ) -> Result<RemoteEventsPage, GoogleApiError> {
            let mut s = self.state.lock().unwrap();
            if s.fail_network {
                return Err(GoogleApiError::Other("offline".into()));
            }
            if query.sync_token.is_some() && s.fail_sync_token_410 {
                s.fail_sync_token_410 = false;
                return Err(GoogleApiError::Gone410);
            }
            let events = s.events.get(calendar_id).cloned().unwrap_or_default();
            Ok(RemoteEventsPage {
                events,
                next_sync_token: Some(format!("sync-tok-{calendar_id}")),
            })
        }

        async fn get_event(
            &self,
            _access_token: &str,
            calendar_id: &str,
            event_id: &str,
        ) -> Result<RemoteEvent, GoogleApiError> {
            let s = self.state.lock().unwrap();
            if s.fail_network {
                return Err(GoogleApiError::Other("offline".into()));
            }
            s.events
                .get(calendar_id)
                .and_then(|list| list.iter().find(|e| e.id == event_id).cloned())
                .ok_or(GoogleApiError::NotFound404)
        }

        async fn create_event(
            &self,
            _access_token: &str,
            calendar_id: &str,
            req: &UpsertRemoteEventRequest,
        ) -> Result<RemoteEvent, GoogleApiError> {
            let mut s = self.state.lock().unwrap();
            if s.fail_network {
                return Err(GoogleApiError::Other("offline".into()));
            }
            s.next_id += 1;
            s.created_events += 1;
            let ev = RemoteEvent {
                id: format!("gev-{}", s.next_id),
                status: "confirmed".into(),
                summary: Some(req.summary.clone()),
                start_dt: Some(req.start_at),
                end_dt: Some(req.end_at),
                is_all_day: false,
                etag: Some(format!("etag-{}", s.next_id)),
                updated: Some(Utc::now()),
                linity_managed: req.linity_managed,
                linity_origin: req.linity_origin.clone(),
                linity_block_id: req.linity_block_id.map(|u| u.to_string()),
            };
            s.events
                .entry(calendar_id.to_string())
                .or_default()
                .push(ev.clone());
            Ok(ev)
        }

        async fn patch_event(
            &self,
            _access_token: &str,
            calendar_id: &str,
            event_id: &str,
            req: &UpsertRemoteEventRequest,
        ) -> Result<RemoteEvent, GoogleApiError> {
            let mut s = self.state.lock().unwrap();
            if s.fail_network {
                return Err(GoogleApiError::Other("offline".into()));
            }
            s.patched_events += 1;
            let patch_num = s.patched_events;
            let list = s.events.entry(calendar_id.to_string()).or_default();
            let ev = list
                .iter_mut()
                .find(|e| e.id == event_id)
                .ok_or(GoogleApiError::NotFound404)?;
            ev.summary = Some(req.summary.clone());
            ev.start_dt = Some(req.start_at);
            ev.end_dt = Some(req.end_at);
            ev.etag = Some(format!("etag-patched-{patch_num}"));
            ev.updated = Some(Utc::now());
            Ok(ev.clone())
        }

        async fn delete_event(
            &self,
            _access_token: &str,
            calendar_id: &str,
            event_id: &str,
        ) -> Result<(), GoogleApiError> {
            let mut s = self.state.lock().unwrap();
            if s.fail_network {
                return Err(GoogleApiError::Other("offline".into()));
            }
            s.deleted_events += 1;
            if let Some(list) = s.events.get_mut(calendar_id) {
                let before = list.len();
                list.retain(|e| e.id != event_id);
                if list.len() == before {
                    return Err(GoogleApiError::NotFound404);
                }
            }
            Ok(())
        }
    }

    async fn setup_syncer() -> (RoutineService, Arc<MockGoogleApi>, GoogleCalendarSyncer) {
        let mut cfg = AppConfig::from_env();
        cfg.database_url = "sqlite::memory:".into();
        cfg.google_client_id = "cid".into();
        cfg.google_client_secret = "csec".into();
        cfg.google_redirect_uri = Some("https://box.tail.ts.net/oauth/google/callback".into());
        let db = Database::connect(&cfg.database_url).await.unwrap();
        let service = RoutineService::new(db, cfg);
        let api = Arc::new(MockGoogleApi::new());
        let syncer = GoogleCalendarSyncer::new(service.clone(), api.clone());
        let (_, state) = syncer.create_auth_url_with_state().await.unwrap();
        syncer.complete_oauth_callback("code-1", &state).await.unwrap();
        (service, api, syncer)
    }

    #[tokio::test]
    async fn pull_creates_locked_blocks_ignores_all_day_and_handles_410_gone() {
        let (service, api, syncer) = setup_syncer().await;
        let now = Utc::now();
        {
            let mut s = api.state.lock().unwrap();
            s.events.insert(
                "primary".into(),
                vec![
                    RemoteEvent {
                        id: "ev-timed".into(),
                        status: "confirmed".into(),
                        summary: Some("Consulta médica".into()),
                        start_dt: Some(now + Duration::hours(4)),
                        end_dt: Some(now + Duration::hours(5)),
                        is_all_day: false,
                        etag: Some("e1".into()),
                        updated: Some(now),
                        linity_managed: false,
                        linity_origin: None,
                        linity_block_id: None,
                    },
                    RemoteEvent {
                        id: "ev-holiday".into(),
                        status: "confirmed".into(),
                        summary: Some("Feriado".into()),
                        start_dt: None,
                        end_dt: None,
                        is_all_day: true,
                        etag: Some("e2".into()),
                        updated: Some(now),
                        linity_managed: false,
                        linity_origin: None,
                        linity_block_id: None,
                    },
                ],
            );
        }

        let (summary, _) = syncer.sync_now().await.unwrap();
        assert_eq!(summary.pulled_upserted, 1);
        let blocks = service.db.list_time_blocks().await.unwrap();
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].title, "Consulta médica");
        assert!(blocks[0].is_locked);
        assert!(blocks[0].ref_id.is_none());

        api.state.lock().unwrap().fail_sync_token_410 = true;
        let (summary2, _) = syncer.sync_now().await.unwrap();
        assert_eq!(summary2.pulled_upserted, 0);
        assert_eq!(service.db.list_time_blocks().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn anti_loop_never_reimports_linity_managed_events_on_same_calendar() {
        let (service, _api, syncer) = setup_syncer().await;
        syncer
            .update_settings(UpdateGoogleCalendarSettingsRequest {
                default_push_calendar_id: Some(Some("primary".into())),
                pull_calendar_ids: Some(vec!["primary".into()]),
                ..Default::default()
            })
            .await
            .unwrap();

        let now = Utc::now();
        let proj = Project {
            id: Uuid::new_v4(),
            name: "TCC".into(),
            description: String::new(),
            priority: Priority::High,
            color_token: "primary".into(),
            deadline_at: None,
            status: ProjectStatus::Active,
            created_at: now,
        };
        service.db.insert_project(&proj).await.unwrap();
        let task = Task {
            id: Uuid::new_v4(),
            project_id: proj.id,
            parent_task_id: None,
            title: "Revisar bibliografia".into(),
            notes: String::new(),
            estimated_minutes: 60,
            actual_minutes: 0,
            remaining_minutes: 60,
            deadline_at: None,
            priority_override: None,
            min_chunk_minutes: 30,
            max_chunk_minutes: 60,
            status: TaskStatus::Todo,
            depends_on: vec![],
            created_at: now,
        };
        service.db.insert_task(&task).await.unwrap();
        let blk = TimeBlock {
            id: Uuid::new_v4(),
            kind: BlockKind::Task,
            ref_id: Some(task.id),
            course_id: None,
            title: "[TCC] Revisar bibliografia".into(),
            start_at: now + Duration::hours(3),
            end_at: now + Duration::hours(4),
            is_locked: false,
            is_skipped: false,
            absence_weight: 0,
            status: BlockStatus::Planned,
        };
        service.db.insert_time_block(&blk).await.unwrap();

        let (s1, _) = syncer.sync_now().await.unwrap();
        assert_eq!(s1.pushed_created, 1);
        assert_eq!(s1.pulled_upserted, 0);

        let (s2, _) = syncer.sync_now().await.unwrap();
        assert_eq!(s2.pulled_upserted, 0);
        assert_eq!(service.db.list_time_blocks().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn reschedule_uuid_churn_reconciles_in_place_without_delete_create() {
        let (service, api, syncer) = setup_syncer().await;
        let now = Utc::now();
        let proj = Project {
            id: Uuid::new_v4(),
            name: "App".into(),
            description: String::new(),
            priority: Priority::High,
            color_token: "primary".into(),
            deadline_at: None,
            status: ProjectStatus::Active,
            created_at: now,
        };
        service.db.insert_project(&proj).await.unwrap();
        let task = Task {
            id: Uuid::new_v4(),
            project_id: proj.id,
            parent_task_id: None,
            title: "Build feature".into(),
            notes: String::new(),
            estimated_minutes: 60,
            actual_minutes: 0,
            remaining_minutes: 60,
            deadline_at: None,
            priority_override: None,
            min_chunk_minutes: 60,
            max_chunk_minutes: 60,
            status: TaskStatus::Todo,
            depends_on: vec![],
            created_at: now,
        };
        service.db.insert_task(&task).await.unwrap();
        let b1 = TimeBlock {
            id: Uuid::new_v4(),
            kind: BlockKind::Task,
            ref_id: Some(task.id),
            course_id: None,
            title: "[App] Build feature".into(),
            start_at: now + Duration::hours(2),
            end_at: now + Duration::hours(3),
            is_locked: false,
            is_skipped: false,
            absence_weight: 0,
            status: BlockStatus::Planned,
        };
        service.db.insert_time_block(&b1).await.unwrap();

        let (s1, _) = syncer.sync_now().await.unwrap();
        assert_eq!(s1.pushed_created, 1);

        let b2 = TimeBlock {
            id: Uuid::new_v4(),
            ..b1.clone()
        };
        service
            .db
            .apply_schedule_with_changeset("test", "same", &[b2.clone()])
            .await
            .unwrap();
        let (s2, _) = syncer.sync_now().await.unwrap();
        assert_eq!(s2.pushed_created, 0);
        assert_eq!(s2.pushed_updated, 0);
        assert_eq!(s2.pushed_deleted, 0);

        let b3 = TimeBlock {
            id: Uuid::new_v4(),
            start_at: now + Duration::hours(4),
            end_at: now + Duration::hours(5),
            ..b2
        };
        service
            .db
            .apply_schedule_with_changeset("test", "moved", &[b3])
            .await
            .unwrap();
        let (s3, _) = syncer.sync_now().await.unwrap();
        assert_eq!(s3.pushed_created, 0);
        assert_eq!(s3.pushed_updated, 1);
        assert_eq!(s3.pushed_deleted, 0);
        assert_eq!(api.state.lock().unwrap().deleted_events, 0);
    }

    #[tokio::test]
    async fn push_mode_per_project_vs_single_calendar_preserves_explicit_overrides() {
        let (service, api, syncer) = setup_syncer().await;
        let now = Utc::now();
        let proj_a = Project {
            id: Uuid::new_v4(),
            name: "Projeto A".into(),
            description: String::new(),
            priority: Priority::High,
            color_token: "primary".into(),
            deadline_at: None,
            status: ProjectStatus::Active,
            created_at: now,
        };
        let proj_b = Project {
            id: Uuid::new_v4(),
            name: "Projeto B".into(),
            description: String::new(),
            priority: Priority::Medium,
            color_token: "secondary".into(),
            deadline_at: None,
            status: ProjectStatus::Active,
            created_at: now,
        };
        service.db.insert_project(&proj_a).await.unwrap();
        service.db.insert_project(&proj_b).await.unwrap();

        let task_a = Task {
            id: Uuid::new_v4(),
            project_id: proj_a.id,
            parent_task_id: None,
            title: "Task A".into(),
            notes: String::new(),
            estimated_minutes: 60,
            actual_minutes: 0,
            remaining_minutes: 60,
            deadline_at: None,
            priority_override: None,
            min_chunk_minutes: 60,
            max_chunk_minutes: 60,
            status: TaskStatus::Todo,
            depends_on: vec![],
            created_at: now,
        };
        let task_b = Task {
            id: Uuid::new_v4(),
            project_id: proj_b.id,
            title: "Task B".into(),
            ..task_a.clone()
        };
        service.db.insert_task(&task_a).await.unwrap();
        service.db.insert_task(&task_b).await.unwrap();

        let ba = TimeBlock {
            id: Uuid::new_v4(),
            kind: BlockKind::Task,
            ref_id: Some(task_a.id),
            course_id: None,
            title: "[Projeto A] Task A".into(),
            start_at: now + Duration::hours(2),
            end_at: now + Duration::hours(3),
            is_locked: false,
            is_skipped: false,
            absence_weight: 0,
            status: BlockStatus::Planned,
        };
        let bb = TimeBlock {
            id: Uuid::new_v4(),
            ref_id: Some(task_b.id),
            title: "[Projeto B] Task B".into(),
            start_at: now + Duration::hours(4),
            end_at: now + Duration::hours(5),
            ..ba.clone()
        };
        service.db.insert_time_block(&ba).await.unwrap();
        service.db.insert_time_block(&bb).await.unwrap();

        syncer
            .update_settings(UpdateGoogleCalendarSettingsRequest {
                push_mode: Some(GooglePushMode::PerProject),
                project_maps: Some(vec![ProjectCalendarAssignment {
                    project_id: proj_b.id,
                    google_calendar_id: Some("cal_work".into()),
                }]),
                ..Default::default()
            })
            .await
            .unwrap();

        syncer.sync_now().await.unwrap();
        let link_a1 = service.db.find_google_link_by_block_id(ba.id).await.unwrap().unwrap();
        let link_b1 = service.db.find_google_link_by_block_id(bb.id).await.unwrap().unwrap();
        assert_eq!(link_b1.google_calendar_id, "cal_work");
        let auto_cal_a = link_a1.google_calendar_id.clone();
        assert_ne!(auto_cal_a, "cal_work");

        syncer
            .update_settings(UpdateGoogleCalendarSettingsRequest {
                push_mode: Some(GooglePushMode::SingleCalendar),
                ..Default::default()
            })
            .await
            .unwrap();
        syncer.sync_now().await.unwrap();

        let status = syncer.status().await.unwrap();
        let default_cal = status.settings.default_push_calendar_id.clone().unwrap();
        let link_a2 = service.db.find_google_link_by_block_id(ba.id).await.unwrap().unwrap();
        let link_b2 = service.db.find_google_link_by_block_id(bb.id).await.unwrap().unwrap();
        assert_eq!(link_a2.google_calendar_id, default_cal);
        assert_eq!(link_b2.google_calendar_id, "cal_work");

        let created_count_before = api.state.lock().unwrap().created_calendars.len();
        syncer
            .update_settings(UpdateGoogleCalendarSettingsRequest {
                push_mode: Some(GooglePushMode::PerProject),
                ..Default::default()
            })
            .await
            .unwrap();
        syncer.sync_now().await.unwrap();
        let link_a3 = service.db.find_google_link_by_block_id(ba.id).await.unwrap().unwrap();
        assert_eq!(link_a3.google_calendar_id, auto_cal_a);
        assert_eq!(
            api.state.lock().unwrap().created_calendars.len(),
            created_count_before
        );
    }

    #[tokio::test]
    async fn offline_edit_and_delete_on_google_origin_block_drain_with_last_write_wins() {
        let (service, api, syncer) = setup_syncer().await;
        let now = Utc::now();
        api.state.lock().unwrap().events.insert(
            "primary".into(),
            vec![
                RemoteEvent {
                    id: "ev-edit".into(),
                    status: "confirmed".into(),
                    summary: Some("Original".into()),
                    start_dt: Some(now + Duration::hours(2)),
                    end_dt: Some(now + Duration::hours(3)),
                    is_all_day: false,
                    etag: Some("e1".into()),
                    updated: Some(now - Duration::minutes(10)),
                    linity_managed: false,
                    linity_origin: None,
                    linity_block_id: None,
                },
                RemoteEvent {
                    id: "ev-del".into(),
                    status: "confirmed".into(),
                    summary: Some("Apagar".into()),
                    start_dt: Some(now + Duration::hours(5)),
                    end_dt: Some(now + Duration::hours(6)),
                    is_all_day: false,
                    etag: Some("e2".into()),
                    updated: Some(now - Duration::minutes(10)),
                    linity_managed: false,
                    linity_origin: None,
                    linity_block_id: None,
                },
            ],
        );

        syncer.sync_now().await.unwrap();
        let blocks = service.db.list_time_blocks().await.unwrap();
        let mut edit_blk = blocks
            .iter()
            .find(|b| b.title == "Original")
            .unwrap()
            .clone();
        let del_blk = blocks.iter().find(|b| b.title == "Apagar").unwrap().clone();

        api.state.lock().unwrap().fail_network = true;
        edit_blk.title = "Editado Offline".into();
        service.db.update_time_block(&edit_blk).await.unwrap();
        let _ = syncer.sync_block_updated(edit_blk.id).await;

        let _ = syncer.sync_block_deleted(del_blk.id).await;
        service.db.delete_time_block(del_blk.id).await.unwrap();

        let edit_link = service
            .db
            .find_google_link_by_block_id(edit_blk.id)
            .await
            .unwrap()
            .unwrap();
        assert!(edit_link.pending_remote_update);

        api.state.lock().unwrap().fail_network = false;
        syncer.sync_now().await.unwrap();

        let remote_primary = api
            .state
            .lock()
            .unwrap()
            .events
            .get("primary")
            .cloned()
            .unwrap();
        assert!(remote_primary.iter().all(|e| e.id != "ev-del"));
        let ev_edit = remote_primary.iter().find(|e| e.id == "ev-edit").unwrap();
        assert_eq!(ev_edit.summary.as_deref(), Some("Editado Offline"));
        assert!(service.db.get_time_block(del_blk.id).await.unwrap().is_none());

        api.state.lock().unwrap().fail_network = true;
        edit_blk.title = "Local Antigo".into();
        service.db.update_time_block(&edit_blk).await.unwrap();
        let _ = syncer.sync_block_updated(edit_blk.id).await;

        {
            let mut s = api.state.lock().unwrap();
            let ev = s
                .events
                .get_mut("primary")
                .unwrap()
                .iter_mut()
                .find(|e| e.id == "ev-edit")
                .unwrap();
            ev.summary = Some("Google Mais Novo".into());
            ev.updated = Some(Utc::now() + Duration::minutes(5));
            s.fail_network = false;
        }
        syncer.sync_now().await.unwrap();
        let after = service.db.get_time_block(edit_blk.id).await.unwrap().unwrap();
        assert_eq!(after.title, "Google Mais Novo");
    }

    #[tokio::test]
    async fn deselecting_pull_calendar_purges_local_future_blocks_without_touching_google() {
        let (service, api, syncer) = setup_syncer().await;
        let now = Utc::now();
        api.state.lock().unwrap().events.insert(
            "cal_work".into(),
            vec![RemoteEvent {
                id: "ev-work-1".into(),
                status: "confirmed".into(),
                summary: Some("Daily".into()),
                start_dt: Some(now + Duration::hours(3)),
                end_dt: Some(now + Duration::hours(4)),
                is_all_day: false,
                etag: Some("ew1".into()),
                updated: Some(now),
                linity_managed: false,
                linity_origin: None,
                linity_block_id: None,
            }],
        );
        syncer
            .update_settings(UpdateGoogleCalendarSettingsRequest {
                pull_calendar_ids: Some(vec!["primary".into(), "cal_work".into()]),
                ..Default::default()
            })
            .await
            .unwrap();
        syncer.sync_now().await.unwrap();
        assert_eq!(service.db.list_time_blocks().await.unwrap().len(), 1);

        syncer
            .update_settings(UpdateGoogleCalendarSettingsRequest {
                pull_enabled: Some(false),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(service.db.list_time_blocks().await.unwrap().len(), 1);

        syncer
            .update_settings(UpdateGoogleCalendarSettingsRequest {
                pull_enabled: Some(true),
                pull_calendar_ids: Some(vec!["primary".into()]),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(service.db.list_time_blocks().await.unwrap().len(), 0);
        assert_eq!(api.state.lock().unwrap().deleted_events, 0);
    }

    #[tokio::test]
    async fn invalid_grant_sets_last_sync_error_and_emits_sse() {
        let (service, api, syncer) = setup_syncer().await;
        service
            .db
            .update_google_access_token("old", None, Utc::now() - Duration::minutes(10))
            .await
            .unwrap();
        api.state.lock().unwrap().fail_invalid_grant = true;

        let mut rx = service.events_tx.subscribe();
        let res = syncer.sync_now().await;
        assert!(res.is_err());

        let status = syncer.status().await.unwrap();
        assert!(
            status
                .last_sync_error
                .as_deref()
                .unwrap_or("")
                .contains("expirou")
        );

        let ev = rx.try_recv().expect("SSE event should be emitted");
        assert!(matches!(
            ev,
            SseEvent::GoogleCalendarUpdated {
                last_sync_error: Some(_),
                ..
            }
        ));
    }

    #[tokio::test]
    async fn historical_pushed_events_older_than_window_are_never_deleted() {
        let (service, api, syncer) = setup_syncer().await;
        let now = Utc::now();
        let old_block = TimeBlock {
            id: Uuid::new_v4(),
            kind: BlockKind::Personal,
            ref_id: None,
            course_id: None,
            title: "Evento Histórico".into(),
            start_at: now - Duration::days(10),
            end_at: now - Duration::days(10) + Duration::hours(1),
            is_locked: true,
            is_skipped: false,
            absence_weight: 0,
            status: BlockStatus::Completed,
        };
        service.db.insert_time_block(&old_block).await.unwrap();
        let def_cal = syncer.ensure_default_push_calendar("acc-1", &mut None).await.unwrap();
        let remote = api
            .create_event(
                "acc-1",
                &def_cal,
                &UpsertRemoteEventRequest {
                    summary: old_block.title.clone(),
                    start_at: old_block.start_at,
                    end_at: old_block.end_at,
                    color_id: Some("6".into()),
                    linity_managed: true,
                    linity_origin: Some("linity".into()),
                    linity_block_id: Some(old_block.id),
                },
            )
            .await
            .unwrap();
        service
            .db
            .upsert_google_event_link(&GoogleEventLinkRow {
                id: Uuid::new_v4(),
                block_id: Some(old_block.id),
                origin: "linity".into(),
                reconcile_key: Some(format!("fixed:{}", old_block.id)),
                google_calendar_id: def_cal.clone(),
                google_event_id: remote.id.clone(),
                google_etag: remote.etag,
                google_updated_at: remote.updated,
                local_payload_hash: "hist".into(),
                local_updated_at: None,
                pending_remote_update: false,
                pending_remote_delete: false,
                last_synced_at: now - Duration::days(10),
            })
            .await
            .unwrap();

        let (summary, _) = syncer.sync_now().await.unwrap();
        assert_eq!(summary.pushed_deleted, 0);
        assert_eq!(api.state.lock().unwrap().deleted_events, 0);
        assert!(
            api.state
                .lock()
                .unwrap()
                .events
                .get(&def_cal)
                .unwrap()
                .iter()
                .any(|e| e.id == remote.id)
        );
    }

    #[tokio::test]
    async fn lww_conflict_during_block_update_applies_remote_winner_and_404_removes_orphan() {
        let (service, api, syncer) = setup_syncer().await;
        let now = Utc::now();
        api.state.lock().unwrap().events.insert(
            "primary".into(),
            vec![
                RemoteEvent {
                    id: "ev-lww".into(),
                    status: "confirmed".into(),
                    summary: Some("Antes".into()),
                    start_dt: Some(now + Duration::hours(2)),
                    end_dt: Some(now + Duration::hours(3)),
                    is_all_day: false,
                    etag: Some("e1".into()),
                    updated: Some(now - Duration::minutes(10)),
                    linity_managed: false,
                    linity_origin: None,
                    linity_block_id: None,
                },
                RemoteEvent {
                    id: "ev-gone".into(),
                    status: "confirmed".into(),
                    summary: Some("Vai sumir".into()),
                    start_dt: Some(now + Duration::hours(4)),
                    end_dt: Some(now + Duration::hours(5)),
                    is_all_day: false,
                    etag: Some("e2".into()),
                    updated: Some(now - Duration::minutes(10)),
                    linity_managed: false,
                    linity_origin: None,
                    linity_block_id: None,
                },
            ],
        );
        syncer.sync_now().await.unwrap();
        let blocks = service.db.list_time_blocks().await.unwrap();
        let mut lww_blk = blocks.iter().find(|b| b.title == "Antes").unwrap().clone();
        let mut gone_blk = blocks.iter().find(|b| b.title == "Vai sumir").unwrap().clone();

        // Remote changes to newer timestamp BEFORE sync_block_updated runs (without full pull)
        {
            let mut s = api.state.lock().unwrap();
            let ev = s.events.get_mut("primary").unwrap().iter_mut().find(|e| e.id == "ev-lww").unwrap();
            ev.summary = Some("Vencedor Remoto".into());
            ev.updated = Some(Utc::now() + Duration::minutes(5));
            s.events.get_mut("primary").unwrap().retain(|e| e.id != "ev-gone");
        }

        lww_blk.title = "Edição Local Perdedora".into();
        service.db.update_time_block(&lww_blk).await.unwrap();
        syncer.sync_block_updated(lww_blk.id).await.unwrap();

        // Even WITHOUT calling pull, local block must immediately reflect the winning remote version
        let updated_local = service.db.get_time_block(lww_blk.id).await.unwrap().unwrap();
        assert_eq!(updated_local.title, "Vencedor Remoto");

        // Editing an event that returned 404 remotely must clean up the orphaned local block too
        gone_blk.title = "Tentando editar".into();
        service.db.update_time_block(&gone_blk).await.unwrap();
        syncer.sync_block_updated(gone_blk.id).await.unwrap();
        assert!(service.db.get_time_block(gone_blk.id).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn deselect_and_reselect_pull_calendar_does_not_duplicate_retained_past_blocks() {
        let (service, api, syncer) = setup_syncer().await;
        let now = Utc::now();
        api.state.lock().unwrap().events.insert(
            "cal_work".into(),
            vec![RemoteEvent {
                id: "ev-past-work".into(),
                status: "confirmed".into(),
                summary: Some("Reunião Passada".into()),
                start_dt: Some(now - Duration::hours(4)),
                end_dt: Some(now - Duration::hours(3)),
                is_all_day: false,
                etag: Some("ep1".into()),
                updated: Some(now - Duration::hours(4)),
                linity_managed: false,
                linity_origin: None,
                linity_block_id: None,
            }],
        );
        syncer
            .update_settings(UpdateGoogleCalendarSettingsRequest {
                pull_calendar_ids: Some(vec!["primary".into(), "cal_work".into()]),
                ..Default::default()
            })
            .await
            .unwrap();
        syncer.sync_now().await.unwrap();
        assert_eq!(service.db.list_time_blocks().await.unwrap().len(), 1);

        // Deselect cal_work -> past block retained
        syncer
            .update_settings(UpdateGoogleCalendarSettingsRequest {
                pull_calendar_ids: Some(vec!["primary".into()]),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(service.db.list_time_blocks().await.unwrap().len(), 1);

        // Re-select cal_work -> full pull must NOT duplicate the retained past block
        syncer
            .update_settings(UpdateGoogleCalendarSettingsRequest {
                pull_calendar_ids: Some(vec!["primary".into(), "cal_work".into()]),
                ..Default::default()
            })
            .await
            .unwrap();
        syncer.sync_now().await.unwrap();
        assert_eq!(service.db.list_time_blocks().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn reconnecting_different_google_account_clears_previous_account_state() {
        let (service, api, syncer) = setup_syncer().await;
        // Set default push calendar on account 1
        let def_cal = syncer.ensure_default_push_calendar("acc-1", &mut None).await.unwrap();
        assert!(!def_cal.is_empty());
        assert_eq!(service.db.list_google_calendars().await.unwrap().len(), 3);

        // Switch mock to a different Google account email and calendar set
        {
            let mut s = api.state.lock().unwrap();
            s.email = "outra@example.com".into();
            s.calendars = vec![RemoteCalendar {
                id: "primary-b".into(),
                summary: "Principal B".into(),
                background_color: None,
                primary: true,
                access_role: "owner".into(),
            }];
        }
        let (_, state2) = syncer.create_auth_url_with_state().await.unwrap();
        let status2 = syncer.complete_oauth_callback("code-2", &state2).await.unwrap();
        assert_eq!(status2.account_email.as_deref(), Some("outra@example.com"));
        assert!(status2.settings.default_push_calendar_id.is_none());
        assert_eq!(status2.calendars.len(), 1);
        assert_eq!(status2.calendars[0].calendar_id, "primary-b");
    }

    #[tokio::test]
    async fn refresh_calendars_prunes_deleted_google_calendars() {
        let (_service, api, syncer) = setup_syncer().await;
        assert_eq!(syncer.status().await.unwrap().calendars.len(), 2);

        // Remove cal_work remotely
        api.state.lock().unwrap().calendars.retain(|c| c.id != "cal_work");
        let status = syncer.refresh_calendars().await.unwrap();
        assert_eq!(status.calendars.len(), 1);
        assert_eq!(status.calendars[0].calendar_id, "primary");
    }
}
