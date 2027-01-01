use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use anyhow::Result;
use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use routine_core::ParsedTimetable;
use routine_core::api::SseEvent;
use routine_core::media::{MediaItem, MediaKind, MediaListResponse, MediaStatus};
use routine_server::agent::PersonalAgent;
use routine_server::config::AppConfig;
use routine_server::db::Database;
use routine_server::http::{AppState, build_router};
use routine_server::llm::{LlmMessage, LlmProvider, LlmTurn, ToolSpec};
use routine_server::messaging::MessagingChannel;
use routine_server::service::RoutineService;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

struct MockLlm {
    turns: Mutex<VecDeque<LlmTurn>>,
}

impl MockLlm {
    fn new(turns: Vec<LlmTurn>) -> Self {
        Self {
            turns: Mutex::new(turns.into()),
        }
    }
}

#[async_trait]
impl LlmProvider for MockLlm {
    fn provider_name(&self) -> &'static str {
        "mock"
    }

    async fn chat_with_tools(&self, _messages: &[LlmMessage], _tools: &[ToolSpec]) -> Result<LlmTurn> {
        let mut q = self.turns.lock().unwrap();
        Ok(q.pop_front()
            .unwrap_or_else(|| LlmTurn::Text("Ok!".to_string())))
    }

    async fn extract_schedule_from_pdf(
        &self,
        _pdf_bytes: &[u8],
        _hint: Option<&str>,
    ) -> Result<ParsedTimetable> {
        Ok(ParsedTimetable {
            semester_label: "2026/1".into(),
            courses: vec![],
            warnings: vec![],
        })
    }
}

#[derive(Default)]
struct MockMessenger;

#[async_trait]
impl MessagingChannel for MockMessenger {
    async fn send_text(&self, _chat_id: &str, _text: &str) -> Result<()> {
        Ok(())
    }

    async fn download_media(&self, _media_url: &str) -> Result<Vec<u8>> {
        Ok(vec![])
    }
}

fn test_config() -> AppConfig {
    AppConfig {
        bind_addr: "127.0.0.1:0".into(),
        database_url: "sqlite::memory:".into(),
        api_auth_token: "test-secret-token".into(),
        mcp_auth_token: "test-mcp-secret".into(),
        mcp_public_base_url: None,
        mcp_oauth_password: "oauth-test-password".into(),
        mcp_allow_static_token: true,
        mcp_oauth_static_client_id: None,
        mcp_oauth_static_client_secret: None,
        mcp_oauth_static_redirect_uris: vec![],
        local_tz_offset_minutes: -180,
        llm_provider: "mock".into(),
        gemini_api_key: String::new(),
        gemini_model: "mock".into(),
        openai_compat_base_url: String::new(),
        openai_compat_api_key: String::new(),
        openai_compat_model: String::new(),
        notification_provider: "waha".into(),
        ntfy_base_url: String::new(),
        ntfy_public_base_url: None,
        ntfy_topic: String::new(),
        ntfy_token: String::new(),
        waha_base_url: String::new(),
        waha_api_key: String::new(),
        waha_session: "default".into(),
        waha_webhook_secret: String::new(),
        whatsapp_primary_chat_id: "5535999999999@c.us".into(),
        whatsapp_allowed_chat_ids: vec![],
        morning_briefing_time: "08:00".into(),
        evening_checkin_time: "21:30".into(),
        reminder_lead_minutes: 15,
        google_client_id: String::new(),
        google_client_secret: String::new(),
        google_redirect_uri: None,
        google_sync_interval_secs: 180,
        google_sync_past_days: 7,
        google_sync_future_days: 30,
    }
}

async fn setup_app() -> (axum::Router, AppState) {
    let db = Database::connect("sqlite::memory:").await.unwrap();
    let cfg = test_config();
    let service = RoutineService::new(db, cfg);
    let llm: Arc<dyn LlmProvider> = Arc::new(MockLlm::new(vec![]));
    let agent = PersonalAgent::new(service.clone(), llm.clone());
    let messenger: Arc<dyn MessagingChannel> = Arc::new(MockMessenger);
    let state = AppState {
        google_sync: routine_server::google_calendar::GoogleCalendarSyncer::new(
            service.clone(),
            Arc::new(routine_server::google_calendar::client::ReqwestGoogleCalendarClient::new()),
        ),
        service,
        agent,
        llm,
        messenger,
    };
    let router = build_router(state.clone());
    (router, state)
}

async fn send_json(
    router: &axum::Router,
    method: &str,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        builder = builder.header("authorization", format!("Bearer {tok}"));
    }
    let req = if let Some(b) = body {
        builder
            .header("content-type", "application/json")
            .body(Body::from(b.to_string()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };
    let resp = router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null);
    (status, val)
}

#[tokio::test]
async fn test_media_rest_crud_status_roundtrip_and_url_clear() {
    let (router, state) = setup_app().await;
    let mut rx = state.service.events_tx.subscribe();

    // Unauthorized without bearer token
    let (status, _) = send_json(
        &router,
        "POST",
        "/api/v1/media",
        None,
        Some(json!({
            "kind": "read",
            "title": "Meditações",
            "reason": "Para lidar com ansiedade"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Create item
    let (status, val) = send_json(
        &router,
        "POST",
        "/api/v1/media",
        Some("test-secret-token"),
        Some(json!({
            "kind": "read",
            "title": "  Meditações  ",
            "reason": "  Para lidar com ansiedade e foco  ",
            "url": "https://example.com/book",
            "tags": [" Foco ", "foco", "TCC"]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let created: MediaItem = serde_json::from_value(val).unwrap();
    assert_eq!(created.kind, MediaKind::Read);
    assert_eq!(created.title, "Meditações");
    assert_eq!(created.reason, "Para lidar com ansiedade e foco");
    assert_eq!(created.url.as_deref(), Some("https://example.com/book"));
    assert_eq!(created.tags, vec!["foco", "tcc"]);
    assert_eq!(created.status, MediaStatus::Queued);
    assert!(created.completed_at.is_none());

    // SSE event emitted on create
    let ev = rx.try_recv().expect("expected SSE event on create");
    assert!(matches!(ev, SseEvent::ScheduleUpdated { changeset_id: None, .. }));

    // PATCH status -> in_progress (omit url -> must preserve existing URL)
    let (status, val) = send_json(
        &router,
        "PATCH",
        &format!("/api/v1/media/{}", created.id),
        Some("test-secret-token"),
        Some(json!({ "status": "in_progress" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let in_prog: MediaItem = serde_json::from_value(val).unwrap();
    assert_eq!(in_prog.status, MediaStatus::InProgress);
    assert_eq!(in_prog.url.as_deref(), Some("https://example.com/book"));
    assert!(in_prog.completed_at.is_none());

    // GET filtered active list + counts check
    let (status, val) = send_json(
        &router,
        "GET",
        "/api/v1/media?kind=read&status=active&q=foco",
        Some("test-secret-token"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let list_resp: MediaListResponse = serde_json::from_value(val).unwrap();
    assert_eq!(list_resp.items.len(), 1);
    assert_eq!(list_resp.counts.total_active, 1);
    assert_eq!(list_resp.counts.in_progress, 1);
    assert_eq!(list_resp.counts.active_read, 1);
    assert_eq!(list_resp.counts.done, 0);

    // PATCH status -> done and clear url via empty string ""
    let (status, val) = send_json(
        &router,
        "PATCH",
        &format!("/api/v1/media/{}", created.id),
        Some("test-secret-token"),
        Some(json!({ "status": "done", "url": "" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let done_item: MediaItem = serde_json::from_value(val).unwrap();
    assert_eq!(done_item.status, MediaStatus::Done);
    assert_eq!(done_item.url, None);
    assert!(done_item.completed_at.is_some());

    let (_, val) = send_json(&router, "GET", "/api/v1/media", Some("test-secret-token"), None).await;
    let after_done: MediaListResponse = serde_json::from_value(val).unwrap();
    assert_eq!(after_done.counts.total_active, 0);
    assert_eq!(after_done.counts.done, 1);

    // Reopen done -> queued clears completed_at and restores active counts
    let (status, val) = send_json(
        &router,
        "PATCH",
        &format!("/api/v1/media/{}", created.id),
        Some("test-secret-token"),
        Some(json!({ "status": "queued" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let reopened: MediaItem = serde_json::from_value(val).unwrap();
    assert_eq!(reopened.status, MediaStatus::Queued);
    assert!(reopened.completed_at.is_none());

    let (_, val) = send_json(&router, "GET", "/api/v1/media", Some("test-secret-token"), None).await;
    let after_reopen: MediaListResponse = serde_json::from_value(val).unwrap();
    assert_eq!(after_reopen.counts.total_active, 1);
    assert_eq!(after_reopen.counts.active_read, 1);
    assert_eq!(after_reopen.counts.done, 0);

    // Delete item
    let (status, val) = send_json(
        &router,
        "DELETE",
        &format!("/api/v1/media/{}", created.id),
        Some("test-secret-token"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(val["deleted"], true);

    // Patching deleted/unknown ID returns 404
    let (status, _) = send_json(
        &router,
        "PATCH",
        &format!("/api/v1/media/{}", Uuid::new_v4()),
        Some("test-secret-token"),
        Some(json!({ "status": "done" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_media_rest_validation_errors() {
    let (router, _) = setup_app().await;

    // Blank reason
    let (status, _) = send_json(
        &router,
        "POST",
        "/api/v1/media",
        Some("test-secret-token"),
        Some(json!({ "kind": "read", "title": "Livro", "reason": "   " })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Blank title
    let (status, _) = send_json(
        &router,
        "POST",
        "/api/v1/media",
        Some("test-secret-token"),
        Some(json!({ "kind": "read", "title": "", "reason": "Motivo válido" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Invalid URL scheme
    let (status, _) = send_json(
        &router,
        "POST",
        "/api/v1/media",
        Some("test-secret-token"),
        Some(json!({
            "kind": "watch",
            "title": "Vídeo",
            "reason": "Motivo válido",
            "url": "javascript:alert(1)"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Invalid query kind/status
    let (status, _) = send_json(
        &router,
        "GET",
        "/api/v1/media?kind=invalid",
        Some("test-secret-token"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = send_json(
        &router,
        "GET",
        "/api/v1/media?status=bogus",
        Some("test-secret-token"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Create valid then attempt PATCH with whitespace reason
    let (status, val) = send_json(
        &router,
        "POST",
        "/api/v1/media",
        Some("test-secret-token"),
        Some(json!({ "kind": "listen", "title": "Podcast", "reason": "Motivo inicial" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let created: MediaItem = serde_json::from_value(val).unwrap();

    let (status, _) = send_json(
        &router,
        "PATCH",
        &format!("/api/v1/media/{}", created.id),
        Some("test-secret-token"),
        Some(json!({ "reason": "   " })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn test_mcp_tools_list_and_media_lifecycle() {
    let (router, _) = setup_app().await;

    // 1. tools/list exposes all 4 media tools and semantic guidance
    let (status, val) = send_json(
        &router,
        "POST",
        "/mcp",
        Some("test-mcp-secret"),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/list",
            "params": {}
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let tools = val["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    assert!(names.contains(&"add_media_item"));
    assert!(names.contains(&"list_media_items"));
    assert!(names.contains(&"update_media_item"));
    assert!(names.contains(&"delete_media_item"));

    let list_tool = tools
        .iter()
        .find(|t| t["name"] == "list_media_items")
        .unwrap();
    let desc = list_tool["description"].as_str().unwrap();
    assert!(
        desc.contains("query") && desc.contains("reason"),
        "expected semantic guidance in list_media_items description, got: {desc}"
    );

    // 2. add_media_item with blank reason returns isError: true
    let (status, val) = send_json(
        &router,
        "POST",
        "/mcp",
        Some("test-mcp-secret"),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "add_media_item",
                "arguments": {
                    "kind": "read",
                    "title": "Livro sem motivo",
                    "reason": "   "
                }
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(val["result"]["isError"], true);

    // 3. add_media_item valid book + podcast
    let (_, val_book) = send_json(
        &router,
        "POST",
        "/mcp",
        Some("test-mcp-secret"),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "add_media_item",
                "arguments": {
                    "kind": "read",
                    "title": "Meditações",
                    "reason": "Para lidar com ansiedade e foco no que controlo",
                    "url": "https://example.com/meditacoes",
                    "tags": ["estoicismo", "foco"]
                }
            }
        })),
    )
    .await;
    assert_eq!(val_book["result"]["isError"], false);
    let book_id = val_book["result"]["structuredContent"]["item"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let (_, val_pod) = send_json(
        &router,
        "POST",
        "/mcp",
        Some("test-mcp-secret"),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "add_media_item",
                "arguments": {
                    "kind": "listen",
                    "title": "Huberman Lab — Sono",
                    "reason": "Melhorar higiene do sono"
                }
            }
        })),
    )
    .await;
    assert_eq!(val_pod["result"]["isError"], false);

    // 4. list_media_items filtered by kind=read without query returns full active read list
    let (_, val_list) = send_json(
        &router,
        "POST",
        "/mcp",
        Some("test-mcp-secret"),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "list_media_items",
                "arguments": { "kind": "read" }
            }
        })),
    )
    .await;
    assert_eq!(val_list["result"]["isError"], false);
    let list_resp: MediaListResponse =
        serde_json::from_value(val_list["result"]["structuredContent"].clone()).unwrap();
    assert_eq!(list_resp.items.len(), 1);
    assert_eq!(list_resp.items[0].title, "Meditações");
    assert_eq!(
        list_resp.items[0].reason,
        "Para lidar com ansiedade e foco no que controlo"
    );
    assert_eq!(list_resp.counts.total_active, 2);
    assert_eq!(list_resp.counts.active_read, 1);
    assert_eq!(list_resp.counts.active_listen, 1);

    // 5. update_media_item -> done & clear url
    let (_, val_upd) = send_json(
        &router,
        "POST",
        "/mcp",
        Some("test-mcp-secret"),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {
                "name": "update_media_item",
                "arguments": {
                    "item_id": book_id,
                    "status": "done",
                    "url": ""
                }
            }
        })),
    )
    .await;
    assert_eq!(val_upd["result"]["isError"], false);
    assert_eq!(
        val_upd["result"]["structuredContent"]["item"]["status"],
        "done"
    );
    assert!(val_upd["result"]["structuredContent"]["item"]["url"].is_null());

    // Default active list now excludes done book; status=done includes it
    let (_, val_active) = send_json(
        &router,
        "POST",
        "/mcp",
        Some("test-mcp-secret"),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {
                "name": "list_media_items",
                "arguments": { "kind": "read" }
            }
        })),
    )
    .await;
    assert_eq!(
        val_active["result"]["structuredContent"]["items"]
            .as_array()
            .unwrap()
            .len(),
        0
    );

    let (_, val_done) = send_json(
        &router,
        "POST",
        "/mcp",
        Some("test-mcp-secret"),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "tools/call",
            "params": {
                "name": "list_media_items",
                "arguments": { "kind": "read", "status": "done" }
            }
        })),
    )
    .await;
    assert_eq!(
        val_done["result"]["structuredContent"]["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // 6. delete_media_item
    let (_, val_del) = send_json(
        &router,
        "POST",
        "/mcp",
        Some("test-mcp-secret"),
        Some(json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "tools/call",
            "params": {
                "name": "delete_media_item",
                "arguments": { "item_id": book_id }
            }
        })),
    )
    .await;
    assert_eq!(val_del["result"]["isError"], false);
    assert_eq!(val_del["result"]["structuredContent"]["deleted"], true);
}

#[tokio::test]
async fn test_deterministic_listas_command_and_truncation() {
    let (_router, state) = setup_app().await;

    // Empty list shortcut
    let empty_resp = state
        .agent
        .handle_message("agent_whatsapp", "listas")
        .await
        .unwrap();
    assert!(
        empty_resp.reply.to_lowercase().contains("nenhum"),
        "expected empty list reply, got: {}",
        empty_resp.reply
    );

    // Seed 23 active items
    for i in 1..=23 {
        let kind = match i % 3 {
            0 => MediaKind::Watch,
            1 => MediaKind::Read,
            _ => MediaKind::Listen,
        };
        state
            .service
            .create_media_item(routine_core::media::CreateMediaItemRequest {
                kind,
                title: format!("Item {i:02}"),
                reason: format!("Motivo interessante número {i}"),
                url: None,
                tags: vec![],
                status: if i == 1 {
                    Some(MediaStatus::InProgress)
                } else {
                    Some(MediaStatus::Queued)
                },
            })
            .await
            .unwrap();
    }

    let resp = state
        .agent
        .handle_message("agent_whatsapp", "/fila")
        .await
        .unwrap();
    let bullet_count = resp
        .reply
        .lines()
        .filter(|l| l.starts_with("• "))
        .count();
    assert_eq!(bullet_count, 20, "expected 20 bullets, got:\n{}", resp.reply);
    assert!(
        resp.reply.contains("Em andamento") && resp.reply.contains("3"),
        "expected in_progress label and +3 overflow, got:\n{}",
        resp.reply
    );
}
