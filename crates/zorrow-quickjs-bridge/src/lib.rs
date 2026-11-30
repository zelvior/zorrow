//! Zorrow JS Bridge — the trait surface for embedding a JavaScript engine.
//!
//! Backends use this interface to evaluate scripts and access the DOM when
//! running headless (CDP, webview). The production path fills it with
//! [QuickJS-NG](https://github.com/nickthecook/quickjs-ng) bindings for
//! legacy i386 / Win7 targets; CDP and WebView implementations route
//! directly through their transport instead of using this crate.
//!
//! The real engine ([`QuickJsBridge`]) is optional behind the `quickjs`
//! feature (default-off): its vendored C engine does not compile on every
//! legacy 32-bit toolchain, so the default build stays engine-free and
//! returns `NoopBridge`.
//!
//! SPDX-License-Identifier: GPL-3.0-or-later

#[cfg(feature = "quickjs")]
mod rquickjs_backend;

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

/// Which JS bridge variant to instantiate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeKind {
    /// No JS engine linked (default, safe for static/legacy paths).
    None,
    /// QuickJS-NG engine for JavaScript execution. Requires the `quickjs`
    /// feature; without it `make_bridge` returns an error instead of
    /// pretending an engine is available.
    QuickJsNg,
}

/// Create a `Box<dyn JsBridge>` for the requested engine kind.
///
/// `BridgeKind::None` always works. `BridgeKind::QuickJsNg` returns
/// `ZorrowError::Unsupported` unless this crate was built with the
/// `quickjs` feature.
pub fn make_bridge(kind: BridgeKind) -> ZResult<Box<dyn JsBridge>> {
    match kind {
        BridgeKind::None => Ok(Box::new(NoopBridge::new())),
        BridgeKind::QuickJsNg => {
            #[cfg(feature = "quickjs")]
            {
                let bridge = rquickjs_backend::QuickJsBridge::new().map_err(|message| {
                    ZorrowError::Unsupported {
                        backend: "quickjs".to_string(),
                        feature: message,
                    }
                })?;
                Ok(Box::new(bridge))
            }
            #[cfg(not(feature = "quickjs"))]
            {
                Err(ZorrowError::Unsupported {
                    backend: "quickjs".to_string(),
                    feature: "engine not linked — build zorrow-quickjs-bridge \
with the `quickjs` cargo feature to embed QuickJS-NG"
                        .to_string(),
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noop_bridge_reports_unsupported_eval() {
        let mut bridge: Box<dyn JsBridge> = make_bridge(BridgeKind::None).unwrap();
        assert!(bridge.evaluate("1 + 1").is_err());
        bridge.set_global("x", serde_json::json!(1)).unwrap();
        assert_eq!(bridge.url(), "");
    }

    #[test]
    #[cfg(not(feature = "quickjs"))]
    fn quickjs_kind_is_honest_without_feature() {
        let bridge = make_bridge(BridgeKind::QuickJsNg);
        assert!(
            bridge.is_err(),
            "QuickJsNg must fail honestly without the `quickjs` feature"
        );
    }
}
