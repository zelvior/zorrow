//! Minimal JSON-RPC 2.0 server over stdio.
//!
//! Reads one JSON-RPC request per line from stdin, dispatches it to the
//! engine adapter, and writes one JSON-RPC response per line to stdout.
//!
//! Supported methods (v0):
//! - `page.open`      {url} → PageId
//! - `page.observe`   {page, mode, max_bytes?, max_nodes?, max_depth?} → Observation
//! - `page.close`     {page} → null
//! - `page.currentUrl` {page} → String (alias: `page.current_url`)
//! - `page.navigate`  {page, url} → NavigationOutcome
//! - `page.execute`   {page, action} → ActionResult
//!
//! SPDX-License-Identifier: GPL-3.0-or-later

use serde_json::{json, Value};
use zorrow_core::{ZResult, ZorrowError};
use zorrow_engine_api::{EngineAdapter, SnapshotRequest};
use zorrow_protocol::{JsonRpcError, JsonRpcRequest, JsonRpcResponse, JsonRpcVersion};

pub fn handle_request<B: EngineAdapter>(
    backend: &mut B,
    request: &JsonRpcRequest,
) -> ZResult<JsonRpcResponse> {
    let id = request.id.clone();
    let result = dispatch(backend, &request.method, request.params.as_ref());
    Ok(match result {
        Ok(value) => JsonRpcResponse {
            jsonrpc: JsonRpcVersion,
            id,
            result: Some(value),
            error: None,
        },
        Err(err) => JsonRpcResponse {
            jsonrpc: JsonRpcVersion,
            id,
            result: None,
            error: Some(err_to_json(err)),
        },
    })
}

fn dispatch<B: EngineAdapter>(
    backend: &mut B,
    method: &str,
    params: Option<&Value>,
) -> ZResult<Value> {
    match method {
        "page.open" => {
            let url = params_require(params, "url")?
                .as_str()
                .ok_or_else(|| ZorrowError::Config("url must be a string".into()))?
                .to_string();
            let page = backend.open_page(&url)?;
            Ok(json!(page.0))
        }
        "page.observe" => {
            let page = params_require(params, "page")?
                .as_u64()
                .ok_or_else(|| ZorrowError::Config("page must be an integer".into()))?;
            let mode_str = params_require(params, "mode")?
                .as_str()
                .ok_or_else(|| ZorrowError::Config("mode must be a string".into()))?;
            let mode = parse_mode(mode_str)?;
            let max_bytes = params_get(params, "max_bytes")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize);
            let max_nodes = params_get(params, "max_nodes")
                .and_then(|v| v.as_u64())
                .map(|v| v as usize);
            let max_depth = params_get(params, "max_depth")
                .and_then(|v| v.as_u64())
                .map(|v| v as u8);
            let defaults = SnapshotRequest::default();
            let request = SnapshotRequest {
                mode,
                max_bytes: max_bytes.unwrap_or(defaults.max_bytes),
                max_nodes: max_nodes.unwrap_or(defaults.max_nodes),
                max_depth: max_depth.or(defaults.max_depth),
            };
            let observation = backend.observe(zorrow_engine_api::PageId(page), &request)?;
            Ok(serde_json::to_value(observation)
                .map_err(|e| ZorrowError::Config(format!("serialize: {e}")))?)
        }
        "page.close" => {
            let page = params_require(params, "page")?
                .as_u64()
                .ok_or_else(|| ZorrowError::Config("page must be an integer".into()))?;
            backend.close_page(zorrow_engine_api::PageId(page))?;
            Ok(Value::Null)
        }
        "page.currentUrl" | "page.current_url" => {
            let page = params_require(params, "page")?
                .as_u64()
                .ok_or_else(|| ZorrowError::Config("page must be an integer".into()))?;
            let url = backend.current_url(zorrow_engine_api::PageId(page))?;
            Ok(json!(url))
        }
        "page.navigate" => {
            let page = params_require(params, "page")?
                .as_u64()
                .ok_or_else(|| ZorrowError::Config("page must be an integer".into()))?;
            let url = params_require(params, "url")?
                .as_str()
                .ok_or_else(|| ZorrowError::Config("url must be a string".into()))?
                .to_string();
            let outcome = backend.navigate(zorrow_engine_api::PageId(page), &url)?;
            Ok(serde_json::to_value(outcome)
                .map_err(|e| ZorrowError::Config(format!("serialize: {e}")))?)
        }
        "page.execute" => {
            let page = params_require(params, "page")?
                .as_u64()
                .ok_or_else(|| ZorrowError::Config("page must be an integer".into()))?;
            let action = params_require(params, "action")?;
            let action: zorrow_protocol::Action = serde_json::from_value(action.clone())
                .map_err(|e| ZorrowError::Config(format!("invalid action: {e}")))?;
            let result = backend.execute(zorrow_engine_api::PageId(page), &action)?;
            Ok(serde_json::to_value(result)
                .map_err(|e| ZorrowError::Config(format!("serialize: {e}")))?)
        }
        _ => Err(ZorrowError::Config(format!("method not found: {method}"))),
    }
}

fn params_require<'a>(params: Option<&'a Value>, key: &str) -> ZResult<&'a Value> {
    params
        .and_then(|p| p.get(key))
        .ok_or_else(|| ZorrowError::Config(format!("missing param: {key}")))
}

fn params_get<'a>(params: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    params.and_then(|p| p.get(key))
}

fn parse_mode(s: &str) -> ZResult<zorrow_protocol::ObservationMode> {
    use zorrow_protocol::ObservationMode;
    Ok(match s {
        "semantic" => ObservationMode::Semantic,
        "dom" => ObservationMode::Dom,
        "text" => ObservationMode::Text,
        "accessibility" => ObservationMode::Accessibility,
        "network" => ObservationMode::Network,
        "diff" => ObservationMode::Diff,
        "clean" => ObservationMode::Clean,
        other => return Err(ZorrowError::Config(format!("unknown mode: {other}"))),
    })
}

fn err_to_json(err: ZorrowError) -> JsonRpcError {
    let code = match err {
        ZorrowError::Unsupported { .. } => zorrow_protocol::jsonrpc::codes::UNSUPPORTED_BY_BACKEND,
        ZorrowError::BudgetExceeded(_) => zorrow_protocol::jsonrpc::codes::BUDGET_EXCEEDED,
        ZorrowError::Config(_) => zorrow_protocol::jsonrpc::codes::INVALID_PARAMS,
        _ => zorrow_protocol::jsonrpc::codes::INTERNAL_ERROR,
    };
    JsonRpcError {
        code,
        message: err.to_string(),
        data: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zorrow_backend_text::TextBackend;
    use zorrow_core::RuntimeConfig;
    use zorrow_engine_api::{EngineAdapter, SnapshotRequest};
    use zorrow_protocol::ObservationMode;

    #[test]
    fn unknown_method_returns_error() {
        let mut backend = TextBackend::new(RuntimeConfig::default()).expect("backend");
        let req = JsonRpcRequest {
            jsonrpc: JsonRpcVersion,
            id: Some(serde_json::json!(1)),
            method: "nope".into(),
            params: None,
        };
        let resp = handle_request(&mut backend, &req).expect("handle");
        assert!(resp.error.is_some());
        assert_eq!(resp.id, Some(serde_json::json!(1)));
    }

    #[test]
    fn navigate_action_via_execute_succeeds() {
        let mut backend = TextBackend::new(RuntimeConfig::default()).expect("backend");
        let page = backend.open_page("https://example.com").unwrap();
        // Populate prev_snapshot so link-clicks have a ref map to resolve against.
        backend
            .observe(
                page,
                &SnapshotRequest {
                    mode: ObservationMode::Semantic,
                    ..Default::default()
                },
            )
            .unwrap();
        let req = JsonRpcRequest {
            jsonrpc: JsonRpcVersion,
            id: Some(serde_json::json!(2)),
            method: "page.execute".into(),
            params: Some(serde_json::json!({
                "page": page.0,
                "action": { "kind": "navigate", "url": "https://example.com" }
            })),
        };
        let resp = handle_request(&mut backend, &req).expect("handle");
        assert!(resp.result.as_ref().unwrap()["ok"].as_bool().unwrap());
        assert_eq!(
            resp.result.as_ref().unwrap()["verification"]
                .as_str()
                .unwrap(),
            "verified"
        );
    }

    #[test]
    fn click_unsupported_before_open_or_observe() {
        let mut backend = TextBackend::new(RuntimeConfig::default()).expect("backend");
        let req = JsonRpcRequest {
            jsonrpc: JsonRpcVersion,
            id: Some(serde_json::json!(3)),
            method: "page.execute".into(),
            params: Some(serde_json::json!({
                "page": 99,
                "action": { "kind": "click", "ref_id": "l1" }
            })),
        };
        let resp = handle_request(&mut backend, &req).expect("handle");
        // Page doesn't exist yet → config error, not an action failure.
        assert!(resp.error.is_some());
    }
}
