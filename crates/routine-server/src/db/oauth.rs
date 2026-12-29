use anyhow::Result;
use chrono::{DateTime, SecondsFormat, Utc};
use sqlx::Row;
use uuid::Uuid;

use super::{Database, parse_dt, parse_opt_dt, parse_uuid};

fn fmt_ts(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Micros, true)
}

#[derive(Debug, Clone)]
pub struct OAuthClient {
    pub client_id: String,
    pub client_secret_hash: Option<String>,
    pub client_name: String,
    pub redirect_uris: Vec<String>,
    pub grant_types: Vec<String>,
    pub token_endpoint_auth_method: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct OAuthAuthCode {
    pub code_hash: String,
    pub client_id: String,
    pub redirect_uri: String,
    pub code_challenge: Option<String>,
    pub code_challenge_method: Option<String>,
    pub scope: String,
    pub resource: Option<String>,
    pub expires_at: DateTime<Utc>,
    pub used_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct OAuthToken {
    pub id: Uuid,
    pub client_id: String,
    pub access_token_hash: String,
    pub refresh_token_hash: Option<String>,
    pub scope: String,
    pub resource: Option<String>,
    pub access_expires_at: DateTime<Utc>,
    pub refresh_expires_at: Option<DateTime<Utc>>,
    pub revoked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug)]
pub enum InsertClientError {
    CapacityExceeded,
    Db(anyhow::Error),
}

impl From<anyhow::Error> for InsertClientError {
    fn from(value: anyhow::Error) -> Self {
        Self::Db(value)
    }
}

impl From<sqlx::Error> for InsertClientError {
    fn from(value: sqlx::Error) -> Self {
        Self::Db(value.into())
    }
}

impl Database {
    pub async fn insert_oauth_client(
        &self,
        client: &OAuthClient,
        max_clients: i64,
    ) -> std::result::Result<(), InsertClientError> {
        let now_str = fmt_ts(Utc::now());
        let redirect_uris_json = serde_json::to_string(&client.redirect_uris)
            .map_err(|e| InsertClientError::Db(e.into()))?;
        let grant_types_json = serde_json::to_string(&client.grant_types)
            .map_err(|e| InsertClientError::Db(e.into()))?;

        let mut tx = self.pool().begin().await?;

        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM oauth_clients")
            .fetch_one(&mut *tx)
            .await?;

        if count >= max_clients {
            let to_prune = count - max_clients + 1;
            sqlx::query(
                r#"DELETE FROM oauth_clients
                   WHERE client_id IN (
                       SELECT c.client_id FROM oauth_clients c
                       WHERE NOT EXISTS (
                           SELECT 1 FROM oauth_tokens t
                           WHERE t.client_id = c.client_id
                             AND t.revoked_at IS NULL
                             AND (t.access_expires_at > ? OR (t.refresh_expires_at IS NOT NULL AND t.refresh_expires_at > ?))
                       )
                       ORDER BY c.created_at ASC
                       LIMIT ?
                   )"#,
            )
            .bind(&now_str)
            .bind(&now_str)
            .bind(to_prune)
            .execute(&mut *tx)
            .await?;

            let count_after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM oauth_clients")
                .fetch_one(&mut *tx)
                .await?;
            if count_after >= max_clients {
                tx.rollback().await?;
                return Err(InsertClientError::CapacityExceeded);
            }
        }

        sqlx::query(
            r#"INSERT INTO oauth_clients
               (client_id, client_secret_hash, client_name, redirect_uris_json, grant_types_json, token_endpoint_auth_method, created_at)
               VALUES (?, ?, ?, ?, ?, ?, ?)"#,
        )
        .bind(&client.client_id)
        .bind(&client.client_secret_hash)
        .bind(&client.client_name)
        .bind(&redirect_uris_json)
        .bind(&grant_types_json)
        .bind(&client.token_endpoint_auth_method)
        .bind(fmt_ts(client.created_at))
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(())
    }

    pub async fn get_oauth_client(&self, client_id: &str) -> Result<Option<OAuthClient>> {
        let row = sqlx::query(
            r#"SELECT client_id, client_secret_hash, client_name, redirect_uris_json, grant_types_json, token_endpoint_auth_method, created_at
               FROM oauth_clients WHERE client_id = ?"#,
        )
        .bind(client_id)
        .fetch_optional(self.pool())
        .await?;

        match row {
            Some(r) => Ok(Some(OAuthClient {
                client_id: r.get("client_id"),
                client_secret_hash: r.get("client_secret_hash"),
                client_name: r.get("client_name"),
                redirect_uris: serde_json::from_str(&r.get::<String, _>("redirect_uris_json"))?,
                grant_types: serde_json::from_str(&r.get::<String, _>("grant_types_json"))?,
                token_endpoint_auth_method: r.get("token_endpoint_auth_method"),
                created_at: parse_dt(&r.get::<String, _>("created_at"))?,
            })),
            None => Ok(None),
        }
    }

    pub async fn insert_oauth_auth_code(&self, code: &OAuthAuthCode) -> Result<()> {
        sqlx::query(
            r#"INSERT INTO oauth_auth_codes
               (code_hash, client_id, redirect_uri, code_challenge, code_challenge_method, scope, resource, expires_at, used_at, created_at)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
        )
        .bind(&code.code_hash)
        .bind(&code.client_id)
        .bind(&code.redirect_uri)
        .bind(&code.code_challenge)
        .bind(&code.code_challenge_method)
        .bind(&code.scope)
        .bind(&code.resource)
        .bind(fmt_ts(code.expires_at))
        .bind(code.used_at.map(fmt_ts))
        .bind(fmt_ts(code.created_at))
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn consume_oauth_auth_code(
        &self,
        code_hash: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<OAuthAuthCode>> {
        let now_str = fmt_ts(now);
        let mut tx = self.pool().begin().await?;

        let res = sqlx::query(
            r#"UPDATE oauth_auth_codes
               SET used_at = ?
               WHERE code_hash = ? AND used_at IS NULL AND expires_at > ?"#,
        )
        .bind(&now_str)
        .bind(code_hash)
        .bind(&now_str)
        .execute(&mut *tx)
        .await?;

        if res.rows_affected() != 1 {
            tx.rollback().await?;
            return Ok(None);
        }

        let row = sqlx::query(
            r#"SELECT code_hash, client_id, redirect_uri, code_challenge, code_challenge_method, scope, resource, expires_at, used_at, created_at
               FROM oauth_auth_codes WHERE code_hash = ?"#,
        )
        .bind(code_hash)
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;

        Ok(Some(OAuthAuthCode {
            code_hash: row.get("code_hash"),
            client_id: row.get("client_id"),
            redirect_uri: row.get("redirect_uri"),
            code_challenge: row.get("code_challenge"),
            code_challenge_method: row.get("code_challenge_method"),
            scope: row.get("scope"),
            resource: row.get("resource"),
            expires_at: parse_dt(&row.get::<String, _>("expires_at"))?,
            used_at: parse_opt_dt(row.get("used_at"))?,
            created_at: parse_dt(&row.get::<String, _>("created_at"))?,
        }))
    }

    pub async fn insert_oauth_token(&self, token: &OAuthToken) -> Result<()> {
        sqlx::query(
            r#"INSERT INTO oauth_tokens
               (id, client_id, access_token_hash, refresh_token_hash, scope, resource, access_expires_at, refresh_expires_at, revoked_at, created_at)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"#,
        )
        .bind(token.id.to_string())
        .bind(&token.client_id)
        .bind(&token.access_token_hash)
        .bind(&token.refresh_token_hash)
        .bind(&token.scope)
        .bind(&token.resource)
        .bind(fmt_ts(token.access_expires_at))
        .bind(token.refresh_expires_at.map(fmt_ts))
        .bind(token.revoked_at.map(fmt_ts))
        .bind(fmt_ts(token.created_at))
        .execute(self.pool())
        .await?;
        Ok(())
    }

    pub async fn get_active_oauth_token_by_access_hash(
        &self,
        access_token_hash: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<OAuthToken>> {
        let now_str = fmt_ts(now);
        let row = sqlx::query(
            r#"SELECT id, client_id, access_token_hash, refresh_token_hash, scope, resource, access_expires_at, refresh_expires_at, revoked_at, created_at
               FROM oauth_tokens
               WHERE access_token_hash = ? AND revoked_at IS NULL AND access_expires_at > ?"#,
        )
        .bind(access_token_hash)
        .bind(&now_str)
        .fetch_optional(self.pool())
        .await?;

        row.map(row_to_oauth_token).transpose()
    }

    pub async fn get_oauth_token_by_hash(&self, token_hash: &str) -> Result<Option<OAuthToken>> {
        let row = sqlx::query(
            r#"SELECT id, client_id, access_token_hash, refresh_token_hash, scope, resource, access_expires_at, refresh_expires_at, revoked_at, created_at
               FROM oauth_tokens
               WHERE access_token_hash = ? OR refresh_token_hash = ?"#,
        )
        .bind(token_hash)
        .bind(token_hash)
        .fetch_optional(self.pool())
        .await?;

        row.map(row_to_oauth_token).transpose()
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn rotate_oauth_refresh_token(
        &self,
        refresh_token_hash: &str,
        client_id: &str,
        new_id: Uuid,
        new_access_hash: &str,
        new_refresh_hash: &str,
        access_expires_at: DateTime<Utc>,
        refresh_expires_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<Option<OAuthToken>> {
        let now_str = fmt_ts(now);
        let mut tx = self.pool().begin().await?;

        let res = sqlx::query(
            r#"UPDATE oauth_tokens
               SET revoked_at = ?
               WHERE refresh_token_hash = ? AND client_id = ? AND revoked_at IS NULL
                 AND refresh_expires_at IS NOT NULL AND refresh_expires_at > ?"#,
        )
        .bind(&now_str)
        .bind(refresh_token_hash)
        .bind(client_id)
        .bind(&now_str)
        .execute(&mut *tx)
        .await?;

        if res.rows_affected() != 1 {
            tx.rollback().await?;
            return Ok(None);
        }

        let old_row = sqlx::query(
            r#"SELECT scope, resource FROM oauth_tokens WHERE refresh_token_hash = ?"#,
        )
        .bind(refresh_token_hash)
        .fetch_one(&mut *tx)
        .await?;

        let new_token = OAuthToken {
            id: new_id,
            client_id: client_id.to_string(),
            access_token_hash: new_access_hash.to_string(),
            refresh_token_hash: Some(new_refresh_hash.to_string()),
            scope: old_row.get("scope"),
            resource: old_row.get("resource"),
            access_expires_at,
            refresh_expires_at: Some(refresh_expires_at),
            revoked_at: None,
            created_at: now,
        };

        sqlx::query(
            r#"INSERT INTO oauth_tokens
               (id, client_id, access_token_hash, refresh_token_hash, scope, resource, access_expires_at, refresh_expires_at, revoked_at, created_at)
               VALUES (?, ?, ?, ?, ?, ?, ?, ?, NULL, ?)"#,
        )
        .bind(new_token.id.to_string())
        .bind(&new_token.client_id)
        .bind(&new_token.access_token_hash)
        .bind(&new_token.refresh_token_hash)
        .bind(&new_token.scope)
        .bind(&new_token.resource)
        .bind(fmt_ts(new_token.access_expires_at))
        .bind(new_token.refresh_expires_at.map(fmt_ts))
        .bind(fmt_ts(new_token.created_at))
        .execute(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok(Some(new_token))
    }

    pub async fn revoke_oauth_token_by_hash(
        &self,
        token_hash: &str,
        client_id: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<bool> {
        let now_str = fmt_ts(now);
        let res = match client_id {
            Some(cid) => {
                sqlx::query(
                    r#"UPDATE oauth_tokens
                       SET revoked_at = ?
                       WHERE (access_token_hash = ? OR refresh_token_hash = ?)
                         AND client_id = ? AND revoked_at IS NULL"#,
                )
                .bind(&now_str)
                .bind(token_hash)
                .bind(token_hash)
                .bind(cid)
                .execute(self.pool())
                .await?
            }
            None => {
                sqlx::query(
                    r#"UPDATE oauth_tokens
                       SET revoked_at = ?
                       WHERE (access_token_hash = ? OR refresh_token_hash = ?)
                         AND revoked_at IS NULL"#,
                )
                .bind(&now_str)
                .bind(token_hash)
                .bind(token_hash)
                .execute(self.pool())
                .await?
            }
        };
        Ok(res.rows_affected() > 0)
    }

    pub async fn cleanup_expired_oauth_records(&self, now: DateTime<Utc>) -> Result<()> {
        let now_str = fmt_ts(now);
        sqlx::query("DELETE FROM oauth_auth_codes WHERE expires_at <= ?")
            .bind(&now_str)
            .execute(self.pool())
            .await?;
        sqlx::query(
            r#"DELETE FROM oauth_tokens
               WHERE (revoked_at IS NOT NULL)
                  OR (access_expires_at <= ? AND (refresh_expires_at IS NULL OR refresh_expires_at <= ?))"#,
        )
        .bind(&now_str)
        .bind(&now_str)
        .execute(self.pool())
        .await?;
        Ok(())
    }
}

fn row_to_oauth_token(r: sqlx::sqlite::SqliteRow) -> Result<OAuthToken> {
    Ok(OAuthToken {
        id: parse_uuid(&r.get::<String, _>("id"))?,
        client_id: r.get("client_id"),
        access_token_hash: r.get("access_token_hash"),
        refresh_token_hash: r.get("refresh_token_hash"),
        scope: r.get("scope"),
        resource: r.get("resource"),
        access_expires_at: parse_dt(&r.get::<String, _>("access_expires_at"))?,
        refresh_expires_at: parse_opt_dt(r.get("refresh_expires_at"))?,
        revoked_at: parse_opt_dt(r.get("revoked_at"))?,
        created_at: parse_dt(&r.get::<String, _>("created_at"))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;

    fn make_client(id: &str, created_at: DateTime<Utc>) -> OAuthClient {
        OAuthClient {
            client_id: id.into(),
            client_secret_hash: None,
            client_name: format!("Client {id}"),
            redirect_uris: vec!["https://chatgpt.com/connector_platform_oauth_redirect".into()],
            grant_types: vec!["authorization_code".into(), "refresh_token".into()],
            token_endpoint_auth_method: "none".into(),
            created_at,
        }
    }

    #[tokio::test]
    async fn oauth_client_insert_get_and_capacity_pruning() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let now = Utc::now();

        let c1 = make_client("mcp_c1", now - Duration::minutes(10));
        let c2 = make_client("mcp_c2", now - Duration::minutes(5));
        db.insert_oauth_client(&c1, 2).await.unwrap();
        db.insert_oauth_client(&c2, 2).await.unwrap();

        // Give c2 an active token so only c1 is prunable
        let t2 = OAuthToken {
            id: Uuid::new_v4(),
            client_id: "mcp_c2".into(),
            access_token_hash: "acc_c2".into(),
            refresh_token_hash: Some("ref_c2".into()),
            scope: "mcp:tools offline_access".into(),
            resource: Some("https://node.ts.net/mcp".into()),
            access_expires_at: now + Duration::hours(1),
            refresh_expires_at: Some(now + Duration::days(30)),
            revoked_at: None,
            created_at: now,
        };
        db.insert_oauth_token(&t2).await.unwrap();

        // Inserting c3 should prune inactive c1 and succeed
        let c3 = make_client("mcp_c3", now);
        db.insert_oauth_client(&c3, 2).await.unwrap();
        assert!(db.get_oauth_client("mcp_c1").await.unwrap().is_none());
        assert!(db.get_oauth_client("mcp_c2").await.unwrap().is_some());
        assert_eq!(
            db.get_oauth_client("mcp_c3").await.unwrap().unwrap().client_name,
            "Client mcp_c3"
        );

        // Give c3 an active token too; now both clients are active -> c4 fails with CapacityExceeded
        let t3 = OAuthToken {
            id: Uuid::new_v4(),
            client_id: "mcp_c3".into(),
            access_token_hash: "acc_c3".into(),
            refresh_token_hash: None,
            scope: "mcp:tools".into(),
            resource: None,
            access_expires_at: now + Duration::hours(1),
            refresh_expires_at: None,
            revoked_at: None,
            created_at: now,
        };
        db.insert_oauth_token(&t3).await.unwrap();

        let c4 = make_client("mcp_c4", now + Duration::seconds(1));
        assert!(matches!(
            db.insert_oauth_client(&c4, 2).await,
            Err(InsertClientError::CapacityExceeded)
        ));
    }

    #[tokio::test]
    async fn oauth_auth_code_is_single_use_and_respects_expiry() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let now = Utc::now();

        let valid_code = OAuthAuthCode {
            code_hash: "hash_valid".into(),
            client_id: "mcp_1".into(),
            redirect_uri: "https://chatgpt.com/cb".into(),
            code_challenge: Some("challenge123".into()),
            code_challenge_method: Some("S256".into()),
            scope: "mcp:tools offline_access".into(),
            resource: Some("https://node.ts.net/mcp".into()),
            expires_at: now + Duration::minutes(5),
            used_at: None,
            created_at: now,
        };
        db.insert_oauth_auth_code(&valid_code).await.unwrap();

        let consumed = db.consume_oauth_auth_code("hash_valid", now).await.unwrap();
        assert!(consumed.is_some());
        assert_eq!(consumed.unwrap().client_id, "mcp_1");

        // Second consume must fail (single-use)
        assert!(
            db.consume_oauth_auth_code("hash_valid", now)
                .await
                .unwrap()
                .is_none()
        );

        // Expired code must not be consumed
        let expired_code = OAuthAuthCode {
            code_hash: "hash_expired".into(),
            expires_at: now - Duration::seconds(1),
            ..valid_code
        };
        db.insert_oauth_auth_code(&expired_code).await.unwrap();
        assert!(
            db.consume_oauth_auth_code("hash_expired", now)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn oauth_token_lookup_rotation_and_revocation() {
        let db = Database::connect("sqlite::memory:").await.unwrap();
        let now = Utc::now();

        let tok = OAuthToken {
            id: Uuid::new_v4(),
            client_id: "mcp_1".into(),
            access_token_hash: "acc_1".into(),
            refresh_token_hash: Some("ref_1".into()),
            scope: "mcp:tools offline_access".into(),
            resource: Some("https://node.ts.net/mcp".into()),
            access_expires_at: now + Duration::hours(1),
            refresh_expires_at: Some(now + Duration::days(30)),
            revoked_at: None,
            created_at: now,
        };
        db.insert_oauth_token(&tok).await.unwrap();

        // Active lookup works before expiry, returns None after expiry
        assert!(
            db.get_active_oauth_token_by_access_hash("acc_1", now)
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            db.get_active_oauth_token_by_access_hash("acc_1", now + Duration::hours(2))
                .await
                .unwrap()
                .is_none()
        );

        // Rotation revokes old token and mints new one preserving scope/resource
        let rotated = db
            .rotate_oauth_refresh_token(
                "ref_1",
                "mcp_1",
                Uuid::new_v4(),
                "acc_2",
                "ref_2",
                now + Duration::hours(2),
                now + Duration::days(30),
                now,
            )
            .await
            .unwrap()
            .expect("rotation should succeed");
        assert_eq!(rotated.scope, "mcp:tools offline_access");
        assert_eq!(rotated.resource.as_deref(), Some("https://node.ts.net/mcp"));

        // Old access & refresh tokens are now revoked
        assert!(
            db.get_active_oauth_token_by_access_hash("acc_1", now)
                .await
                .unwrap()
                .is_none()
        );
        assert!(
            db.rotate_oauth_refresh_token(
                "ref_1",
                "mcp_1",
                Uuid::new_v4(),
                "acc_3",
                "ref_3",
                now + Duration::hours(2),
                now + Duration::days(30),
                now,
            )
            .await
            .unwrap()
            .is_none()
        );

        // New access token works, then revoking by refresh hash invalidates it
        assert!(
            db.get_active_oauth_token_by_access_hash("acc_2", now)
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            db.revoke_oauth_token_by_hash("ref_2", Some("mcp_1"), now)
                .await
                .unwrap()
        );
        assert!(
            db.get_active_oauth_token_by_access_hash("acc_2", now)
                .await
                .unwrap()
                .is_none()
        );
    }
}
