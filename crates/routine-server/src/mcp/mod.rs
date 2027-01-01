pub mod oauth;

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::agent::build_tool_specs;
use crate::http::AppState;

const DEFAULT_PROTOCOL_VERSION: &str = "2025-03-26";

#[derive(Debug, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: String,
    #[serde(default)]
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

/// MCP Streamable HTTP `GET /mcp` handler (authenticated via `oauth::mcp_auth_middleware`).
/// Returns `405 Method Not Allowed` since this server does not push unsolicited SSE streams.
pub async fn get_mcp() -> Response {
    StatusCode::METHOD_NOT_ALLOWED.into_response()
}

/// MCP Streamable HTTP `DELETE /mcp` handler (authenticated via `oauth::mcp_auth_middleware`).
pub async fn delete_mcp() -> Response {
    StatusCode::NO_CONTENT.into_response()
}

/// MCP Streamable HTTP endpoint (JSON-RPC 2.0) compatible with ChatGPT, Gemini,
/// Claude Code, Gemini CLI, and standard MCP clients (authenticated via `oauth::mcp_auth_middleware`).
pub async fn post_mcp(
    State(state): State<AppState>,
    Json(req): Json<JsonRpcRequest>,
) -> Response {

    if req.jsonrpc != "2.0" {
        return Json(json!({
            "jsonrpc": "2.0",
            "id": req.id.unwrap_or(Value::Null),
            "error": { "code": -32600, "message": "Invalid JSON-RPC version; expected 2.0" }
        }))
        .into_response();
    }

    // Notifications (no `id`) return 202 Accepted with empty body per MCP Streamable HTTP spec
    if req.id.is_none() || req.method.starts_with("notifications/") {
        return StatusCode::ACCEPTED.into_response();
    }

    let id = req.id.unwrap_or(Value::Null);

    match req.method.as_str() {
        "initialize" => {
            let requested_version = req.params["protocolVersion"]
                .as_str()
                .unwrap_or(DEFAULT_PROTOCOL_VERSION);
            Json(json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": requested_version,
                    "capabilities": {
                        "tools": { "listChanged": false }
                    },
                    "serverInfo": {
                        "name": "routine-server",
                        "version": env!("CARGO_PKG_VERSION")
                    },
                    "instructions": "Agente determinístico de rotina, agenda, projetos, hábitos flexíveis (ex: academia), controle de faltas universitárias e fila pessoal de itens para ler, ouvir e assistir (`add_media_item`, `list_media_items`, `update_media_item`, `delete_media_item`). Para recomendar algo da lista sobre um tema, chame `list_media_items` sem `query` estreito e compare semanticamente os motivos (`reason`). Nunca marque falta em aula sem aprovação explícita do usuário (use reschedule_horizon para gerar propostas e approve_proposal após confirmação). Respeite a preferência de auto-reorganização do usuário: se uma tool retornar `auto_rescheduled: false`, NÃO chame `reschedule_horizon` automaticamente sem pedido explícito do usuário."
                }
            }))
            .into_response()
        }
        "ping" => Json(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {}
        }))
        .into_response(),
        "tools/list" => {
            let tools: Vec<Value> = build_tool_specs()
                .into_iter()
                .map(|t| {
                    json!({
                        "name": t.name,
                        "description": t.description,
                        "inputSchema": t.parameters
                    })
                })
                .collect();
            Json(json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "tools": tools }
            }))
            .into_response()
        }
        "tools/call" => {
            let Some(name) = req.params["name"].as_str() else {
                return Json(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": { "code": -32602, "message": "Missing params.name" }
                }))
                .into_response();
            };
            let arguments = req
                .params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));

            match state
                .agent
                .execute_tool_value("mcp", name, &arguments)
                .await
            {
                Ok((val, _cs_id)) => {
                    let text = serde_json::to_string_pretty(&val)
                        .unwrap_or_else(|_| val.to_string());
                    Json(json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {
                            "content": [{ "type": "text", "text": text }],
                            "structuredContent": val,
                            "isError": false
                        }
                    }))
                    .into_response()
                }
                Err(err) => Json(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": format!("Erro ao executar '{name}': {err}") }],
                        "isError": true
                    }
                }))
                .into_response(),
            }
        }
        other => Json(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("Method not found: {other}") }
        }))
        .into_response(),
    }
}
