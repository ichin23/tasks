use chrono::Utc;
use routine_core::api::SseEvent;
use routine_core::media::{
    CreateMediaItemRequest, MediaCounts, MediaItem, MediaKind, MediaListResponse, MediaStatus,
    MediaStatusFilter, UpdateMediaItemRequest, normalize_tags, validate_and_normalize_reason,
    validate_and_normalize_title, validate_and_normalize_url,
};
use thiserror::Error;
use uuid::Uuid;

use crate::service::RoutineService;

#[derive(Debug, Error)]
pub enum MediaServiceError {
    #[error("{0}")]
    Validation(String),
    #[error("{0}")]
    NotFound(String),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

impl RoutineService {
    pub async fn create_media_item(
        &self,
        req: CreateMediaItemRequest,
    ) -> Result<MediaItem, MediaServiceError> {
        let title = validate_and_normalize_title(&req.title).map_err(MediaServiceError::Validation)?;
        let reason =
            validate_and_normalize_reason(&req.reason).map_err(MediaServiceError::Validation)?;
        let url = validate_and_normalize_url(req.url.as_deref())
            .map_err(MediaServiceError::Validation)?;
        let tags = normalize_tags(&req.tags);
        let status = req.status.unwrap_or(MediaStatus::Queued);
        let now = Utc::now();

        let item = MediaItem {
            id: Uuid::new_v4(),
            kind: req.kind,
            title,
            reason,
            url,
            tags,
            status,
            created_at: now,
            updated_at: now,
            completed_at: if status == MediaStatus::Done {
                Some(now)
            } else {
                None
            },
        };

        self.db.insert_media_item(&item).await?;
        self.emit(SseEvent::ScheduleUpdated {
            changeset_id: None,
            summary_pt: format!(
                "Item salvo em Listas ({}): {}",
                item.kind.label_pt(),
                item.title
            ),
        });
        Ok(item)
    }

    pub async fn list_media_items(
        &self,
        kind: Option<MediaKind>,
        status_filter: MediaStatusFilter,
        query: Option<&str>,
        limit: Option<usize>,
    ) -> Result<MediaListResponse, MediaServiceError> {
        let items = self
            .db
            .list_media_items(kind, status_filter, query, limit)
            .await?;
        let counts = self.db.compute_media_counts().await?;
        Ok(MediaListResponse { items, counts })
    }

    pub async fn media_counts(&self) -> Result<MediaCounts, MediaServiceError> {
        Ok(self.db.compute_media_counts().await?)
    }

    pub async fn update_media_item(
        &self,
        id: Uuid,
        req: UpdateMediaItemRequest,
    ) -> Result<MediaItem, MediaServiceError> {
        let mut item = self
            .db
            .get_media_item(id)
            .await?
            .ok_or_else(|| MediaServiceError::NotFound("Item da lista não encontrado.".into()))?;

        if let Some(kind) = req.kind {
            item.kind = kind;
        }
        if let Some(title) = req.title {
            item.title =
                validate_and_normalize_title(&title).map_err(MediaServiceError::Validation)?;
        }
        if let Some(reason) = req.reason {
            item.reason =
                validate_and_normalize_reason(&reason).map_err(MediaServiceError::Validation)?;
        }
        if let Some(raw_url) = req.url {
            item.url = validate_and_normalize_url(Some(&raw_url))
                .map_err(MediaServiceError::Validation)?;
        }
        if let Some(tags) = req.tags {
            item.tags = normalize_tags(&tags);
        }

        let now = Utc::now();
        if let Some(new_status) = req.status {
            item.status = new_status;
            item.completed_at = match new_status {
                MediaStatus::Done => item.completed_at.or(Some(now)),
                MediaStatus::Queued | MediaStatus::InProgress => None,
            };
        }
        item.updated_at = now;

        let updated = self.db.update_media_item(&item).await?;
        if !updated {
            return Err(MediaServiceError::NotFound(
                "Item da lista não encontrado.".into(),
            ));
        }

        self.emit(SseEvent::ScheduleUpdated {
            changeset_id: None,
            summary_pt: format!("Item atualizado em Listas: {}", item.title),
        });
        Ok(item)
    }

    pub async fn delete_media_item(&self, id: Uuid) -> Result<bool, MediaServiceError> {
        let deleted = self.db.delete_media_item(id).await?;
        if deleted {
            self.emit(SseEvent::ScheduleUpdated {
                changeset_id: None,
                summary_pt: "Item removido de Listas.".to_string(),
            });
        }
        Ok(deleted)
    }
}
