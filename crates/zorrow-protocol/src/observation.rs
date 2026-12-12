//! Observation types: the compact, structured view of a page that Zorrow
//! gives to agents and humans.
//!
//! Element reference prefixes (stable within a document revision):
//! `h1..hN` headings, `l1..` links, `i1..` images, `f1..` forms,
//! `fNnM..` form fields (field M of form N), `c1..` interactive controls,
//! `e1..` DOM outline nodes.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// All observation modes in the Zorrow specification. Backends report the
/// subset they actually implement via capability reporting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ObservationMode {
    Semantic,
    Accessibility,
    Dom,
    /// Extracted plain text (bounded). Supported by the text backend.
    Text,
    Visual,
    Network,
    Diff,
    /// Deterministic, noise-reduced, deduplicated view of a page for
    /// structured extraction. Supported by the text backend.
    Clean,
}

/// Explicit support level for an engine capability. Backends must report
/// honestly; `Partial` should be explained in capability notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Support {
    None,
    Partial,
    Full,
}

/// Generic element reference used by actions (click/type/fill target refs).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElementRef {
    pub id: String,
    pub role: String,
    pub tag: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub interactive: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attrs: Option<BTreeMap<String, String>>,
}

/// Counts embedded in a semantic snapshot so agents can size the page
/// without receiving every element.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotStats {
    pub headings: usize,
    pub links: usize,
    pub images: usize,
    pub forms: usize,
    pub fields: usize,
    pub controls: usize,
    /// Byte length of the extracted text (not serialized in full).
    pub text_bytes: usize,
}

/// Document heading (`h1`–`h6`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeadingRef {
    pub id: String,
    pub level: u8,
    pub text: String,
}

/// Hyperlink with its resolved absolute href.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkRef {
    pub id: String,
    pub href: String,
    pub text: String,
}

/// Image with alternative text when present.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageRef {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub src: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alt: Option<String>,
}

/// A form field: inputs, selects, textareas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldRef {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Element kind or input type: `text`, `password`, `select`, `textarea`,
    /// `checkbox`, …
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Associated label text (label[for], wrapping label, aria-label).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// A form and its fields, in document order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormRef {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub method: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldRef>,
}

/// An interactive control (button-like element).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlRef {
    pub id: String,
    pub role: String,
    pub tag: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// Semantic observation: the primary machine-readable page view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticSnapshot {
    pub url: String,
    pub revision: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub stats: SnapshotStats,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub headings: Vec<HeadingRef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<LinkRef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<ImageRef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub forms: Vec<FormRef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub controls: Vec<ControlRef>,
    /// Bounded plain-text preview of the page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// Clean observation: a deterministic, noise-reduced view of a page for
/// structured extraction. Reuses the semantic leaf types (headings, links,
/// forms, controls), collapses duplicate links by resolved href, drops empty
/// controls, and embeds the accessibility tree for role-aware agents.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanObservation {
    pub url: String,
    pub revision: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub stats: SnapshotStats,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub headings: Vec<HeadingRef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<LinkRef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub forms: Vec<FormRef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub controls: Vec<ControlRef>,
    /// Bounded plain-text preview of the page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Accessibility tree (interactive + labeled elements, ARIA roles/states).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub a11y: Vec<A11yNode>,
    /// Always true for CleanObservation; lets agents distinguish it from SemanticSnapshot at a glance.
    pub cleaned: bool,
}

/// Plain-text observation (extracted page text).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextObservation {
    pub url: String,
    pub revision: u32,
    pub text: String,
}

/// One node of a DOM outline: flat, bounded, traversal-friendly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomNode {
    pub id: String,
    pub depth: usize,
    pub tag: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_id_attr: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// The node's own direct text (not descendants), clamped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

/// DOM outline observation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomOutline {
    pub url: String,
    pub revision: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<DomNode>,
}

/// Accessibility observation: interactive and labeled elements with their
/// ARIA roles, for agents that need a role-aware view of the page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccessibilityObservation {
    pub url: String,
    pub revision: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<A11yNode>,
}

/// One accessibility node. Forms a tree (via `children`) mirroring the
/// document structure, enriched with the ARIA name, normalized states, and
/// the full set of `aria-*` attributes an agent needs to act on a node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct A11yNode {
    pub ref_id: String,
    pub role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub interactive: bool,
    /// Normalized boolean states present on the node (e.g. "disabled",
    /// "expanded", "checked", "required"). Omitted when none apply.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub states: Option<Vec<String>>,
    /// All `aria-*` attributes on the element, for agents that need the raw
    /// ARIA signal. Omitted when the element carries none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attributes: Option<BTreeMap<String, String>>,
    /// Child accessibility nodes (document order). Empty when a leaf.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<A11yNode>,
}

/// Network observation: per-resource summary of what the page fetched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkObservation {
    pub url: String,
    pub revision: u32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub resources: Vec<ResourceSummary>,
    pub total_bytes: u64,
}

/// Summary of one fetched resource.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceSummary {
    pub url: String,
    pub status: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    pub bytes: u64,
}

/// Diff observation: what changed between two document revisions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffObservation {
    pub url: String,
    pub from_revision: u32,
    pub to_revision: u32,
    /// Count of semantic-category items that appeared/disappeared/changed.
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
    /// Bounded, human/agent-readable diff lines (e.g. "+ <a href=/x> …").
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<DiffLine>,
}

/// One line of a diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffKind {
    Added,
    Removed,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffLine {
    #[serde(rename = "kind")]
    pub change: DiffKind,
    pub text: String,
}

/// A detected anti-bot / CAPTCHA challenge on a page fetch. Carried up to
/// `page.navigate` / `page.open` results so an agent knows a human hand-off
/// is required (Zorrow never solves CAPTCHAs itself).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChallengeInfo {
    /// Challenge class: `status_403`, `status_429`, `status_503`, `body_marker`.
    pub kind: String,
    /// The marker substring that triggered a `body_marker` detection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marker: Option<String>,
}

/// Any observation payload. The serde tag doubles as the mode marker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum Observation {
    Semantic(SemanticSnapshot),
    Dom(DomOutline),
    Text(TextObservation),
    Accessibility(AccessibilityObservation),
    Network(NetworkObservation),
    Diff(DiffObservation),
    Clean(CleanObservation),
}

impl ObservationMode {
    /// Stable lowercase name (`"semantic"`, `"dom"`, …) used in errors,
    /// capability reports, and the JSON-RPC surface.
    pub fn name(&self) -> &'static str {
        match self {
            ObservationMode::Semantic => "semantic",
            ObservationMode::Accessibility => "accessibility",
            ObservationMode::Dom => "dom",
            ObservationMode::Text => "text",
            ObservationMode::Visual => "visual",
            ObservationMode::Network => "network",
            ObservationMode::Diff => "diff",
            ObservationMode::Clean => "clean",
        }
    }
}

impl Observation {
    /// The observation mode this payload represents.
    pub fn mode(&self) -> ObservationMode {
        match self {
            Observation::Semantic(_) => ObservationMode::Semantic,
            Observation::Dom(_) => ObservationMode::Dom,
            Observation::Text(_) => ObservationMode::Text,
            Observation::Accessibility(_) => ObservationMode::Accessibility,
            Observation::Network(_) => ObservationMode::Network,
            Observation::Diff(_) => ObservationMode::Diff,
            Observation::Clean(_) => ObservationMode::Clean,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_snapshot_is_compact() {
        let snap = SemanticSnapshot {
            url: "https://example.test/".into(),
            revision: 1,
            title: None,
            stats: SnapshotStats::default(),
            headings: vec![],
            links: vec![],
            images: vec![],
            forms: vec![],
            controls: vec![],
            text: None,
        };
        let json = serde_json::to_string(&snap).expect("serialize");
        // Omitted empty fields keep observations small — the Zorrow contract.
        let value: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
        assert!(value.get("headings").is_none(), "{json}");
        assert!(value.get("forms").is_none(), "{json}");
        assert!(value.get("text").is_none(), "{json}");
        assert!(value.get("url").is_some());
    }

    #[test]
    fn observation_round_trips_with_mode_tag() {
        let obs = Observation::Text(TextObservation {
            url: "https://example.test/".into(),
            revision: 2,
            text: "hello".into(),
        });
        let json = serde_json::to_string(&obs).expect("serialize");
        assert!(json.contains("\"mode\":\"text\""));
        let back: Observation = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, obs);
        assert_eq!(back.mode(), ObservationMode::Text);
    }

    #[test]
    fn all_spec_modes_exist() {
        // The protocol carries all six spec modes; capability reporting
        // decides which a backend actually serves.
        let modes = [
            ObservationMode::Semantic,
            ObservationMode::Accessibility,
            ObservationMode::Dom,
            ObservationMode::Visual,
            ObservationMode::Network,
            ObservationMode::Diff,
            ObservationMode::Clean,
        ];
        for m in modes {
            let json = serde_json::to_string(&m).expect("serialize");
            assert!(!json.is_empty());
        }
    }
}
