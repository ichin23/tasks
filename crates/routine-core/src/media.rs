use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const MEDIA_TITLE_MAX_CHARS: usize = 200;
pub const MEDIA_REASON_MAX_CHARS: usize = 2000;
pub const MEDIA_URL_MAX_CHARS: usize = 1000;
pub const MEDIA_MAX_TAGS: usize = 10;
pub const MEDIA_TAG_MAX_CHARS: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Read,
    Listen,
    Watch,
}

impl MediaKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Listen => "listen",
            Self::Watch => "watch",
        }
    }

    pub fn from_str_opt(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "read" | "ler" => Some(Self::Read),
            "listen" | "ouvir" => Some(Self::Listen),
            "watch" | "assistir" => Some(Self::Watch),
            _ => None,
        }
    }

    pub fn label_pt(self) -> &'static str {
        match self {
            Self::Read => "Ler",
            Self::Listen => "Ouvir",
            Self::Watch => "Assistir",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaStatus {
    Queued,
    InProgress,
    Done,
}

impl MediaStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::InProgress => "in_progress",
            Self::Done => "done",
        }
    }

    pub fn from_str_opt(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "queued" | "na_fila" => Some(Self::Queued),
            "in_progress" | "em_andamento" => Some(Self::InProgress),
            "done" | "concluido" | "concluído" => Some(Self::Done),
            _ => None,
        }
    }

    pub fn label_pt(self) -> &'static str {
        match self {
            Self::Queued => "Na fila",
            Self::InProgress => "Em andamento",
            Self::Done => "Concluído",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MediaStatusFilter {
    Active,
    Queued,
    InProgress,
    Done,
    All,
}

impl MediaStatusFilter {
    pub fn from_str_opt(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "active" => Some(Self::Active),
            "queued" => Some(Self::Queued),
            "in_progress" => Some(Self::InProgress),
            "done" => Some(Self::Done),
            "all" => Some(Self::All),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaItem {
    pub id: Uuid,
    pub kind: MediaKind,
    pub title: String,
    pub reason: String,
    pub url: Option<String>,
    pub tags: Vec<String>,
    pub status: MediaStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaCounts {
    pub total_active: usize,
    pub in_progress: usize,
    pub active_read: usize,
    pub active_listen: usize,
    pub active_watch: usize,
    pub done: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaListResponse {
    pub items: Vec<MediaItem>,
    pub counts: MediaCounts,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateMediaItemRequest {
    pub kind: MediaKind,
    pub title: String,
    pub reason: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub status: Option<MediaStatus>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateMediaItemRequest {
    #[serde(default)]
    pub kind: Option<MediaKind>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub status: Option<MediaStatus>,
}

pub fn validate_and_normalize_title(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("O título é obrigatório.".to_string());
    }
    if trimmed.chars().count() > MEDIA_TITLE_MAX_CHARS {
        return Err(format!(
            "O título deve ter no máximo {MEDIA_TITLE_MAX_CHARS} caracteres."
        ));
    }
    Ok(trimmed.to_string())
}

pub fn validate_and_normalize_reason(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Informe o motivo pelo qual este item foi salvo.".to_string());
    }
    if trimmed.chars().count() > MEDIA_REASON_MAX_CHARS {
        return Err(format!(
            "O motivo deve ter no máximo {MEDIA_REASON_MAX_CHARS} caracteres."
        ));
    }
    Ok(trimmed.to_string())
}

pub fn validate_and_normalize_url(raw: Option<&str>) -> Result<Option<String>, String> {
    let Some(value) = raw else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > MEDIA_URL_MAX_CHARS {
        return Err(format!(
            "O link deve ter no máximo {MEDIA_URL_MAX_CHARS} caracteres."
        ));
    }
    let lower = trimmed.to_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return Err("O link deve começar com http:// ou https://.".to_string());
    }
    Ok(Some(trimmed.to_string()))
}

pub fn normalize_tags(raw: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for tag in raw {
        let cleaned: String = tag
            .trim()
            .to_lowercase()
            .chars()
            .take(MEDIA_TAG_MAX_CHARS)
            .collect();
        let cleaned = cleaned.trim().to_string();
        if cleaned.is_empty() || out.contains(&cleaned) {
            continue;
        }
        out.push(cleaned);
        if out.len() >= MEDIA_MAX_TAGS {
            break;
        }
    }
    out
}

pub fn fold_search_text(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.to_lowercase().chars() {
        let folded = match ch {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            other => other,
        };
        out.push(folded);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_serde_snake_case_enums() {
        assert_eq!(serde_json::to_string(&MediaKind::Read).unwrap(), "\"read\"");
        assert_eq!(serde_json::to_string(&MediaKind::Listen).unwrap(), "\"listen\"");
        assert_eq!(serde_json::to_string(&MediaKind::Watch).unwrap(), "\"watch\"");
        assert_eq!(serde_json::to_string(&MediaStatus::Queued).unwrap(), "\"queued\"");
        assert_eq!(
            serde_json::to_string(&MediaStatus::InProgress).unwrap(),
            "\"in_progress\""
        );
        assert_eq!(serde_json::to_string(&MediaStatus::Done).unwrap(), "\"done\"");
        assert_eq!(MediaKind::from_str_opt("read"), Some(MediaKind::Read));
        assert_eq!(MediaKind::from_str_opt("invalid"), None);
        assert_eq!(
            MediaStatus::from_str_opt("in_progress"),
            Some(MediaStatus::InProgress)
        );
        assert_eq!(
            MediaStatusFilter::from_str_opt("active"),
            Some(MediaStatusFilter::Active)
        );
    }

    #[test]
    fn test_validation_rejects_blank_title_and_reason() {
        assert!(validate_and_normalize_title("   ").is_err());
        assert!(validate_and_normalize_reason("\n\t  ").is_err());

        let too_long_title = "a".repeat(MEDIA_TITLE_MAX_CHARS + 1);
        assert!(validate_and_normalize_title(&too_long_title).is_err());

        let too_long_reason = "b".repeat(MEDIA_REASON_MAX_CHARS + 1);
        assert!(validate_and_normalize_reason(&too_long_reason).is_err());

        assert_eq!(
            validate_and_normalize_title("  Meditações  ").unwrap(),
            "Meditações"
        );
        assert_eq!(
            validate_and_normalize_reason("  Para lidar com ansiedade  ").unwrap(),
            "Para lidar com ansiedade"
        );
    }

    #[test]
    fn test_url_validation_and_clearing() {
        assert_eq!(validate_and_normalize_url(None).unwrap(), None);
        assert_eq!(validate_and_normalize_url(Some("   ")).unwrap(), None);
        assert_eq!(
            validate_and_normalize_url(Some(" https://example.com/book ")).unwrap(),
            Some("https://example.com/book".to_string())
        );
        assert!(validate_and_normalize_url(Some("javascript:alert(1)")).is_err());
        assert!(validate_and_normalize_url(Some("ftp://example.com/file")).is_err());
        let too_long_url = format!("https://example.com/{}", "x".repeat(MEDIA_URL_MAX_CHARS));
        assert!(validate_and_normalize_url(Some(&too_long_url)).is_err());
    }

    #[test]
    fn test_tag_normalization() {
        let input: Vec<String> = vec!["  Foco ", "foco", "", "TCC", "  "]
            .into_iter()
            .map(String::from)
            .collect();
        assert_eq!(normalize_tags(&input), vec!["foco", "tcc"]);

        let many: Vec<String> = (0..12).map(|i| format!("tag-{i}")).collect();
        assert_eq!(normalize_tags(&many).len(), MEDIA_MAX_TAGS);

        let long_tag = vec!["á".repeat(55)];
        let normalized = normalize_tags(&long_tag);
        assert_eq!(normalized.len(), 1);
        assert_eq!(normalized[0].chars().count(), MEDIA_TAG_MAX_CHARS);
    }

    #[test]
    fn test_fold_search_text_pt_br() {
        let folded = fold_search_text("Estética & Filosofia — Ação Ótima");
        assert!(folded.contains("estetica"));
        assert!(folded.contains("filosofia"));
        assert!(folded.contains("acao"));
        assert!(folded.contains("otima"));
    }
}
