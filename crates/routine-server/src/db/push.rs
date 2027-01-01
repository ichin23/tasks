use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Row;

use super::{Database, parse_dt};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PushSubscription {
    pub endpoint: String,
    pub device_name: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Database {
    pub async fn upsert_push_subscription(
        &self,
        endpoint: &str,
        device_name: &str,
    ) -> Result<PushSubscription> {
        let endpoint = endpoint.trim();
        let device_name = device_name.trim();
        let now = Utc::now();
        let now_str = now.to_rfc3339();

        sqlx::query(
            r#"INSERT INTO push_subscriptions (endpoint, device_name, created_at, updated_at)
               VALUES (?, ?, ?, ?)
               ON CONFLICT(endpoint) DO UPDATE SET
                   device_name = excluded.device_name,
                   updated_at = excluded.updated_at"#,
        )
        .bind(endpoint)
        .bind(device_name)
        .bind(&now_str)
        .bind(&now_str)
        .execute(&self.pool)
        .await?;

        let row = sqlx::query(
            "SELECT endpoint, device_name, created_at, updated_at FROM push_subscriptions WHERE endpoint = ?",
        )
        .bind(endpoint)
        .fetch_one(&self.pool)
        .await?;

        Ok(PushSubscription {
            endpoint: row.get("endpoint"),
            device_name: row.get("device_name"),
            created_at: parse_dt(&row.get::<String, _>("created_at"))?,
            updated_at: parse_dt(&row.get::<String, _>("updated_at"))?,
        })
    }

    pub async fn delete_push_subscription(&self, endpoint: &str) -> Result<bool> {
        let res = sqlx::query("DELETE FROM push_subscriptions WHERE endpoint = ?")
            .bind(endpoint.trim())
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn list_push_subscriptions(&self) -> Result<Vec<PushSubscription>> {
        let rows = sqlx::query(
            "SELECT endpoint, device_name, created_at, updated_at FROM push_subscriptions ORDER BY updated_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            out.push(PushSubscription {
                endpoint: r.get("endpoint"),
                device_name: r.get("device_name"),
                created_at: parse_dt(&r.get::<String, _>("created_at"))?,
                updated_at: parse_dt(&r.get::<String, _>("updated_at"))?,
            });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::Database;

    #[tokio::test]
    async fn push_subscription_upsert_list_and_delete() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let s1 = db
            .upsert_push_subscription("http://100.64.0.1:2586/up123?up=1", "Pixel 8")
            .await
            .unwrap();
        assert_eq!(s1.endpoint, "http://100.64.0.1:2586/up123?up=1");
        assert_eq!(s1.device_name, "Pixel 8");

        let s2 = db
            .upsert_push_subscription("http://100.64.0.1:2586/up123?up=1", "Pixel 8 Pro")
            .await
            .unwrap();
        assert_eq!(s2.device_name, "Pixel 8 Pro");

        let all = db.list_push_subscriptions().await.unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].device_name, "Pixel 8 Pro");

        assert!(
            db.delete_push_subscription("http://100.64.0.1:2586/up123?up=1")
                .await
                .unwrap()
        );
        assert!(db.list_push_subscriptions().await.unwrap().is_empty());
    }
}
