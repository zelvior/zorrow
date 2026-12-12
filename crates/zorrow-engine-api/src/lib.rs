//! The Zorrow Engine Adapter API.
//!
//! This crate is the boundary contract between Zorrow and browser engines
//! (spec §10). Every backend — the text/HTTP backend shipping today, a CDP
//! adapter, an OS-webview adapter, and eventually Zorrow's own rendering
//! engine — implements [`EngineAdapter`] and reports its real capabilities
//! through [`EngineCapabilities`].
//!
//! Contract rules:
//!
//! 1. **Honest capability reporting.** A backend that cannot do something
//!    reports `Support::None` / `false` / omits the observation mode. Zorrow
//!    never infers capability from presence.
//! 2. **Unsupported over silent degradation.** Unsupported requests return
//!    `ZorrowError::Unsupported` or an `Unsupported` action result — the
//!    caller always knows what actually happened.
//! 3. **The trait is the engine boundary.** GUI, automation, and agent
//!    layers depend only on this crate, never on a concrete backend.
//!
//! Threading: v0 adapters are single-threaded by design (the runtime is
//! deliberately lean). `Send`/process isolation returns in the session
//! runtime phase.
//!
//! SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};
use zorrow_core::{ZResult, ZorrowError};
use zorrow_protocol::{Action, ActionResult, ChallengeInfo, Observation, ObservationMode, Support};

/// Identifier of an open page within one backend instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PageId(pub u64);

/// What a backend can actually do. Serialized so agents, SDKs, and the CLI
/// can render identical capability matrices.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineCapabilities {
    pub backend_id: String,
    pub backend_version: String,
    pub javascript: Support,
    pub css: Support,
    /// Visual layout (box model, flow) — distinct from CSS parsing.
    pub layout: Support,
    pub rendering: Support,
    /// Cookies, localStorage, and friends.
    pub storage: Support,
    pub network: Support,
    pub screenshots: bool,
    pub downloads: bool,
    pub js_evaluation: bool,
    pub form_interaction: bool,
    /// Observation modes this backend can serve.
    pub observation_modes: Vec<ObservationMode>,
    /// Explicit caveats. Rendered verbatim in capability reports; never
    /// trimmed for marketing.
    pub notes: Vec<String>,
}

impl EngineCapabilities {
    /// Whether the backend serves a given observation mode.
    pub fn supports_mode(&self, mode: ObservationMode) -> bool {
        self.observation_modes.contains(&mode)
    }

    /// Multi-line human-readable capability summary.
    pub fn summary(&self) -> String {
        let modes = self
            .observation_modes
            .iter()
            .map(|m| m.name())
            .collect::<Vec<_>>()
            .join(", ");
        let mut out = String::new();
        out.push_str(&format!(
            "backend {} v{}\n",
            self.backend_id, self.backend_version
        ));
        out.push_str(&format!(
            "  javascript: {:?} | css: {:?} | layout: {:?} | rendering: {:?}\n",
            self.javascript, self.css, self.layout, self.rendering
        ));
        out.push_str(&format!(
            "  storage: {:?} | network: {:?}\n",
            self.storage, self.network
        ));
        out.push_str(&format!(
            "  screenshots: {} | downloads: {} | js-eval: {} | forms: {}\n",
            self.screenshots, self.downloads, self.js_evaluation, self.form_interaction
        ));
        out.push_str(&format!("  observation modes: {modes}\n"));
        if !self.notes.is_empty() {
            out.push_str("  notes:\n");
            for note in &self.notes {
                out.push_str(&format!("    - {note}\n"));
            }
        }
        out
    }
}

/// What happened during one navigation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NavigationOutcome {
    /// The requested URL.
    pub url: String,
    /// Final URL after redirects, when the backend knows it.
    pub final_url: Option<String>,
    pub status: Option<u16>,
    pub redirected: bool,
    pub bytes_received: usize,
    pub content_type: Option<String>,
    /// A detected anti-bot / CAPTCHA challenge on this load, when one fired.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub challenge: Option<ChallengeInfo>,
    /// Set when a challenge means a human must act (Zorrow never solves
    /// CAPTCHAs itself; it hands off).
    #[serde(default)]
    pub human_required: bool,
}

/// Parameters for one observation request. Every budget is explicit:
/// agents pay bytes, nodes, and depth deliberately.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotRequest {
    pub mode: ObservationMode,
    /// Byte budget for the observation payload (text/preview fields).
    pub max_bytes: usize,
    /// Node budget for outline-style observations.
    pub max_nodes: usize,
    /// Depth cap for outline-style observations.
    pub max_depth: Option<u8>,
}

impl Default for SnapshotRequest {
    fn default() -> Self {
        Self {
            mode: ObservationMode::Semantic,
            max_bytes: 256 * 1024,
            max_nodes: 2_000,
            max_depth: Some(12),
        }
    }
}

/// The engine boundary. See crate docs for the contract rules.
pub trait EngineAdapter {
    /// Stable backend identifier (used in errors and capability reports).
    fn id(&self) -> &str;

    /// This backend's real capabilities.
    fn capabilities(&self) -> &EngineCapabilities;

    /// Open a new page and navigate it to `url`.
    fn open_page(&mut self, url: &str) -> ZResult<PageId>;

    /// Navigate an already-open page to `url`. Document revisions
    /// increment per navigation; element references from older revisions
    /// must be treated as invalid.
    fn navigate(&mut self, page: PageId, url: &str) -> ZResult<NavigationOutcome>;

    /// Current URL of a page.
    fn current_url(&self, page: PageId) -> ZResult<String>;

    /// Produce an observation of a page. Unsupported modes return
    /// [`ZorrowError::Unsupported`] — never degraded output.
    fn observe(&mut self, page: PageId, request: &SnapshotRequest) -> ZResult<Observation>;

    /// Close a page and release its resources.
    fn close_page(&mut self, page: PageId) -> ZResult<()>;

    /// Execute an action against a page. The default implementation
    /// honestly reports every action as unsupported.
    fn execute(&mut self, _page: PageId, action: &Action) -> ZResult<ActionResult> {
        Ok(ActionResult::unsupported(action, self.id()))
    }
}

/// Helper for backends: reject an observation mode they cannot serve.
pub fn unsupported_mode(backend: &str, mode: ObservationMode) -> ZorrowError {
    ZorrowError::Unsupported {
        backend: backend.to_string(),
        feature: format!("observation mode '{}'", mode.name()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_request_defaults_are_sane() {
        let req = SnapshotRequest::default();
        assert_eq!(req.mode, ObservationMode::Semantic);
        assert!(req.max_bytes > 0);
        assert!(req.max_nodes > 0);
    }

    #[test]
    fn capabilities_summary_mentions_everything() {
        let caps = EngineCapabilities {
            backend_id: "test".into(),
            backend_version: "0.1.0".into(),
            javascript: Support::None,
            css: Support::None,
            layout: Support::None,
            rendering: Support::None,
            storage: Support::None,
            network: Support::Full,
            screenshots: false,
            downloads: false,
            js_evaluation: false,
            form_interaction: false,
            observation_modes: vec![ObservationMode::Text],
            notes: vec!["test note".into()],
        };
        let summary = caps.summary();
        assert!(summary.contains("backend test v0.1.0"));
        assert!(summary.contains("test note"));
        assert!(summary.contains("text"));
        assert!(caps.supports_mode(ObservationMode::Text));
        assert!(!caps.supports_mode(ObservationMode::Visual));
    }
}
