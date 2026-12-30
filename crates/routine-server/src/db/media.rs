use anyhow::Result;
use routine_core::media::{
    MediaCounts, MediaItem, MediaKind, MediaStatus, MediaStatusFilter, fold_search_text,
};
use sqlx::Row;
use uuid::Uuid;

use super::{Database, parse_dt, parse_opt_dt, parse_uuid};

fn media_item_from_row(r: &sqlx::sqlite::SqliteRow) -> Result<MediaItem> {
    let tags_json: String = r.get("tags_json");
    let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
    let kind_str: String = r.get("kind");
    let status_str: String = r.get("status");

    Ok(MediaItem {
        id: parse_uuid(&r.get::<String, _>("id"))?,
        kind: MediaKind::from_str_opt(&kind_str).unwrap_or(MediaKind::Read),
        title: r.get("title"),
        reason: r.get("reason"),
        url: r.get("url"),
        tags,
        status: MediaStatus::from_str_opt(&status_str).unwrap_or(MediaStatus::Queued),
        created_at: parse_dt(&r.get::<String, _>("created_at"))?,
        updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
        completed_at: parse_opt_dt(r.get("completed_at"))?,
    })
}

impl Database {
    pub async fn insert_media_item(&self, item: &MediaItem) -> Result<()> {
        let tags_json = serde_json::to_string(&item.tags)?;
        sqlx::query(
            r#"INSERT INTO media_items
               (id, kind, title, reason, url, tags_json, status, created_at, updated_at, completed_at)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
        )
        .bind(item.id.to_string())
        .bind(item.kind.as_str())
        .bind(&item.title)
        .bind(&item.reason)
        .bind(&item.url)
        .bind(tags_json)
        .bind(item.status.as_str())
        .bind(item.created_at.to_rfc3339())
        .bind(item.updated_at.to_rfc3339())
        .bind(item.completed_at.map(|d| d.to_rfc3339()))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn get_media_item(&self, id: Uuid) -> Result<Option<MediaItem>> {
        let row = sqlx::query(
            r#"SELECT id, kind, title, reason, url, tags_json, status, created_at, updated_at, completed_at
               FROM media_items
               WHERE id = ?"#,
        )
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(media_item_from_row(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn list_media_items(
        &self,
        kind: Option<MediaKind>,
        status_filter: MediaStatusFilter,
        query: Option<&str>,
        limit: Option<usize>,
    ) -> Result<Vec<MediaItem>> {
        let mut sql = String::from(
            r#"SELECT id, kind, title, reason, url, tags_json, status, created_at, updated_at, completed_at
               FROM media_items
               WHERE 1=1"#,
        );
        let mut binds: Vec<String> = Vec::new();

        if let Some(k) = kind {
            sql.push_str(" AND kind = ?");
            binds.push(k.as_str().to_string());
        }

        match status_filter {
            MediaStatusFilter::Active => {
                sql.push_str(" AND status IN ('in_progress', 'queued')");
            }
            MediaStatusFilter::Queued => {
                sql.push_str(" AND status = 'queued'");
            }
            MediaStatusFilter::InProgress => {
                sql.push_str(" AND status = 'in_progress'");
            }
            MediaStatusFilter::Done => {
                sql.push_str(" AND status = 'done'");
            }
            MediaStatusFilter::All => {}
        }

        sql.push_str(
            r#" ORDER BY
                CASE status
                    WHEN 'in_progress' THEN 0
                    WHEN 'queued' THEN 1
                    ELSE 2
                END ASC,
                CASE
                    WHEN status = 'done' THEN COALESCE(completed_at, updated_at)
                    ELSE created_at
                END DESC"#,
        );

        let mut q = sqlx::query(&sql);
        for b in &binds {
            q = q.bind(b);
        }

        let rows = q.fetch_all(&self.pool).await?;
        let needle = query
            .map(fold_search_text)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let item = media_item_from_row(&r)?;
            if let Some(ref n) = needle {
                let title_match = fold_search_text(&item.title).contains(n);
                let reason_match = fold_search_text(&item.reason).contains(n);
                let tag_match = item
                    .tags
                    .iter()
                    .any(|t| fold_search_text(t).contains(n));
                if !title_match && !reason_match && !tag_match {
                    continue;
                }
            }
            out.push(item);
            if let Some(max_items) = limit
                && out.len() >= max_items
            {
                break;
            }
        }

        Ok(out)
    }

    pub async fn compute_media_counts(&self) -> Result<MediaCounts> {
        let rows = sqlx::query(
            r#"SELECT kind, status, COUNT(*) AS cnt
               FROM media_items
               GROUP BY kind, status"#,
        )
        .fetch_all(&self.pool)
        .await?;

        let mut counts = MediaCounts::default();
        for r in rows {
            let kind_str: String = r.get("kind");
            let status_str: String = r.get("status");
            let cnt = r.get::<i64, _>("cnt").max(0) as usize;
            let status = MediaStatus::from_str_opt(&status_str).unwrap_or(MediaStatus::Queued);
            let kind = MediaKind::from_str_opt(&kind_str).unwrap_or(MediaKind::Read);

            match status {
                MediaStatus::Done => {
                    counts.done += cnt;
                }
                MediaStatus::InProgress | MediaStatus::Queued => {
                    counts.total_active += cnt;
                    if status == MediaStatus::InProgress {
                        counts.in_progress += cnt;
                    }
                    match kind {
                        MediaKind::Read => counts.active_read += cnt,
                        MediaKind::Listen => counts.active_listen += cnt,
                        MediaKind::Watch => counts.active_watch += cnt,
                    }
                }
            }
        }

        Ok(counts)
    }

    pub async fn update_media_item(&self, item: &MediaItem) -> Result<bool> {
        let tags_json = serde_json::to_string(&item.tags)?;
        let res = sqlx::query(
            r#"UPDATE media_items
               SET kind = ?, title = ?, reason = ?, url = ?, tags_json = ?,
                   status = ?, updated_at = ?, completed_at = ?
               WHERE id = ?"#,
        )
        .bind(item.kind.as_str())
        .bind(&item.title)
        .bind(&item.reason)
        .bind(&item.url)
        .bind(tags_json)
        .bind(item.status.as_str())
        .bind(item.updated_at.to_rfc3339())
        .bind(item.completed_at.map(|d| d.to_rfc3339()))
        .bind(item.id.to_string())
        .execute(&self.pool)
        .await?;

        Ok(res.rows_affected() > 0)
    }

    pub async fn delete_media_item(&self, id: Uuid) -> Result<bool> {
        let res = sqlx::query("DELETE FROM media_items WHERE id = ?")
            .bind(id.to_string())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, Utc};
    use routine_core::media::{MediaCounts, MediaItem, MediaKind, MediaStatus, MediaStatusFilter};
    use uuid::Uuid;

    use crate::db::Database;

    fn sample_item(
        kind: MediaKind,
        status: MediaStatus,
        title: &str,
        reason: &str,
        tags: Vec<&str>,
        offset_mins: i64,
    ) -> MediaItem {
        let ts = Utc::now() + Duration::minutes(offset_mins);
        MediaItem {
            id: Uuid::new_v4(),
            kind,
            title: title.to_string(),
            reason: reason.to_string(),
            url: Some("https://example.com".to_string()),
            tags: tags.into_iter().map(String::from).collect(),
            status,
            created_at: ts,
            updated_at: ts,
            completed_at: if status == MediaStatus::Done {
                Some(ts)
            } else {
                None
            },
        }
    }

    #[tokio::test]
    async fn test_media_db_ordering_and_counts() {
        let db = Database::connect("sqlite::memory:").await.unwrap();

        let older_read_queued = sample_item(
            MediaKind::Read,
            MediaStatus::Queued,
            "Livro Antigo",
            "Para entender filosofia",
            vec!["filosofia"],
            -30,
        );
        let older_read_in_progress = sample_item(
            MediaKind::Read,
            MediaStatus::InProgress,
            "Livro Em Andamento",
            "Lendo para o TCC",
            vec!["tcc"],
            -20,
        );
        let newer_listen_queued = sample_item(
            MediaKind::Listen,
            MediaStatus::Queued,
            "Podcast Recente",
            "Sobre foco",
            vec!["foco"],
            -5,
        );
        let done_watch = sample_item(
            MediaKind::Watch,
            MediaStatus::Done,
            "Documentário Concluído",
            "História da computação",
            vec!["tech"],
            -1,
        );

        for item in [
            &older_read_queued,
            &older_read_in_progress,
            &newer_listen_queued,
            &done_watch,
        ] {
            db.insert_media_item(item).await.unwrap();
        }

        let active = db
            .list_media_items(None, MediaStatusFilter::Active, None, None)
            .await
            .unwrap();
        let active_ids: Vec<Uuid> = active.iter().map(|i| i.id).collect();
        assert_eq!(
            active_ids,
            vec![
                older_read_in_progress.id,
                newer_listen_queued.id,
                older_read_queued.id
            ]
        );

        let counts = db.compute_media_counts().await.unwrap();
        assert_eq!(
            counts,
            MediaCounts {
                total_active: 3,
                in_progress: 1,
                active_read: 2,
                active_listen: 1,
                active_watch: 0,
                done: 1,
            }
        );
    }

    #[tokio::test]
    async fn test_media_db_diacritic_search_and_delete() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let item = sample_item(
            MediaKind::Watch,
            MediaStatus::Queued,
            "Aula de Design",
            "Estética e composição visual",
            vec!["design", "ui"],
            0,
        );
        db.insert_media_item(&item).await.unwrap();

        let fetched = db.get_media_item(item.id).await.unwrap();
        assert_eq!(fetched, Some(item.clone()));

        let hits = db
            .list_media_items(None, MediaStatusFilter::All, Some("estetica"), None)
            .await
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, item.id);

        assert!(db.delete_media_item(item.id).await.unwrap());
        assert!(!db.delete_media_item(item.id).await.unwrap());
        assert_eq!(db.get_media_item(item.id).await.unwrap(), None);
    }
}
