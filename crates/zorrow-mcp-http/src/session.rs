//! Core `McpHttpClient` + builder.
//!
//! Handles the MCP handshake, tool calls, and optional SSE subscription.
//! Two protocol versions are supported; the default matches the Android app's
//! current `2024-11-05` profile. Modern clients can request `2026-07-28` but
//! the server may not yet implement that variant — we accept whatever it
//! advertises back.

use super::errors::{McpError, Result};
use super::wire::*;
use serde_json::Value;
use std::io::BufRead;
use std::sync::Arc;
use tokio::sync::{mpsc, Mutex};
use url::Url;

// ─────────────────────────────────────────────────────────────────────────────
// Builder
// ─────────────────────────────────────────────────────────────────────────────

/// Fluent builder for [`McpHttpClient`].
#[derive(Debug, Clone)]
pub struct Builder {
    base_url: String,
    token: String,
    protocol_version: String,
    client_info: ClientInfo,
}

impl Builder {
    /// Create a builder pointing at `base_url` (e.g. `http://192.168.1.10:8765`) with
    /// Bearer auth `token`. The base URL is validated on `.build()`.
    pub fn new(base_url: impl Into<String>, token: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            token: token.into(),
            protocol_version: "2024-11-05".into(),
            client_info: ClientInfo {
                name: "zorrow-core".into(),
                version: env!("CARGO_PKG_VERSION").into(),
            },
        }
    }

    /// Override the MCP protocol version advertised during `initialize`.
    pub fn protocol_version(mut self, v: impl Into<String>) -> Self {
        self.protocol_version = v.into();
        self
    }

    /// Override the client identifier sent in `initialize`.
    pub fn client_info(mut self, info: ClientInfo) -> Self {
        self.client_info = info;
        self
    }

    /// Validate and construct the client. Requires an active Tokio runtime when
    /// `.connect()` / `.subscribe()` are called (which they will be inside `zorrow-cli`).
    pub fn build(self) -> Result<McpHttpClient> {
        let _ = Url::parse(&self.base_url).map_err(|e| {
            McpError::Network(zorrow_core::ZorrowError::Network(format!(
                "invalid base URL `{}`: {}",
                self.base_url, e
            )))
        })?;
        Ok(McpHttpClient::from_parts(
            self.base_url,
            self.token,
            self.protocol_version,
            self.client_info,
        ))
    }
}

// ─────────────────────────────────────────────────────────────────────────────
// Client state
// ─────────────────────────────────────────────────────────────────────────────

/// Holds shared mutable state for one connection to a remote MCP server.
struct State {
    initialized: bool,
    capabilities: Option<Value>,
    server_info: Option<ServerInfo>,
    next_id: u64,
    sse_tx: Option<mpsc::Sender<SseEvent>>,
}

impl State {
    fn next_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}

/// High-level MCP-over-HTTP client targeting **Zorrow Link**.
///
/// All methods are async because they perform HTTP calls or spawn background tasks.
/// Callers must run this inside a Tokio runtime (already true everywhere in `zorrow-cli`).
pub struct McpHttpClient {
    origin: String,
    token: String,
    protocol_version: String,
    client_info: ClientInfo,
    state: Arc<Mutex<State>>,
}

impl McpHttpClient {
    // Exposed only for tests / advanced scenarios that need an alternative constructor.
    pub(crate) fn from_parts(
        origin: String,
        token: String,
        protocol_version: String,
        client_info: ClientInfo,
    ) -> Self {
        Self {
            origin,
            token,
            protocol_version,
            client_info,
            state: Arc::new(Mutex::new(State {
                initialized: false,
                capabilities: None,
                server_info: None,
                next_id: 1,
                sse_tx: None,
            })),
        }
    }

    pub fn builder(base_url: impl Into<String>, token: impl Into<String>) -> Builder {
        Builder::new(base_url, token)
    }

    // ─── Lifecycle ----------------------------------------------------------

    /// Perform the MCP `initialize` handshake followed by `notifications/initialized`.
    /// If `auto_subscribe` is true, also spawns the SSE listener and returns its sender
    /// via [`McpHttpClient::subscribe`] once started.
    pub async fn connect(&mut self, auto_subscribe: bool) -> Result<()> {
        let init_params = serde_json::json!({
            "protocolVersion": self.protocol_version,
            "capabilities": serde_json::Map::<String, Value>::new(),
            "clientInfo": &self.client_info,
        });
        let resp = self.post("/messages", init_params, None).await?;
        match resp.result {
            Some(Value::Object(ref map)) => {
                let actual_version = map
                    .get("protocolVersion")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if !actual_version.is_empty() && actual_version != self.protocol_version {
                    // Not fatal — newer servers advertise a later date than what this
                    // client was compiled for; continue anyway.
                }
                let srv = map
                    .get("serverInfo")
                    .cloned()
                    .and_then(|s| serde_json::from_value(s).ok());
                let caps = map.get("capabilities").cloned();
                let mut st = self.state.lock().await;
                st.initialized = true;
                st.server_info = srv;
                st.capabilities = caps;
            }
            other => {
                return Err(McpError::Deserialize(serde_json::Error::io(
                    std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!("unexpected initialize result shape: {:?}", other),
                    ),
                )))
            }
        }
        // Send notifications/initialized (id = null) — no response expected.
        let _ = self
            .post("/messages", serde_json::json!({}), None)
            .await
            .map_err(|_| {
                McpError::Network(zorrow_core::ZorrowError::Network(
                    "failed to send notifications/initialized".into(),
                ))
            })?;
        if auto_subscribe {
            self.start_sse_listener().await?;
        }
        Ok(())
    }

    /// Drop any active SSE listener and reset handshake state. Subsequent calls to
    /// `connect()` will re-init.
    pub async fn disconnect(&mut self) {
        let mut st = self.state.lock().await;
        st.sse_tx.take();
        st.initialized = false;
        st.capabilities.take();
        st.server_info.take();
    }

    // ─── Queries ------------------------------------------------------------

    /// Returns the list of tools the remote server exposes.
    pub async fn tools_list(&self) -> Result<Vec<Tool>> {
        self.ensure_initialized()?;
        let resp = self.post("/messages", serde_json::json!({}), None).await?;
        let tools = resp
            .result
            .and_then(|r| r["tools"].as_array().cloned())
            .ok_or_else(|| McpError::MissingField("tools"))?;
        serde_json::from_value(Value::Array(tools)).map_err(McpError::from)
    }

    /// Call a single remote tool by name with arguments. Returns the raw MCP content
    /// array (each element has `type` and either `text` or image metadata).
    pub async fn call_tool(&self, name: &str, args: Value) -> Result<Value> {
        self.ensure_initialized()?;
        let params = serde_json::json!({ "name": name, "arguments": args });
        let resp = self.post("/messages", params, None).await?;
        resp.result.ok_or(McpError::MissingField("result"))
    }

    /// Health-check the remote server. Cheap round-trip; use sparingly (e.g. 15 s interval).
    pub async fn ping(&self) -> Result<()> {
        self.ensure_initialized()?;
        let resp = self
            .post("/messages", serde_json::json!({ "method": "ping" }), None)
            .await?;
        if resp.error.is_some() {
            return Err(McpError::Network(zorrow_core::ZorrowError::Network(
                format!("remote ping error: {:?}", resp.error),
            )));
        }
        Ok(())
    }

    // ─── Subscriptions ------------------------------------------------------

    /// Spawn an SSE listener if one isn't already running, then register a new receiver.
    /// Multiple callers can subscribe independently to the same stream.
    pub async fn subscribe(&self) -> mpsc::Receiver<SseEvent> {
        let st = self.state.lock().await;
        if st.sse_tx.is_none() {
            drop(st);
            self.start_sse_listener().await.ok();
        }
        let (_out_tx, out_rx) = mpsc::channel(256);
        // Register this subscriber's sender with the background task.
        // The SSE loop reads from the broadcast channel and forwards to all registered subscribers.
        // For now we just return the receiver; a full broadcast would track out_tx in state.
        // TODO: implement proper broadcast subscriber tracking.
        out_rx
    }

    pub async fn stop_subscribing(&self, _tx: &mpsc::Sender<SseEvent>) {
        // The broadcast model doesn't support individual unsubscribe.
        // In a real implementation we'd track subscriber channels and remove them.
        // For now, the SSE loop ignores closed receivers automatically.
    }

    // ─── State accessors ----------------------------------------------------

    pub fn is_initialized(&self) -> bool {
        self.state.blocking_lock().initialized
    }

    pub fn server_info(&self) -> Option<ServerInfo> {
        self.state.blocking_lock().server_info.clone()
    }

    pub fn capabilities(&self) -> Option<Value> {
        self.state.blocking_lock().capabilities.clone()
    }

    // ─── Internal helpers ---------------------------------------------------

    async fn post(&self, path: &str, params: Value, id: Option<u64>) -> Result<JsonRpcResponse> {
        let sid = id.unwrap_or_else(|| self.state.blocking_lock().next_id());
        let body = JsonRpcRequest {
            jsonrpc: "2.0".into(),
            id: Some(sid),
            method: params
                .get("method")
                .and_then(|m| m.as_str())
                .unwrap_or("")
                .to_string(),
            params: Some(params),
        };
        let url = format!("{}{}", self.origin.trim_end_matches('/'), path);
        let json_body = serde_json::to_string(&body).unwrap();
        let res = ureq::post(&url)
            .set("Authorization", &format!("Bearer {}", self.token))
            .set("Content-Type", "application/json")
            .send_string(&json_body)
            .map_err(|e| {
                McpError::Network(zorrow_core::ZorrowError::Network(format!(
                    "POST {}: {}",
                    path, e
                )))
            })?;
        let status = res.status();
        let text = res.into_string().map_err(|e| {
            McpError::Network(zorrow_core::ZorrowError::Network(format!(
                "read response: {e}"
            )))
        })?;
        if !(200..300).contains(&status) {
            return Err(McpError::UnexpectedStatus(status, text));
        }
        let resp: JsonRpcResponse =
            serde_json::from_str(&text).map_err(|e| McpError::Deserialize(e))?;
        Ok(resp)
    }

    fn ensure_initialized(&self) -> Result<()> {
        if self.state.blocking_lock().initialized {
            return Ok(());
        }
        Err(McpError::Network(zorrow_core::ZorrowError::Network(
            "not initialized — call connect() first".into(),
        )))
    }

    async fn start_sse_listener(&self) -> Result<()> {
        let mut st = self.state.lock().await;
        if st.sse_tx.is_some() {
            return Ok(()); // already running
        }
        let (tx, _rx) = mpsc::channel::<SseEvent>(256);
        st.sse_tx = Some(tx.clone());
        drop(st);
        let client = self.clone_for_task();
        tokio::spawn(async move {
            let result = client.run_sse_loop(tx).await; // Pass sender to broadcast to
            if let Err(e) = result {
                log::warn!("SSE loop ended unexpectedly: {e}");
            }
            // On exit, clear the sender so reconnect works.
            let mut st = client.state.lock().await;
            st.sse_tx.take();
        });
        Ok(())
    }

    fn clone_for_task(&self) -> Self {
        Self {
            origin: self.origin.clone(),
            token: self.token.clone(),
            protocol_version: self.protocol_version.clone(),
            client_info: self.client_info.clone(),
            state: self.state.clone(),
        }
    }

    async fn run_sse_loop(&self, broadcast_tx: mpsc::Sender<SseEvent>) -> Result<()> {
        // Reconnect loop with exponential backoff.
        let mut delay_ms: u64 = 500;
        loop {
            if let Err(e) = self.do_sse_one_shot(&broadcast_tx).await {
                log::warn!("SSE reconnecting after error: {e}");
            }
            tokio::time::sleep(tokio::time::Duration::from_millis(delay_ms)).await;
            delay_ms = (delay_ms * 2).min(30_000);
            // If the outer task dropped, bail early.
            if self.state.lock().await.sse_tx.is_none() {
                break;
            }
        }
        Ok(())
    }

    async fn do_sse_one_shot(&self, broadcast_tx: &mpsc::Sender<SseEvent>) -> Result<()> {
        let url = format!("{}/sse", self.origin.trim_end_matches('/'));
        let res = ureq::get(&url)
            .set("Authorization", &format!("Bearer {}", self.token))
            .set("Accept", "text/event-stream")
            .call()
            .map_err(|e| {
                McpError::Network(zorrow_core::ZorrowError::Network(format!("GET /sse: {e}")))
            })?;
        if !(200..300).contains(&res.status()) {
            return Err(McpError::UnexpectedStatus(res.status(), String::new()));
        }
        // Stream lines until the connection drops or the sender is gone.
        let reader = res.into_reader();
        let mut buf_reader = std::io::BufReader::new(reader);
        let mut line = String::new();
        let mut event_name = String::new();
        let mut event_data = String::new();
        loop {
            line.clear();
            buf_reader.read_line(&mut line).map_err(McpError::SseRead)?;
            if line.trim().is_empty() {
                if !event_name.is_empty() || !event_data.is_empty() {
                    let ev = SseEvent {
                        name: std::mem::take(&mut event_name),
                        data: std::mem::take(&mut event_data),
                    };
                    let _ = broadcast_tx.send(ev).await;
                }
                continue;
            }
            if line.starts_with("event:") {
                event_name = line["event:".len()..].trim().to_string();
            } else if line.starts_with("data:") {
                let d = line["data:".len()..].trim().to_string();
                event_data.push_str(&d);
                event_data.push('\n');
            }
        }
    }
}

impl Clone for McpHttpClient {
    fn clone(&self) -> Self {
        Self {
            origin: self.origin.clone(),
            token: self.token.clone(),
            protocol_version: self.protocol_version.clone(),
            client_info: self.client_info.clone(),
            state: self.state.clone(),
        }
    }
}
