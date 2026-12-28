use std::fs;
use std::path::PathBuf;

use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesktopConfig {
    pub server_url: String,
    pub api_token: String,
    #[serde(default = "default_true")]
    pub dark_mode: bool,
    #[serde(default = "default_true")]
    pub notifications_enabled: bool,
    #[serde(default = "default_true")]
    pub agent_drawer_open: bool,
}

fn default_true() -> bool {
    true
}

impl Default for DesktopConfig {
    fn default() -> Self {
        Self {
            server_url: "http://127.0.0.1:8080".to_string(),
            api_token: "dev-token-change-me".to_string(),
            dark_mode: true,
            notifications_enabled: true,
            agent_drawer_open: true,
        }
    }
}

impl DesktopConfig {
    pub fn config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("routine-desktop").join("config.json"))
    }

    pub fn load() -> Self {
        let mut cfg = Self::config_path()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<Self>(&s).ok())
            .unwrap_or_default();

        if let Ok(url) = std::env::var("ROUTINE_SERVER_URL")
            && !url.trim().is_empty()
        {
            cfg.server_url = url.trim().trim_end_matches('/').to_string();
        }
        if let Ok(token) = std::env::var("API_AUTH_TOKEN")
            && !token.trim().is_empty()
        {
            cfg.api_token = token.trim().to_string();
        }

        cfg
    }

    pub fn save(&self) -> Result<()> {
        if let Some(path) = Self::config_path() {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            let json = serde_json::to_string_pretty(self)?;
            fs::write(path, json)?;
        }
        Ok(())
    }

    pub fn normalized_base_url(&self) -> String {
        self.server_url.trim().trim_end_matches('/').to_string()
    }
}
