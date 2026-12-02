//! Zorrow MCP Server — Model Context Protocol for AI agent browser control.
//!
//! Exposes Zorrow's multi-context browser runtime as MCP tools so any
//! MCP-compatible client (Claude, Cursor, etc.) can drive the browser.
//!
//! Page tools take an optional `context` (a context UUID). Omit it to use
//! the default context. Use `context.create` / `context.list` /
//! `context.remove` to manage isolated sessions.
//!
//! SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use zorrow_core::{RuntimeConfig, ZResult};
use zorrow_runtime::Runtime;

mod transport;

pub use transport::Transport;

/// MCP tool definition
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

/// MCP resource definition
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resource {
    pub uri: String,
    pub name: String,
    pub description: Option<String>,
    pub mime_type: Option<String>,
}

/// MCP server capabilities. The MCP spec requires object values (not booleans);
/// an empty object `{}` means "present, no sub-capabilities requested."
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerCapabilities {
    pub tools: Value,
    pub resources: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InitializeParams {
    #[serde(default)]
    protocol_version: String,
    #[serde(default)]
    capabilities: Value,
    #[serde(default)]
    client_info: ClientInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct ClientInfo {
    name: String,
    version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InitializeResult {
    protocol_version: String,
    capabilities: ServerCapabilities,
    server_info: ServerInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ServerInfo {
    name: String,
    version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ListToolsResult {
    tools: Vec<Tool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ListResourcesResult {
    resources: Vec<Resource>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CallToolParams {
    name: String,
    arguments: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CallToolResult {
    content: Vec<ToolContent>,
    is_error: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ToolContent {
    #[serde(rename = "type")]
    content_type: String,
    text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ReadResourceParams {
    uri: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ReadResourceResult {
    contents: Vec<ResourceContent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResourceContent {
    uri: String,
    mime_type: String,
    text: String,
}

/// MCP request/response envelope
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "method")]
enum Request {
    #[serde(rename = "initialize")]
    Initialize { params: InitializeParams, id: Value },
    #[serde(rename = "tools/list")]
    ListTools { params: Value, id: Value },
    #[serde(rename = "tools/call")]
    CallTool { params: CallToolParams, id: Value },
    #[serde(rename = "resources/list")]
    ListResources { params: Value, id: Value },
    #[serde(rename = "resources/read")]
    ReadResource {
        params: ReadResourceParams,
        id: Value,
    },
    #[serde(rename = "notifications/initialized")]
    Initialized { params: Value },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Response {
    jsonrpc: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<ResponseError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ResponseError {
    code: i32,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<Value>,
}

/// MCP server state: multi-context browser runtime behind a single MCP surface.
pub struct McpServer {
    runtime: Arc<Runtime>,
    capabilities: ServerCapabilities,
    tools: Vec<Tool>,
    resources: Vec<Resource>,
}

impl McpServer {
    /// Build an MCP server over a Zorrow multi-context runtime.
    pub fn new(runtime: Arc<Runtime>) -> Self {
        let tools = vec![
            Tool {
                name: "page.open".to_string(),
                description: "Open a new page in a context (default context if omitted)"
                    .to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "url": { "type": "string", "description": "URL to open" },
                        "context": { "type": "string", "description": "Context UUID (optional)" }
                    },
                    "required": ["url"]
                }),
            },
            Tool {
                name: "page.observe".to_string(),
                description: "Observe a page (semantic, DOM, or text)".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "page": { "type": "integer" },
                        "context": { "type": "string" },
                        "mode": { "type": "string", "enum": ["semantic", "dom", "text", "accessibility", "network", "diff"], "default": "semantic" },
                        "max_bytes": { "type": "integer" },
                        "max_nodes": { "type": "integer" },
                        "max_depth": { "type": "integer" }
                    },
                    "required": ["page"]
                }),
            },
            Tool {
                name: "page.navigate".to_string(),
                description: "Navigate an existing page to a new URL".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "page": { "type": "integer" },
                        "context": { "type": "string" },
                        "url": { "type": "string" }
                    },
                    "required": ["page", "url"]
                }),
            },
            Tool {
                name: "page.execute".to_string(),
                description: "Execute an action on a page".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "page": { "type": "integer" },
                        "context": { "type": "string" },
                        "action": { "type": "object" }
                    },
                    "required": ["page", "action"]
                }),
            },
            Tool {
                name: "page.close".to_string(),
                description: "Close a page".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "page": { "type": "integer" },
                        "context": { "type": "string" }
                    },
                    "required": ["page"]
                }),
            },
            Tool {
                name: "page.current_url".to_string(),
                description: "Get the current URL of a page".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "page": { "type": "integer" },
                        "context": { "type": "string" }
                    },
                    "required": ["page"]
                }),
            },
            Tool {
                name: "context.create".to_string(),
                description: "Create an isolated browser context (session)".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "persist_cookies": { "type": "boolean" },
                        "persist_storage": { "type": "boolean" }
                    }
                }),
            },
            Tool {
                name: "context.list".to_string(),
                description: "List all context IDs (includes the default)".to_string(),
                input_schema: serde_json::json!({ "type": "object", "properties": {} }),
            },
            Tool {
                name: "context.remove".to_string(),
                description: "Remove a context (not the default)".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "context": { "type": "string" }
                    },
                    "required": ["context"]
                }),
            },
            Tool {
                name: "context.capabilities".to_string(),
                description: "Capability matrix of the active backend in a context".to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "context": { "type": "string" }
                    }
                }),
            },
            Tool {
                name: "context.persist".to_string(),
                description: "Persist current context state (cookies + IndexedDB) to disk"
                    .to_string(),
                input_schema: serde_json::json!({
                    "type": "object",
                    "properties": {},
                    "required": []
                }),
            },
        ];

        let resources = vec![Resource {
            uri: "zorrow://capabilities".to_string(),
            name: "Backend Capabilities".to_string(),
            description: Some("The capability matrix of the active backend".to_string()),
            mime_type: Some("application/json".to_string()),
        }];

        Self {
            runtime,
            capabilities: ServerCapabilities {
                tools: Value::Object(serde_json::Map::new()),
                resources: Value::Object(serde_json::Map::new()),
            },
            tools,
            resources,
        }
    }

    pub async fn run_stdio(&self) -> ZResult<()> {
        let stdin = tokio::io::stdin();
        let mut reader = BufReader::new(stdin);
        let mut stdout = tokio::io::stdout();
        let mut line = String::new();

        loop {
            line.clear();
            let n = reader.read_line(&mut line).await?;
            if n == 0 {
                break;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            let request: Request = match serde_json::from_str(trimmed) {
                Ok(req) => req,
                Err(err) => {
                    let resp = Response {
                        jsonrpc: "2.0".to_string(),
                        id: None,
                        result: None,
                        error: Some(ResponseError {
                            code: -32700,
                            message: format!("Parse error: {err}"),
                            data: None,
                        }),
                    };
                    stdout
                        .write_all(serde_json::to_string(&resp)?.as_bytes())
                        .await?;
                    stdout.write_all(b"\n").await?;
                    stdout.flush().await?;
                    continue;
                }
            };

            let response = self.handle_request(request).await;
            let resp_json = serde_json::to_string(&response)?;
            stdout.write_all(resp_json.as_bytes()).await?;
            stdout.write_all(b"\n").await?;
            stdout.flush().await?;
        }
        Ok(())
    }

    async fn handle_request(&self, request: Request) -> Response {
        match request {
            Request::Initialize { id, .. } => {
                let result = InitializeResult {
                    protocol_version: "2024-11-05".to_string(),
                    capabilities: self.capabilities.clone(),
                    server_info: ServerInfo {
                        name: "zorrow".to_string(),
                        version: zorrow_core::VERSION.to_string(),
                    },
                };
                Response {
                    jsonrpc: "2.0".to_string(),
                    id: Some(id),
                    result: Some(serde_json::to_value(result).unwrap()),
                    error: None,
                }
            }
            Request::ListTools { id, .. } => {
                let result = ListToolsResult {
                    tools: self.tools.clone(),
                };
                Response {
                    jsonrpc: "2.0".to_string(),
                    id: Some(id),
                    result: Some(serde_json::to_value(result).unwrap()),
                    error: None,
                }
            }
            Request::ListResources { id, .. } => {
                let result = ListResourcesResult {
                    resources: self.resources.clone(),
                };
                Response {
                    jsonrpc: "2.0".to_string(),
                    id: Some(id),
                    result: Some(serde_json::to_value(result).unwrap()),
                    error: None,
                }
            }
            Request::ReadResource { params, id } => {
                if params.uri == "zorrow://capabilities" {
                    let ctx = self
                        .runtime
                        .get_context(self.runtime.default_context_id())
                        .await
                        .unwrap();
                    let caps = ctx.capabilities();
                    let result = ReadResourceResult {
                        contents: vec![ResourceContent {
                            uri: params.uri,
                            mime_type: "application/json".to_string(),
                            text: serde_json::to_string_pretty(&caps).unwrap_or_default(),
                        }],
                    };
                    Response {
                        jsonrpc: "2.0".to_string(),
                        id: Some(id),
                        result: Some(serde_json::to_value(result).unwrap()),
                        error: None,
                    }
                } else {
                    Response {
                        jsonrpc: "2.0".to_string(),
                        id: Some(id),
                        result: None,
                        error: Some(ResponseError {
                            code: -32602,
                            message: "Unknown resource".to_string(),
                            data: None,
                        }),
                    }
                }
            }
            Request::CallTool { params, id } => {
                let result = self.call_tool(params).await;
                match result {
                    Ok(content) => Response {
                        jsonrpc: "2.0".to_string(),
                        id: Some(id),
                        result: Some(
                            serde_json::to_value(CallToolResult {
                                content,
                                is_error: false,
                            })
                            .unwrap(),
                        ),
                        error: None,
                    },
                    Err(err) => Response {
                        jsonrpc: "2.0".to_string(),
                        id: Some(id),
                        result: Some(
                            serde_json::to_value(CallToolResult {
                                content: vec![ToolContent {
                                    content_type: "text".to_string(),
                                    text: err.to_string(),
                                }],
                                is_error: true,
                            })
                            .unwrap(),
                        ),
                        error: None,
                    },
                }
            }
            Request::Initialized { .. } => Response {
                jsonrpc: "2.0".to_string(),
                id: None,
                result: None,
                error: None,
            },
        }
    }

    async fn call_tool(&self, params: CallToolParams) -> ZResult<Vec<ToolContent>> {
        // Resolve context (default if omitted).
        let ctx_id = self
            .resolve_context(params.arguments.get("context"))
            .await?;
        let ctx = self.runtime.get_context(ctx_id).await?;

        match params.name.as_str() {
            "page.open" => {
                let url = req_str(&params.arguments, "url")?;
                let page = ctx.open_page(url)?;
                // `id` is the page handle the SDKs consume (PageId.id);
                // `page` is what sibling tools' `page` argument expects.
                Ok(vec![text(serde_json::json!({
                    "id": page.0,
                    "page": page.0,
                    "context": ctx_id.to_string()
                }))])
            }
            "page.observe" => {
                let page = req_int(&params.arguments, "page")?;
                let mode_str = opt_str(&params.arguments, "mode");
                let mode_ref = mode_str.as_deref().unwrap_or("semantic");
                let mode = match mode_ref {
                    "semantic" => zorrow_protocol::ObservationMode::Semantic,
                    "dom" => zorrow_protocol::ObservationMode::Dom,
                    "text" => zorrow_protocol::ObservationMode::Text,
                    "accessibility" => zorrow_protocol::ObservationMode::Accessibility,
                    "network" => zorrow_protocol::ObservationMode::Network,
                    "diff" => zorrow_protocol::ObservationMode::Diff,
                    _ => {
                        return Err(zorrow_core::ZorrowError::Config(format!(
                            "invalid mode: {:?}",
                            mode_str
                        )))
                    }
                };
                let defaults = zorrow_engine_api::SnapshotRequest::default();
                let req = zorrow_engine_api::SnapshotRequest {
                    mode,
                    max_bytes: opt_int(&params.arguments, "max_bytes")
                        .map(|v| v as usize)
                        .unwrap_or(defaults.max_bytes),
                    max_nodes: opt_int(&params.arguments, "max_nodes")
                        .map(|v| v as usize)
                        .unwrap_or(defaults.max_nodes),
                    max_depth: opt_int(&params.arguments, "max_depth")
                        .map(|v| v as u8)
                        .or(defaults.max_depth),
                };
                let obs = ctx.observe(zorrow_engine_api::PageId(page), &req)?;
                Ok(vec![text(serde_json::to_value(obs)?)])
            }
            "page.navigate" => {
                let page = req_int(&params.arguments, "page")?;
                let url = req_str(&params.arguments, "url")?;
                let outcome = ctx.navigate(zorrow_engine_api::PageId(page), url)?;
                Ok(vec![text(serde_json::to_value(outcome)?)])
            }
            "page.execute" => {
                let page = req_int(&params.arguments, "page")?;
                let action_val = params
                    .arguments
                    .get("action")
                    .ok_or_else(|| zorrow_core::ZorrowError::Config("action required".into()))?;
                let action: zorrow_protocol::Action = serde_json::from_value(action_val.clone())
                    .map_err(|e| {
                        zorrow_core::ZorrowError::Config(format!("invalid action: {e}"))
                    })?;
                let result = ctx.execute(zorrow_engine_api::PageId(page), &action)?;
                Ok(vec![text(serde_json::to_value(result)?)])
            }
            "page.close" => {
                let page = req_int(&params.arguments, "page")?;
                ctx.close_page(zorrow_engine_api::PageId(page))?;
                Ok(vec![text(Value::Null)])
            }
            "page.current_url" => {
                let page = req_int(&params.arguments, "page")?;
                let url = ctx.current_url(zorrow_engine_api::PageId(page))?;
                Ok(vec![text(serde_json::json!({ "url": url }))])
            }
            "context.create" => {
                let mut cfg = zorrow_runtime::ContextConfig::default();
                if let Some(v) = params
                    .arguments
                    .get("persist_cookies")
                    .and_then(|v| v.as_bool())
                {
                    cfg.persist_cookies = v;
                }
                if let Some(v) = params
                    .arguments
                    .get("persist_storage")
                    .and_then(|v| v.as_bool())
                {
                    cfg.persist_storage = v;
                }
                let id = self.runtime.create_context(cfg).await?;
                Ok(vec![text(serde_json::json!({ "context": id.to_string() }))])
            }
            "context.list" => {
                let ids = self.runtime.list_contexts().await;
                Ok(vec![text(serde_json::json!({
                    "contexts": ids.iter().map(|i| i.to_string()).collect::<Vec<_>>(),
                    "default": self.runtime.default_context_id().to_string()
                }))])
            }
            "context.remove" => {
                let id = self
                    .resolve_context(params.arguments.get("context"))
                    .await?;
                self.runtime.remove_context(id).await?;
                Ok(vec![text(Value::Null)])
            }
            "context.persist" => {
                self.runtime.persist_all_contexts().await?;
                Ok(vec![text(Value::Null)])
            }
            "context.capabilities" => {
                let caps = ctx.capabilities();
                Ok(vec![text(serde_json::to_value(caps)?)])
            }
            _ => Err(zorrow_core::ZorrowError::Config(format!(
                "unknown tool: {}",
                params.name
            ))),
        }
    }

    /// Resolve a `context` argument to a `ContextId` (default if omitted).
    async fn resolve_context(&self, raw: Option<&Value>) -> ZResult<zorrow_runtime::ContextId> {
        use zorrow_runtime::ContextId;
        match raw {
            None => Ok(self.runtime.default_context_id()),
            Some(v) => {
                let s = v.as_str().ok_or_else(|| {
                    zorrow_core::ZorrowError::Config("context must be a string".into())
                })?;
                ContextId::parse(s).ok_or_else(|| {
                    zorrow_core::ZorrowError::Config(format!("invalid context: {s}"))
                })
            }
        }
    }
}

// ---- small helpers ----
fn req_str<'a>(args: &'a Value, key: &str) -> ZResult<&'a str> {
    args.get(key)
        .and_then(|v| v.as_str())
        .ok_or_else(|| zorrow_core::ZorrowError::Config(format!("{key} required (string)")))
}

fn req_int(args: &Value, key: &str) -> ZResult<u64> {
    args.get(key)
        .and_then(|v| v.as_u64())
        .ok_or_else(|| zorrow_core::ZorrowError::Config(format!("{key} required (integer)")))
}

fn opt_str(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

fn opt_int(args: &Value, key: &str) -> Option<u64> {
    args.get(key).and_then(|v| v.as_u64())
}

fn text(v: Value) -> ToolContent {
    ToolContent {
        content_type: "text".to_string(),
        text: v.to_string(),
    }
}

/// A runtime built with the text backend (default, no external browser).
pub fn text_runtime() -> ZResult<Arc<Runtime>> {
    let mut config = RuntimeConfig::default();
    use std::env;
    use std::path::PathBuf;
    let home = env::var("HOME").unwrap_or_else(|_| ".".to_string());
    config.storage_path = Some(PathBuf::from(format!("{home}/zorrow_data")));
    use zorrow_backend_text::TextBackend;
    let rt = Runtime::new(config, move |cfg| Ok(Box::new(TextBackend::new(cfg)?)))?;
    rt.restore_default_context()?;
    Ok(Arc::new(rt))
}

/// A runtime built with the CDP backend (Chromium / Lightpanda via WebSocket).
#[cfg(not(feature = "cdp"))]
pub fn cdp_runtime(_cdp_endpoint: String) -> ZResult<Arc<Runtime>> {
    Err(zorrow_core::ZorrowError::Unsupported {
        backend: "mcp".into(),
        feature: "CDP backend (requires --features cdp on zorrow-mcp)".into(),
    })
}

/// A runtime built with the CDP backend (Chromium / Lightpanda via WebSocket).
#[cfg(feature = "cdp")]
pub fn cdp_runtime(cdp_endpoint: String) -> ZResult<Arc<Runtime>> {
    use zorrow_backend_cdp::CdpBackend;
    let mut config = RuntimeConfig::default();
    use std::env;
    use std::path::PathBuf;
    let home = env::var("HOME").unwrap_or_else(|_| ".".to_string());
    config.storage_path = Some(PathBuf::from(format!("{home}/zorrow_data")));
    // CDP I/O happens behind block_on in the adapter; single-threaded tokio
    // is enough here — the async connect happens at construction time only.
    let endpoint_clone = cdp_endpoint.clone();
    let rt = Runtime::new(config, move |cfg| {
        Ok(Box::new(CdpBackend::new(cfg, endpoint_clone.clone())?))
    })?;
    rt.restore_default_context()?;
    Ok(Arc::new(rt))
}

/// A runtime built with Lightpanda launched as a subprocess (requires `lightpanda` feature on zorrow-backend-cdp).
#[cfg(all(feature = "cdp", feature = "lightpanda"))]
pub async fn lightpanda_runtime() -> ZResult<Arc<Runtime>> {
    use zorrow_backend_cdp::{connect_lightpanda, CdpBackend};
    let mut config = RuntimeConfig::default();
    use std::env;
    use std::path::PathBuf;
    let home = env::var("HOME").unwrap_or_else(|_| ".".to_string());
    config.storage_path = Some(PathBuf::from(format!("{home}/zorrow_data")));
    // Launch Lightpanda first, then create runtime with factory that connects to it.
    // We use port 0 to let OS assign, then extract the actual port from the backend.
    let backend = connect_lightpanda(config.clone(), None, 0).await?;
    let port = backend.get_lightpanda_port().unwrap_or(9223);
    let cdp_url = format!("http://127.0.0.1:{}/json", port);
    let rt = Runtime::new(config, move |cfg| {
        Ok(Box::new(CdpBackend::new(cfg, cdp_url.clone())?))
    })?;
    rt.restore_default_context()?;
    Ok(Arc::new(rt))
}

#[cfg(all(feature = "cdp", not(feature = "lightpanda")))]
pub async fn lightpanda_runtime() -> ZResult<Arc<Runtime>> {
    Err(zorrow_core::ZorrowError::Unsupported {
        backend: "mcp".into(),
        feature: "Lightpanda (requires --features lightpanda on zorrow-backend-cdp)".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_runtime_builds_with_default_context() {
        let rt = text_runtime().expect("runtime");
        let handle = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        handle.block_on(async {
            assert!(!rt.list_contexts().await.is_empty());
        });
    }

    #[test]
    fn initialize_response_uses_camel_case_wire_fields() {
        // The MCP wire protocol is camelCase; real clients (Claude, Cursor,
        // the official SDK) validate the initialize result against it. A
        // snake_case response made every MCP client's handshake fail.
        let result = InitializeResult {
            protocol_version: "2024-11-05".to_string(),
            capabilities: ServerCapabilities {
                tools: Value::Object(serde_json::Map::new()),
                resources: Value::Object(serde_json::Map::new()),
            },
            server_info: ServerInfo {
                name: "zorrow".to_string(),
                version: "0.1.0".to_string(),
            },
        };
        let json = serde_json::to_value(&result).expect("serialize");
        assert!(json.get("protocolVersion").is_some(), "must be camelCase");
        assert!(json.get("serverInfo").is_some(), "must be camelCase");
        assert!(json.get("capabilities").is_some());
        // Capabilities must be objects, not booleans (spec requirement).
        assert_eq!(
            json["capabilities"]["tools"],
            Value::Object(serde_json::Map::new())
        );
    }

    #[test]
    fn tool_input_schema_is_camel_case() {
        let tool = Tool {
            name: "page.open".to_string(),
            description: "d".to_string(),
            input_schema: Value::Object(serde_json::Map::new()),
        };
        let json = serde_json::to_value(&tool).expect("serialize");
        assert!(
            json.get("inputSchema").is_some(),
            "input_schema must be inputSchema"
        );
    }
}
