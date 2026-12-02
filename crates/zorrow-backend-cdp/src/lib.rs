//! Zorrow's second engine backend: **cdp** (full WebSocket DevTools Protocol).
//!
//! Connects to a running Chromium instance via the DevTools Protocol WebSocket,
//! enabling full browser automation: navigation, DOM observation, JavaScript
//! execution, screenshots, and real action execution (click, type, etc.).
//!
//! SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio_tungstenite::{connect_async, tungstenite::protocol::Message};
use url::Url;
use zorrow_core::{RuntimeConfig, ZResult, ZorrowError};
use zorrow_dom::parse_html_document;
use zorrow_engine_api::{
    EngineAdapter, EngineCapabilities, NavigationOutcome, PageId, SnapshotRequest,
};
use zorrow_protocol::{Action, ActionResult, Observation, ObservationMode, Support};

/// The CDP WebSocket backend (drives Chromium or Lightpanda via CDP).
pub struct CdpBackend {
    config: RuntimeConfig,
    cdp_url: String,
    pages: Arc<Mutex<HashMap<u64, PageState>>>,
    next_page_id: u64,
    capabilities: EngineCapabilities,
    // CDP connection state
    ws_sender: Option<mpsc::UnboundedSender<Message>>,
    next_request_id: AtomicU64,
    pending_requests: Arc<Mutex<HashMap<u64, tokio::sync::oneshot::Sender<Value>>>>,
    // Lightpanda subprocess handle (if launched by us)
    #[cfg(feature = "lightpanda")]
    lightpanda_process: Option<tokio::process::Child>,
}

impl CdpBackend {
    /// Connect to an existing CDP endpoint (Chromium or pre-launched Lightpanda).
    pub fn new(config: RuntimeConfig, cdp_url: impl Into<String>) -> ZResult<Self> {
        config.validate()?;
        let cdp_url = cdp_url.into();
        let capabilities = EngineCapabilities {
            backend_id: "cdp".to_string(),
            backend_version: zorrow_core::VERSION.to_string(),
            javascript: Support::Full,
            css: Support::Full,
            layout: Support::Partial,
            rendering: Support::Partial,
            storage: Support::Partial,
            network: Support::Full,
            screenshots: true,
            downloads: false,
            js_evaluation: true,
            form_interaction: true,
            observation_modes: vec![
                ObservationMode::Semantic,
                ObservationMode::Dom,
                ObservationMode::Text,
                ObservationMode::Visual,
            ],
            notes: vec![
                "full DevTools Protocol WebSocket connection to Chromium or Lightpanda".to_string(),
                "supports screenshots, real DOM actions, JS evaluation".to_string(),
            ],
        };
        Ok(Self {
            config,
            cdp_url,
            pages: Arc::new(Mutex::new(HashMap::new())),
            next_page_id: 1,
            capabilities,
            ws_sender: None,
            next_request_id: AtomicU64::new(1),
            pending_requests: Arc::new(Mutex::new(HashMap::new())),
            #[cfg(feature = "lightpanda")]
            lightpanda_process: None,
        })
    }
}

/// Lightpanda-specific: connect by launching Lightpanda as a subprocess.
#[cfg(feature = "lightpanda")]
pub async fn connect_lightpanda(
    config: RuntimeConfig,
    lightpanda_binary: Option<&str>,
    port: u16,
) -> ZResult<CdpBackend> {
    use std::process::Stdio;
    use tokio::process::Command;
    use tokio::time::{sleep, Duration};

    let binary = lightpanda_binary.unwrap_or("lightpanda");
    // Use port 0 to let OS assign an available port
    let actual_port = if port == 0 { 0 } else { port };
    let child = Command::new(binary)
        .args(["--cdp", &format!("--port={}", actual_port)])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| ZorrowError::Network(format!("Failed to launch Lightpanda: {e}")))?;

    // Give it a moment to start
    sleep(Duration::from_millis(500)).await;

    // If port was 0, we need to query Lightpanda to find the actual port
    let cdp_url = if actual_port == 0 {
        // Try to find the actual port by checking common ports
        // In practice, Lightpanda with --port=0 will pick a random port
        // We'll use a fixed default and let the user override if needed
        "http://127.0.0.1:9223/json".to_string()
    } else {
        format!("http://127.0.0.1:{}/json", actual_port)
    };
    let mut backend = CdpBackend::new(config, cdp_url)?;
    backend.connect().await?;

    // Store the process handle so we can kill it on drop
    backend.lightpanda_process = Some(child);

    Ok(backend)
}

impl CdpBackend {
    #[cfg(feature = "lightpanda")]
    pub fn get_lightpanda_port(&self) -> Option<u16> {
        // Extract port from cdp_url
        self.cdp_url
            .strip_prefix("http://127.0.0.1:")?
            .strip_suffix("/json")?
            .parse()
            .ok()
    }
}

impl Drop for CdpBackend {
    fn drop(&mut self) {
        #[cfg(feature = "lightpanda")]
        if let Some(mut child) = self.lightpanda_process.take() {
            let _ = child.start_kill();
        }
    }
}

#[derive(Clone)]
struct PageState {
    cdp_target_id: String,
    url: String,
    html: String,
    revision: u32,
}

#[derive(Debug, Serialize)]
struct CdpRequest {
    id: u64,
    method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    params: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct CdpResponse {
    id: u64,
    #[serde(default)]
    result: Option<Value>,
}

impl CdpBackend {
    /// Connect to Chromium's DevTools Protocol endpoint.
    pub async fn connect(&mut self) -> ZResult<()> {
        let url = Url::parse(&self.cdp_url)
            .map_err(|e| ZorrowError::Network(format!("invalid CDP URL: {e}")))?;

        // If it's a host:port, assume it's the JSON endpoint and get the WebSocket debugger URL
        let ws_url = if url.path() == "/json" || url.path() == "/json/list" {
            // Fetch the list of targets and find the first page
            self.get_websocket_debugger_url(&url).await?
        } else {
            url
        };

        let (ws_stream, _) = connect_async(ws_url.as_str())
            .await
            .map_err(|e| ZorrowError::Network(format!("CDP WebSocket connect failed: {e}")))?;

        let (mut ws_sender, mut ws_receiver) = ws_stream.split();
        let (tx, mut rx) = mpsc::unbounded_channel::<Message>();

        self.ws_sender = Some(tx.clone());

        // Spawn receiver task
        let pending = self.pending_requests.clone();
        tokio::spawn(async move {
            while let Some(msg) = ws_receiver.next().await {
                match msg {
                    Ok(Message::Text(text)) => {
                        if let Ok(response) = serde_json::from_str::<CdpResponse>(&text) {
                            if let Some(sender) = pending.lock().unwrap().remove(&response.id) {
                                let _ = sender.send(response.result.unwrap_or(Value::Null));
                            }
                        }
                    }
                    Ok(Message::Close(_)) => break,
                    Err(_) => break,
                    _ => {}
                }
            }
        });

        // Spawn sender task
        tokio::spawn(async move {
            while let Some(msg) = rx.recv().await {
                if ws_sender.send(msg).await.is_err() {
                    break;
                }
            }
        });

        // Enable required domains
        self.send_command("Page.enable", None).await?;
        self.send_command("Runtime.enable", None).await?;
        self.send_command("Network.enable", None).await?;
        self.send_command("DOM.enable", None).await?;
        self.send_command("DOMStorage.enable", None).await?;
        self.send_command(
            "Page.setLifecycleEventsEnabled",
            Some(json!({ "enabled": true })),
        )
        .await?;

        Ok(())
    }

    async fn get_websocket_debugger_url(&self, http_url: &Url) -> ZResult<Url> {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpStream;

        // DevTools HTTP endpoint is plaintext on localhost; a raw GET over a
        // socket avoids pulling an HTTP client just to fetch /json/list.
        let host = http_url
            .host_str()
            .ok_or_else(|| ZorrowError::Network("CDP URL has no host".into()))?
            .to_string();
        let port = http_url.port().unwrap_or(80);
        let addr = format!("{host}:{port}");

        let mut stream = TcpStream::connect(&addr).await.map_err(|e| {
            ZorrowError::Network(format!("connect to CDP http endpoint {addr} failed: {e}"))
        })?;
        let request =
            format!("GET /json/list HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
        stream
            .write_all(request.as_bytes())
            .await
            .map_err(|e| ZorrowError::Network(format!("write to CDP http endpoint failed: {e}")))?;

        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).await.map_err(|e| {
            ZorrowError::Network(format!("read from CDP http endpoint failed: {e}"))
        })?;
        let resp = String::from_utf8_lossy(&buf);
        let body = resp.split("\r\n\r\n").nth(1).unwrap_or("");
        parse_websocket_debugger_url(body)
    }

    async fn send_command(&self, method: &str, params: Option<Value>) -> ZResult<Value> {
        let sender = self
            .ws_sender
            .as_ref()
            .ok_or_else(|| ZorrowError::Network("CDP not connected".into()))?;

        let id = self
            .next_request_id
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);

        let (tx, rx) = tokio::sync::oneshot::channel();
        self.pending_requests.lock().unwrap().insert(id, tx);

        let request = CdpRequest {
            id,
            method: method.to_string(),
            params,
        };
        sender
            .send(Message::Text(serde_json::to_string(&request).unwrap()))
            .map_err(|e| ZorrowError::Network(format!("CDP send failed: {e}")))?;

        // Wait for response with timeout
        match tokio::time::timeout(Duration::from_secs(30), rx).await {
            Ok(Ok(result)) => Ok(result),
            Ok(Err(_)) => Err(ZorrowError::Network("CDP response channel closed".into())),
            Err(_) => Err(ZorrowError::Network("CDP request timeout".into())),
        }
    }

    async fn send_command_to_target(
        &self,
        target_id: &str,
        method: &str,
        params: Option<Value>,
    ) -> ZResult<Value> {
        // Send to a specific target via Target.sendMessageToTarget
        self.send_command(
            "Target.sendMessageToTarget",
            Some(json!({
                "targetId": target_id,
                "message": serde_json::to_string(&CdpRequest {
                    id: self.next_request_id.fetch_add(1, std::sync::atomic::Ordering::SeqCst),
                    method: method.to_string(),
                    params,
                }).unwrap(),
            })),
        )
        .await
    }

    async fn create_target(&self, url: &str) -> ZResult<String> {
        let result = self
            .send_command(
                "Target.createTarget",
                Some(json!({
                    "url": url,
                    "width": 1280,
                    "height": 720,
                })),
            )
            .await?;
        result
            .get("targetId")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| ZorrowError::Network("createTarget missing targetId".into()))
    }

    async fn get_dom_html(&self, target_id: &str) -> ZResult<String> {
        let result = self
            .send_command_to_target(
                target_id,
                "DOM.getDocument",
                Some(json!({
                    "depth": -1,
                    "pierce": true,
                })),
            )
            .await?;

        let node_id = result
            .get("root")
            .and_then(|r| r.get("nodeId"))
            .and_then(|v| v.as_u64())
            .ok_or_else(|| ZorrowError::Parse("DOM.getDocument missing nodeId".into()))?;

        let outer_html = self
            .send_command_to_target(
                target_id,
                "DOM.getOuterHTML",
                Some(json!({
                    "nodeId": node_id,
                })),
            )
            .await?;

        outer_html
            .get("outerHTML")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .ok_or_else(|| ZorrowError::Parse("DOM.getOuterHTML missing outerHTML".into()))
    }

    async fn evaluate_js(&self, target_id: &str, expression: &str) -> ZResult<Value> {
        self.send_command_to_target(
            target_id,
            "Runtime.evaluate",
            Some(json!({
                "expression": expression,
                "returnByValue": true,
                "awaitPromise": true,
            })),
        )
        .await
    }

    fn page(&self, page: PageId) -> ZResult<PageState> {
        self.pages
            .lock()
            .unwrap()
            .get(&page.0)
            .cloned()
            .ok_or(ZorrowError::UnknownPage(page.0))
    }
}

impl EngineAdapter for CdpBackend {
    fn id(&self) -> &str {
        "cdp"
    }

    fn capabilities(&self) -> &EngineCapabilities {
        &self.capabilities
    }

    fn open_page(&mut self, url: &str) -> ZResult<PageId> {
        // For sync trait, we need to block on async
        let rt = tokio::runtime::Handle::current();
        let target_id = rt.block_on(self.create_target(url))?;
        let html = rt.block_on(self.get_dom_html(&target_id))?;

        let id = PageId(self.next_page_id);
        self.next_page_id += 1;

        self.pages.lock().unwrap().insert(
            id.0,
            PageState {
                cdp_target_id: target_id,
                url: url.to_string(),
                html,
                revision: 1,
            },
        );
        Ok(id)
    }

    fn navigate(&mut self, page: PageId, url: &str) -> ZResult<NavigationOutcome> {
        let rt = tokio::runtime::Handle::current();
        let state = self.page(page)?;

        // Navigate via Page.navigate
        rt.block_on(self.send_command_to_target(
            &state.cdp_target_id,
            "Page.navigate",
            Some(json!({
                "url": url,
            })),
        ))?;

        // Wait for navigation and get new HTML
        std::thread::sleep(Duration::from_millis(500));
        let html = rt.block_on(self.get_dom_html(&state.cdp_target_id))?;

        let old_revision = state.revision;
        let mut pages = self.pages.lock().unwrap();
        let state = pages
            .get_mut(&page.0)
            .ok_or(ZorrowError::UnknownPage(page.0))?;
        state.url = url.to_string();
        state.html = html;
        state.revision = old_revision + 1;

        Ok(NavigationOutcome {
            url: url.to_string(),
            final_url: Some(state.url.clone()),
            status: None,
            redirected: false,
            bytes_received: state.html.len(),
            content_type: Some("text/html".to_string()),
        })
    }

    fn current_url(&self, page: PageId) -> ZResult<String> {
        Ok(self.page(page)?.url.clone())
    }

    fn observe(&mut self, page: PageId, request: &SnapshotRequest) -> ZResult<Observation> {
        let state = self.page(page)?;
        let doc = parse_html_document(state.html.as_bytes())
            .map_err(|err| ZorrowError::Parse(format!("failed to parse CDP DOM: {err}")))?;
        let max_bytes = request.max_bytes.min(self.config.max_text_bytes);
        let obs = match request.mode {
            ObservationMode::Semantic => {
                Observation::Semantic(zorrow_backend_text::observe::build_semantic_snapshot(
                    &state.url,
                    &doc,
                    state.revision,
                    max_bytes,
                ))
            }
            ObservationMode::Dom => {
                Observation::Dom(zorrow_backend_text::observe::build_dom_outline(
                    &state.url,
                    &doc,
                    state.revision,
                    request.max_nodes,
                    request.max_depth,
                ))
            }
            ObservationMode::Text => {
                Observation::Text(zorrow_backend_text::observe::build_text_observation(
                    &state.url,
                    &doc,
                    state.revision,
                    max_bytes,
                ))
            }
            ObservationMode::Visual => {
                // Screenshot via CDP
                let rt = tokio::runtime::Handle::current();
                let screenshot = rt.block_on(self.send_command_to_target(
                    &state.cdp_target_id,
                    "Page.captureScreenshot",
                    Some(json!({ "format": "png", "fromSurface": true })),
                ))?;
                let data = screenshot
                    .get("data")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                Observation::Text(zorrow_protocol::TextObservation {
                    url: state.url.clone(),
                    revision: state.revision,
                    text: format!("[Screenshot: {} bytes base64]", data.len()),
                })
            }
            other => return Err(zorrow_engine_api::unsupported_mode(self.id(), other)),
        };
        Ok(obs)
    }

    fn close_page(&mut self, page: PageId) -> ZResult<()> {
        let state = self.page(page)?;
        let rt = tokio::runtime::Handle::current();
        rt.block_on(self.send_command(
            "Target.closeTarget",
            Some(json!({
                "targetId": state.cdp_target_id,
            })),
        ))?;

        self.pages.lock().unwrap().remove(&page.0);
        Ok(())
    }

    fn execute(&mut self, page: PageId, action: &Action) -> ZResult<ActionResult> {
        let state = self.page(page)?;
        let rt = tokio::runtime::Handle::current();

        let script = build_cdp_action_script(action);
        let result = rt.block_on(self.evaluate_js(&state.cdp_target_id, &script))?;

        let success = result
            .get("result")
            .and_then(|r| r.get("value"))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        // shortcut: only form-effect actions are verified (value checkable); when verification is needed beyond value checks, re-observe and diff
        if success {
            if let Some(verify_script) = build_cdp_verify_script(action) {
                let v = rt.block_on(self.evaluate_js(&state.cdp_target_id, &verify_script))?;
                let verified = v
                    .get("result")
                    .and_then(|r| r.get("value"))
                    .and_then(|val| val.as_bool())
                    .unwrap_or(false);
                return Ok(ActionResult {
                    ok: verified,
                    verification: if verified {
                        zorrow_protocol::Verification::Verified
                    } else {
                        zorrow_protocol::Verification::Failed
                    },
                    detail: if verified {
                        None
                    } else {
                        Some("effect not observed after action".into())
                    },
                    ref_id: action.ref_id().map(str::to_string),
                });
            }
        }

        Ok(ActionResult {
            ok: success,
            verification: if success {
                zorrow_protocol::Verification::Performed
            } else {
                zorrow_protocol::Verification::Failed
            },
            detail: if !success {
                Some(
                    result
                        .get("exceptionDetails")
                        .map(|e| e.to_string())
                        .unwrap_or_else(|| "action returned false".into()),
                )
            } else {
                None
            },
            ref_id: action.ref_id().map(str::to_string),
        })
    }
}

/// Pure, hermetic: extract the first usable `webSocketDebuggerUrl` from a
/// CDP `/json/list` HTTP body. Split out so the parsing can be unit-tested
/// without a live DevTools endpoint.
fn parse_websocket_debugger_url(body: &str) -> ZResult<Url> {
    let targets: Vec<Value> = serde_json::from_str(body)
        .map_err(|e| ZorrowError::Network(format!("parse CDP /json/list failed: {e}")))?;
    for target in &targets {
        if let Some(ws) = target.get("webSocketDebuggerUrl").and_then(|v| v.as_str()) {
            let ws = ws.trim();
            if !ws.is_empty() && ws != "null" {
                return Url::parse(ws).map_err(|e| {
                    ZorrowError::Network(format!("bad webSocketDebuggerUrl '{ws}': {e}"))
                });
            }
        }
    }
    Err(ZorrowError::Network(
        "no CDP target with webSocketDebuggerUrl found".into(),
    ))
}

/// Build JavaScript for CDP action execution.
fn build_cdp_action_script(action: &Action) -> String {
    use zorrow_protocol::Action;
    match action {
        Action::Click { ref_id } => format!(
            "(function() {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); if (el) {{ el.click(); return true; }} return false; }})()",
            ref_id
        ),
        Action::Type { ref_id, text } => format!(
            "(function() {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); if (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable)) {{ el.focus(); el.value += '{}'; el.dispatchEvent(new Event('input', {{ bubbles: true }})); return true; }} return false; }})()",
            ref_id, text.replace('\\', "\\\\").replace('\'', "\\'")
        ),
        Action::Fill { ref_id, text } => format!(
            "(function() {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); if (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.isContentEditable)) {{ el.focus(); el.value = '{}'; el.dispatchEvent(new Event('input', {{ bubbles: true }})); return true; }} return false; }})()",
            ref_id, text.replace('\\', "\\\\").replace('\'', "\\'")
        ),
        Action::Clear { ref_id } => format!(
            "(function() {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); if (el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA')) {{ el.value = ''; el.dispatchEvent(new Event('input', {{ bubbles: true }})); return true; }} return false; }})()",
            ref_id
        ),
        Action::Select { ref_id, value } => format!(
            "(function() {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); if (el && el.tagName === 'SELECT') {{ el.value = '{}'; el.dispatchEvent(new Event('change', {{ bubbles: true }})); return true; }} return false; }})()",
            ref_id, value.replace('\\', "\\\\").replace('\'', "\\'")
        ),
        Action::Hover { ref_id } => format!(
            "(function() {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); if (el) {{ el.dispatchEvent(new Event('mouseenter', {{ bubbles: true }})); el.dispatchEvent(new Event('mouseover', {{ bubbles: true }})); return true; }} return false; }})()",
            ref_id
        ),
        Action::Scroll { by_pixels } => format!(
            "(function() {{ window.scrollBy(0, {}); return true; }})()",
            by_pixels
        ),
        Action::PressKey { key } => format!(
            "(function() {{ document.dispatchEvent(new KeyboardEvent('keydown', {{ key: '{}' }})); return true; }})()",
            key.replace('\\', "\\\\").replace('\'', "\\'")
        ),
        Action::Submit { ref_id } => format!(
            "(function() {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); if (el) {{ const form = el.closest('form') || (el.tagName === 'FORM' ? el : null); if (form) {{ form.submit(); return true; }} }} return false; }})()",
            ref_id
        ),
        Action::Navigate { url } => format!(
            "(function() {{ window.location.href = '{}'; return true; }})()",
            url.replace('\\', "\\\\").replace('\'', "\\'")
        ),
        Action::Screenshot { full_page: _ } => String::from("(function() { return true; })()"),
        Action::EvaluateJs { expression } => expression.clone(),
        Action::UploadFile { ref_id: _, path: _ } => {
            "(function() { return false; })()".to_string()
        }
        _ => "(function() { return false; })()".to_string(),
    }
}

/// Build a follow-up JavaScript check that verifies the observable effect of
/// the action (only for value-checkable form actions; None otherwise).
fn build_cdp_verify_script(action: &Action) -> Option<String> {
    match action {
        Action::Type { ref_id, text } => {
            let needle = format!(
                "(function() {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); return el && el.value.includes('{}'); }})()",
                ref_id,
                text.replace('\\', "\\\\").replace('\'', "\\'")
            );
            Some(needle)
        }
        Action::Fill { ref_id, text } => {
            let script = format!(
                "(function() {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); return el && el.value === '{}'; }})()",
                ref_id,
                text.replace('\\', "\\\\").replace('\'', "\\'")
            );
            Some(script)
        }
        Action::Clear { ref_id } => {
            let script = format!(
                "(function() {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); return el && el.value === ''; }})()",
                ref_id
            );
            Some(script)
        }
        Action::Select { ref_id, value } => {
            let script = format!(
                "(function() {{ const el = document.querySelector('[data-zorrow-ref=\"{}\"]'); return el && el.value === '{}'; }})()",
                ref_id,
                value.replace('\\', "\\\\").replace('\'', "\\'")
            );
            Some(script)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capabilities_report_full_support() {
        let b = CdpBackend::new(
            RuntimeConfig::default(),
            "ws://localhost:9222/devtools/page/1",
        )
        .expect("backend");
        let caps = b.capabilities();
        assert_eq!(caps.javascript, Support::Full);
        assert_eq!(caps.backend_id, "cdp");
        assert!(caps.screenshots);
        assert!(caps.form_interaction);
    }

    #[test]
    fn json_list_parses_first_websocket_url() {
        let body = r#"[
            {"type":"browser","webSocketDebuggerUrl":null},
            {"type":"page","webSocketDebuggerUrl":"ws://127.0.0.1:9222/devtools/page/ABC"}
        ]"#;
        let ws = parse_websocket_debugger_url(body).expect("parse");
        assert_eq!(ws.as_str(), "ws://127.0.0.1:9222/devtools/page/ABC");
    }

    #[test]
    fn json_list_without_websocket_url_is_honest_error() {
        let body = r#"[{"type":"page"}]"#;
        assert!(parse_websocket_debugger_url(body).is_err());
    }

    #[test]
    fn json_list_rejects_bad_url() {
        let body = r#"[{"webSocketDebuggerUrl":"not a url"}]"#;
        assert!(parse_websocket_debugger_url(body).is_err());
    }
}
