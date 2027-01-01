use chrono::{DateTime, Duration, FixedOffset, Utc};
use routine_core::api::SseEvent;
use routine_core::hydration::{
    HydrationStatus, LogWaterRequest, UpdateHydrationSettingsRequest, WaterLogEntry,
    build_hydration_status,
};
use thiserror::Error;
use uuid::Uuid;

use crate::service::RoutineService;

#[derive(Debug, Error)]
pub enum HydrationServiceError {
    #[error("{0}")]
    Validation(String),
    #[error("{0}")]
    NotFound(String),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

impl RoutineService {
    fn local_offset(&self) -> FixedOffset {
        FixedOffset::east_opt(self.config.local_tz_offset_minutes * 60)
            .unwrap_or_else(|| FixedOffset::east_opt(-180 * 60).unwrap())
    }

    pub async fn hydration_status(&self) -> Result<HydrationStatus, HydrationServiceError> {
        self.hydration_status_at(Utc::now()).await
    }

    pub async fn hydration_status_at(
        &self,
        now: DateTime<Utc>,
    ) -> Result<HydrationStatus, HydrationServiceError> {
        let row = self.db.get_hydration_settings_row().await?;
        // Fetch 60 days of history so streaks spanning weeks compute accurately
        let since = now - Duration::days(60);
        let logs = self.db.list_water_logs_since(since).await?;
        Ok(build_hydration_status(
            now,
            self.local_offset(),
            row.settings,
            logs,
            row.last_reminded_at,
            7,
        ))
    }

    pub async fn log_water(
        &self,
        req: LogWaterRequest,
    ) -> Result<HydrationStatus, HydrationServiceError> {
        if req.amount_ml == 0 || req.amount_ml > 5000 {
            return Err(HydrationServiceError::Validation(
                "Informe uma quantidade entre 1 ml e 5000 ml.".into(),
            ));
        }

        let note = req
            .note
            .map(|n| n.trim().to_string())
            .filter(|n| !n.is_empty());

        let entry = WaterLogEntry {
            id: Uuid::new_v4(),
            amount_ml: req.amount_ml,
            logged_at: req.logged_at.unwrap_or_else(Utc::now),
            note,
        };

        self.db.insert_water_log(&entry).await?;
        let status = self.hydration_status().await?;
        self.emit(SseEvent::HydrationUpdated {
            today_total_ml: status.today_total_ml,
            daily_goal_ml: status.settings.daily_goal_ml,
            goal_reached: status.goal_reached,
        });
        Ok(status)
    }

    pub async fn delete_water_log(
        &self,
        id: Uuid,
    ) -> Result<HydrationStatus, HydrationServiceError> {
        let deleted = self.db.delete_water_log(id).await?;
        if !deleted {
            return Err(HydrationServiceError::NotFound(
                "Registro de água não encontrado.".into(),
            ));
        }
        let status = self.hydration_status().await?;
        self.emit(SseEvent::HydrationUpdated {
            today_total_ml: status.today_total_ml,
            daily_goal_ml: status.settings.daily_goal_ml,
            goal_reached: status.goal_reached,
        });
        Ok(status)
    }

    pub async fn update_hydration_settings(
        &self,
        req: UpdateHydrationSettingsRequest,
    ) -> Result<HydrationStatus, HydrationServiceError> {
        let mut settings = self.db.get_hydration_settings_row().await?.settings;

        if let Some(enabled) = req.enabled {
            settings.enabled = enabled;
        }
        if let Some(goal) = req.daily_goal_ml {
            if !(500..=10_000).contains(&goal) {
                return Err(HydrationServiceError::Validation(
                    "A meta diária deve ficar entre 500 ml e 10.000 ml.".into(),
                ));
            }
            settings.daily_goal_ml = goal;
        }
        if let Some(cup) = req.default_cup_ml {
            if !(50..=2_000).contains(&cup) {
                return Err(HydrationServiceError::Validation(
                    "O copo padrão deve ficar entre 50 ml e 2.000 ml.".into(),
                ));
            }
            settings.default_cup_ml = cup;
        }
        if let Some(interval) = req.reminder_interval_minutes {
            if !(15..=480).contains(&interval) {
                return Err(HydrationServiceError::Validation(
                    "O intervalo de lembrete deve ficar entre 15 e 480 minutos.".into(),
                ));
            }
            settings.reminder_interval_minutes = interval;
        }
        if let Some(start) = req.active_start_minute {
            if start >= 1440 {
                return Err(HydrationServiceError::Validation(
                    "Horário inicial inválido.".into(),
                ));
            }
            settings.active_start_minute = start;
        }
        if let Some(end) = req.active_end_minute {
            if end == 0 || end > 1440 {
                return Err(HydrationServiceError::Validation(
                    "Horário final inválido.".into(),
                ));
            }
            settings.active_end_minute = end;
        }
        if let Some(respect_sleep) = req.respect_sleep_blocks {
            settings.respect_sleep_blocks = respect_sleep;
        }
        settings.updated_at = Utc::now();

        self.db.save_hydration_settings(&settings).await?;
        let status = self.hydration_status().await?;
        self.emit(SseEvent::HydrationUpdated {
            today_total_ml: status.today_total_ml,
            daily_goal_ml: status.settings.daily_goal_ml,
            goal_reached: status.goal_reached,
        });
        Ok(status)
    }
}
