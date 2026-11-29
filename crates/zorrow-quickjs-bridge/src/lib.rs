//! Zorrow JS Bridge — the trait surface for embedding a JavaScript engine.
//!
//! Backends use this interface to evaluate scripts and access the DOM when
//! running headless (CDP, webview). The production path fills it with
//! [QuickJS-NG](https://github.com/nickthecook/quickjs-ng) bindings for
//! legacy i386 / Win7 targets; CDP and WebView implementations route
//! directly through their transport instead of using this crate.
//!
//! SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use zorrow_core::{ZResult, ZorrowError};

/// Synchronous JS engine handle. The bridge expects `&mut self` because
/// script execution may mutate DOM state between calls.
pub trait JsBridge: Send + Sync {
    /// Evaluate `expr` in the current context and return the result as JSON.
    fn evaluate(&mut self, expr: &str) -> ZResult<serde_json::Value>;

    /// Set a global variable name → JSON value visible to subsequent evals.
    fn set_global(&mut self, name: &str, value: serde_json::Value) -> ZResult<()>;

    /// Get the current document URL.
    fn url(&self) -> String;
}

/// Stub implementation for crates that don't link a JS engine yet.
/// Returns an error with an actionable message.
#[derive(Default)]
pub struct NoopBridge(Arc<std::sync::Mutex<Option<String>>>);

impl NoopBridge {
    pub fn new() -> Self {
        Self(Arc::new(std::sync::Mutex::new(None)))
    }
}

impl JsBridge for NoopBridge {
    fn evaluate(&mut self, _expr: &str) -> ZResult<serde_json::Value> {
        Err(ZorrowError::Unsupported {
            backend: "quickjs-stub".to_string(),
            feature: "javascript execution not available — no engine linked".to_string(),
        })
    }

    fn set_global(&mut self, _name: &str, _value: serde_json::Value) -> ZResult<()> {
        Ok(())
    }

    fn url(&self) -> String {
        self.0.lock().unwrap().clone().unwrap_or_default()
    }
}

/// Helper to create a `Box<dyn JsBridge>` with the chosen backend type.
pub fn make_bridge(kind: BridgeKind) -> Box<dyn JsBridge> {
    match kind {
        BridgeKind::None => Box::new(NoopBridge::new()),
        // Future: BridgeKind::QuickJsNg => Box::new(QuickJsBackend::new()),
    }
}

/// Which JS bridge variant to instantiate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeKind {
    /// No JS engine linked (default, safe for static/legacy paths).
    None,
    // Future variants go here; kept sealed so we extend without breaking callers.
}
