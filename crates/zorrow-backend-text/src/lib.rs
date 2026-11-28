//! Zorrow's first engine backend: **text**.
//!
//! Fetches over HTTP(S), parses with the HTML5 tree builder, and produces
//! semantic / DOM / text observations — with **no JavaScript execution, no
//! CSS, no layout, no rendering**. It reports exactly that via
//! [`EngineCapabilities`].
//!
//! This backend is not a toy: for static pages (docs, APIs, search results,
//! articles) it delivers the full agent observation pipeline at a tiny
//! resource cost, and it establishes the adapter contract that richer
//! backends (CDP, webview, native) will implement incrementally.
//!
//! SPDX-License-Identifier: GPL-3.0-or-later

pub mod fetch;
pub mod observe;

pub use fetch::TextBackend;

use zorrow_core::{RuntimeConfig, ZResult};
use zorrow_engine_api::EngineAdapter;

/// Create the default backend for this build with default configuration.
pub fn create_default_backend() -> ZResult<Box<dyn EngineAdapter>> {
    Ok(Box::new(TextBackend::new(RuntimeConfig::default())?))
}
