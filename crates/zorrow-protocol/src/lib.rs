//! Zorrow agent protocol — the data contract between the browser runtime
//! and AI agents, CLIs, SDKs, and MCP clients.
//!
//! Design rules for this crate:
//!
//! 1. **Compact by default.** Observations are measured in bytes, not
//!    megabytes. `None` and empty fields are omitted from JSON. Agents
//!    should not receive full HTML documents when a structured observation
//!    suffices.
//! 2. **Honest capability.** All six observation modes from the spec exist
//!    as protocol types, but backends report which ones they actually
//!    support; unsupported requests fail with `Unsupported`, never with
//!    silent degraded output.
//! 3. **Stable refs within a revision.** Element references (`h1`, `l3`,
//!    `f2n4`, `e17`) are stable inside one document revision and are
//!    invalidated by navigation or relevant DOM mutation.
//!
//! SPDX-License-Identifier: GPL-3.0-or-later

pub mod action;
pub mod jsonrpc;
pub mod observation;

pub use action::{Action, ActionResult, Verification};
pub use jsonrpc::{JsonRpcError, JsonRpcRequest, JsonRpcResponse, JsonRpcVersion};
pub use observation::{
    A11yNode, AccessibilityObservation, ChallengeInfo, CleanObservation, ControlRef, DiffKind,
    DiffLine, DiffObservation, DomNode, DomOutline, ElementRef, FieldRef, FormRef, HeadingRef,
    ImageRef, LinkRef, NetworkObservation, Observation, ObservationMode, ResourceSummary,
    SemanticSnapshot, SnapshotStats, Support, TextObservation,
};
