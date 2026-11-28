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

/// Any observation payload. The serde tag doubles as the mode marker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum Observation {
    Semantic(SemanticSnapshot),
    Dom(DomOutline),
    Text(TextObservation),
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
        ];
        for m in modes {
            let json = serde_json::to_string(&m).expect("serialize");
            assert!(!json.is_empty());
        }
    }
}
