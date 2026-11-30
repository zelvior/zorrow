//! QuickJS-NG engine backend, enabled by the `quickjs` feature.
//!
//! Uses rquickjs's safe `json_parse`/`json_stringify` round-trip instead of
//! hand-building JS values: the whole bridge stays free of `unsafe` (the
//! workspace forbids it), and JSON-in/JSON-out matches the `JsBridge` trait
//! exactly.

use std::sync::{Arc, Mutex};

use rquickjs::{Context as JsContext, Runtime, Value};
use zorrow_core::{ZResult, ZorrowError};

use super::JsBridge;

/// QuickJS-NG backed implementation of the JS bridge.
pub struct QuickJsBridge {
    ctx: JsContext,
    url: Arc<Mutex<String>>,
}

impl QuickJsBridge {
    /// Create a new bridge with a fresh QuickJS runtime and context.
    /// Returns a plain `String` error so the caller can shape it into any
    /// `ZorrowError` variant without a cross-crate dependency on the engine.
    pub fn new() -> Result<Self, String> {
        let runtime = Runtime::new().map_err(|e| format!("quickjs runtime: {e}"))?;
        let ctx = JsContext::full(&runtime).map_err(|e| format!("quickjs context: {e}"))?;
        Ok(Self {
            ctx,
            url: Arc::new(Mutex::new(String::new())),
        })
    }
}

impl JsBridge for QuickJsBridge {
    fn evaluate(&mut self, expr: &str) -> ZResult<serde_json::Value> {
        self.ctx.with(|ctx| -> ZResult<serde_json::Value> {
            let value = ctx
                .eval(expr.to_string())
                .map_err(|e| ZorrowError::Parse(format!("js eval failed: {e}")))?;
            match ctx.json_stringify(value) {
                // JSON.stringify yields `undefined` (→ None) for a few
                // non-JSON values; report those as JSON null.
                Ok(Some(json)) => serde_json::from_str(json.as_str())
                    .map_err(|e| ZorrowError::Parse(format!("js value is not JSON: {e}"))),
                Ok(None) => Ok(serde_json::Value::Null),
                Err(e) => Err(ZorrowError::Parse(format!("js json_stringify: {e}"))),
            }
        })
    }

    fn set_global(&mut self, name: &str, value: serde_json::Value) -> ZResult<()> {
        let json = value.to_string();
        self.ctx.with(|ctx| {
            let parsed = ctx
                .json_parse(json)
                .map_err(|e| ZorrowError::Parse(format!("js json_parse: {e}")))?;
            ctx.globals()
                .set(name, parsed)
                .map_err(|e| ZorrowError::Parse(format!("js set global '{name}': {e}")))
        })
    }

    fn url(&self) -> String {
        self.url.lock().unwrap().clone()
    }
}
