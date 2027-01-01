use std::env;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub bind_addr: String,
    pub database_url: String,
    pub api_auth_token: String,
    pub mcp_auth_token: String,
    pub mcp_public_base_url: Option<String>,
    pub mcp_oauth_password: String,
    pub mcp_allow_static_token: bool,
    pub mcp_oauth_static_client_id: Option<String>,
    pub mcp_oauth_static_client_secret: Option<String>,
    pub mcp_oauth_static_redirect_uris: Vec<String>,
    pub local_tz_offset_minutes: i32,
    pub llm_provider: String,
    pub gemini_api_key: String,
    pub gemini_model: String,
    pub openai_compat_base_url: String,
    pub openai_compat_api_key: String,
    pub openai_compat_model: String,
    pub notification_provider: String,
    pub ntfy_base_url: String,
    pub ntfy_public_base_url: Option<String>,
    pub ntfy_topic: String,
    pub ntfy_token: String,
    pub waha_base_url: String,
    pub waha_session: String,
    pub waha_api_key: String,
    pub waha_webhook_secret: String,
    pub whatsapp_allowed_chat_ids: Vec<String>,
    pub whatsapp_primary_chat_id: String,
    pub reminder_lead_minutes: i64,
    pub morning_briefing_time: String,
    pub evening_checkin_time: String,
    pub google_client_id: String,
    pub google_client_secret: String,
    pub google_redirect_uri: Option<String>,
    pub google_sync_interval_secs: u64,
    pub google_sync_past_days: i64,
    pub google_sync_future_days: i64,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let allowed_raw = env::var("WHATSAPP_ALLOWED_CHAT_IDS").unwrap_or_default();
        let whatsapp_allowed_chat_ids = allowed_raw
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let api_auth_token = env::var("API_AUTH_TOKEN")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| "dev-insecure-token".into());
        let mcp_auth_token = env::var("MCP_AUTH_TOKEN")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| api_auth_token.clone());
        let mcp_public_base_url = env::var("MCP_PUBLIC_BASE_URL")
            .ok()
            .map(|v| v.trim().trim_end_matches('/').to_string())
            .filter(|v| !v.is_empty());
        let mcp_oauth_password = env::var("MCP_OAUTH_PASSWORD")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| mcp_auth_token.clone());
        let mcp_allow_static_token = env::var("MCP_ALLOW_STATIC_TOKEN")
            .ok()
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(false);
        let mcp_oauth_static_client_id = env::var("MCP_OAUTH_STATIC_CLIENT_ID")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let mcp_oauth_static_client_secret = env::var("MCP_OAUTH_STATIC_CLIENT_SECRET")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let mcp_oauth_static_redirect_uris = env::var("MCP_OAUTH_STATIC_REDIRECT_URIS")
            .unwrap_or_default()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let ntfy_topic = env::var("NTFY_TOPIC")
            .ok()
            .map(|v| v.trim().to_string())
            .unwrap_or_default();
        let whatsapp_primary_chat_id = env::var("WHATSAPP_PRIMARY_CHAT_ID")
            .ok()
            .map(|v| v.trim().to_string())
            .unwrap_or_default();
        let notification_provider = env::var("NOTIFICATION_PROVIDER")
            .ok()
            .map(|v| v.trim().to_ascii_lowercase())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| {
                if !ntfy_topic.is_empty() {
                    "ntfy".into()
                } else if !whatsapp_primary_chat_id.is_empty() {
                    "waha".into()
                } else {
                    "ntfy".into()
                }
            });

        Self {
            bind_addr: env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into()),
            database_url: env::var("DATABASE_URL")
                .unwrap_or_else(|_| "sqlite://routine.db?mode=rwc".into()),
            api_auth_token,
            mcp_auth_token,
            mcp_public_base_url,
            mcp_oauth_password,
            mcp_allow_static_token,
            mcp_oauth_static_client_id,
            mcp_oauth_static_client_secret,
            mcp_oauth_static_redirect_uris,
            local_tz_offset_minutes: env::var("LOCAL_TZ_OFFSET_MINUTES")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(-180),
            llm_provider: env::var("LLM_PROVIDER").unwrap_or_else(|_| "gemini".into()),
            gemini_api_key: env::var("GEMINI_API_KEY").unwrap_or_default(),
            gemini_model: env::var("GEMINI_MODEL").unwrap_or_else(|_| "gemini-2.5-flash".into()),
            openai_compat_base_url: env::var("OPENAI_COMPAT_BASE_URL")
                .unwrap_or_else(|_| "https://api.openai.com/v1".into()),
            openai_compat_api_key: env::var("OPENAI_COMPAT_API_KEY").unwrap_or_default(),
            openai_compat_model: env::var("OPENAI_COMPAT_MODEL")
                .unwrap_or_else(|_| "gpt-4o-mini".into()),
            notification_provider,
            ntfy_base_url: env::var("NTFY_BASE_URL")
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "http://ntfy".into()),
            ntfy_public_base_url: env::var("NTFY_PUBLIC_BASE_URL")
                .ok()
                .map(|v| v.trim().trim_end_matches('/').to_string())
                .filter(|v| !v.is_empty()),
            ntfy_topic,
            ntfy_token: env::var("NTFY_TOKEN").unwrap_or_default(),
            waha_base_url: env::var("WAHA_BASE_URL")
                .unwrap_or_else(|_| "http://localhost:3000".into()),
            waha_session: env::var("WAHA_SESSION").unwrap_or_else(|_| "default".into()),
            waha_api_key: env::var("WAHA_API_KEY").unwrap_or_default(),
            waha_webhook_secret: env::var("WAHA_WEBHOOK_SECRET").unwrap_or_default(),
            whatsapp_allowed_chat_ids,
            whatsapp_primary_chat_id,
            reminder_lead_minutes: env::var("REMINDER_LEAD_MINUTES")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(15),
            morning_briefing_time: env::var("MORNING_BRIEFING_TIME")
                .unwrap_or_else(|_| "07:30".into()),
            evening_checkin_time: env::var("EVENING_CHECKIN_TIME")
                .unwrap_or_else(|_| "21:30".into()),
            google_client_id: env::var("GOOGLE_CLIENT_ID")
                .ok()
                .map(|v| v.trim().to_string())
                .unwrap_or_default(),
            google_client_secret: env::var("GOOGLE_CLIENT_SECRET")
                .ok()
                .map(|v| v.trim().to_string())
                .unwrap_or_default(),
            google_redirect_uri: env::var("GOOGLE_REDIRECT_URI")
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty()),
            google_sync_interval_secs: env::var("GOOGLE_SYNC_INTERVAL_SECONDS")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(180)
                .max(30),
            google_sync_past_days: env::var("GOOGLE_SYNC_PAST_DAYS")
                .ok()
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(7)
                .clamp(1, 90),
            google_sync_future_days: env::var("GOOGLE_SYNC_FUTURE_DAYS")
                .ok()
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(30)
                .clamp(1, 180),
        }
    }

    pub fn resolved_google_redirect_uri(&self) -> Option<String> {
        if let Some(ref explicit) = self.google_redirect_uri {
            let trimmed = explicit.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
        self.mcp_public_base_url
            .as_deref()
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(|base| format!("{}/oauth/google/callback", base.trim_end_matches('/')))
    }

    pub fn is_google_calendar_configured(&self) -> bool {
        !self.google_client_id.trim().is_empty()
            && !self.google_client_secret.trim().is_empty()
            && self.resolved_google_redirect_uri().is_some()
    }

    pub fn primary_notification_target(&self) -> &str {
        match self.notification_provider.trim().to_ascii_lowercase().as_str() {
            "ntfy" => self.ntfy_topic.trim(),
            "waha" => self.whatsapp_primary_chat_id.trim(),
            _ => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AppConfig;

    fn sample_config(provider: &str, topic: &str, chat: &str) -> AppConfig {
        AppConfig {
            bind_addr: "127.0.0.1:8080".into(),
            database_url: "sqlite::memory:".into(),
            api_auth_token: "token".into(),
            mcp_auth_token: "token".into(),
            mcp_public_base_url: None,
            mcp_oauth_password: "pass".into(),
            mcp_allow_static_token: false,
            mcp_oauth_static_client_id: None,
            mcp_oauth_static_client_secret: None,
            mcp_oauth_static_redirect_uris: vec![],
            local_tz_offset_minutes: -180,
            llm_provider: "gemini".into(),
            gemini_api_key: String::new(),
            gemini_model: "gemini-2.5-flash".into(),
            openai_compat_base_url: String::new(),
            openai_compat_api_key: String::new(),
            openai_compat_model: String::new(),
            notification_provider: provider.into(),
            ntfy_base_url: "http://ntfy".into(),
            ntfy_public_base_url: None,
            ntfy_topic: topic.into(),
            ntfy_token: String::new(),
            waha_base_url: String::new(),
            waha_session: "default".into(),
            waha_api_key: String::new(),
            waha_webhook_secret: String::new(),
            whatsapp_allowed_chat_ids: vec![],
            whatsapp_primary_chat_id: chat.into(),
            reminder_lead_minutes: 15,
            morning_briefing_time: "07:30".into(),
            evening_checkin_time: "21:30".into(),
            google_client_id: String::new(),
            google_client_secret: String::new(),
            google_redirect_uri: None,
            google_sync_interval_secs: 180,
            google_sync_past_days: 7,
            google_sync_future_days: 30,
        }
    }

    #[test]
    fn resolves_primary_notification_target_by_provider() {
        let ntfy = sample_config("ntfy", "routine-p1-abc", "5511@c.us");
        assert_eq!(ntfy.primary_notification_target(), "routine-p1-abc");

        let waha = sample_config("waha", "routine-p1-abc", "5511@c.us");
        assert_eq!(waha.primary_notification_target(), "5511@c.us");

        let none = sample_config("none", "routine-p1-abc", "5511@c.us");
        assert_eq!(none.primary_notification_target(), "");
    }

    #[test]
    fn google_redirect_uri_falls_back_to_mcp_public_base_url() {
        let mut cfg = sample_config("ntfy", "", "");
        cfg.mcp_public_base_url = Some("https://box.tail.ts.net:8443".into());
        cfg.google_client_id = "cid".into();
        cfg.google_client_secret = "csec".into();
        assert_eq!(
            cfg.resolved_google_redirect_uri().as_deref(),
            Some("https://box.tail.ts.net:8443/oauth/google/callback")
        );
        assert!(cfg.is_google_calendar_configured());
    }
}
