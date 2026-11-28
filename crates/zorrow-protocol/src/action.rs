//! Action types: everything an agent can *do* to a page, plus the
//! structured, verification-aware result each action returns.

use serde::{Deserialize, Serialize};

/// Every action Zorrow's spec requires. Backends implement the subset they
/// support; the engine trait defaults to an honest `Unsupported` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    Click { ref_id: String },
    DoubleClick { ref_id: String },
    RightClick { ref_id: String },
    Type { ref_id: String, text: String },
    Fill { ref_id: String, text: String },
    Clear { ref_id: String },
    Select { ref_id: String, value: String },
    Hover { ref_id: String },
    Scroll { by_pixels: i32 },
    PressKey { key: String },
    Submit { ref_id: String },
    UploadFile { ref_id: String, path: String },
    Navigate { url: String },
    Screenshot { full_page: bool },
    EvaluateJs { expression: String },
}

impl Action {
    /// Machine-stable action name, used in capability reporting and errors.
    pub fn kind(&self) -> &'static str {
        match self {
            Action::Click { .. } => "click",
            Action::DoubleClick { .. } => "double_click",
            Action::RightClick { .. } => "right_click",
            Action::Type { .. } => "type",
            Action::Fill { .. } => "fill",
            Action::Clear { .. } => "clear",
            Action::Select { .. } => "select",
            Action::Hover { .. } => "hover",
            Action::Scroll { .. } => "scroll",
            Action::PressKey { .. } => "press_key",
            Action::Submit { .. } => "submit",
            Action::UploadFile { .. } => "upload_file",
            Action::Navigate { .. } => "navigate",
            Action::Screenshot { .. } => "screenshot",
            Action::EvaluateJs { .. } => "evaluate_js",
        }
    }
}

/// Verification status attached to every action result. Zorrow never
/// reports "done" without evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verification {
    /// Action was dispatched (no stronger claim).
    Performed,
    /// Effect was observed in the page after the action.
    Verified,
    /// Backend cannot perform this action.
    Unsupported,
    /// Backend attempted the action and it failed.
    Failed,
}

/// Structured result of one action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionResult {
    pub ok: bool,
    pub verification: Verification,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ref_id: Option<String>,
}

impl ActionResult {
    pub fn unsupported(action: &Action, backend: &str) -> Self {
        Self {
            ok: false,
            verification: Verification::Unsupported,
            detail: Some(format!(
                "action '{}' unsupported by backend '{backend}'",
                action.kind()
            )),
            ref_id: action.ref_id().map(str::to_string),
        }
    }
}

impl Action {
    /// The element reference this action targets, when any.
    pub fn ref_id(&self) -> Option<&str> {
        match self {
            Action::Click { ref_id }
            | Action::DoubleClick { ref_id }
            | Action::RightClick { ref_id }
            | Action::Type { ref_id, .. }
            | Action::Fill { ref_id, .. }
            | Action::Clear { ref_id }
            | Action::Select { ref_id, .. }
            | Action::Hover { ref_id }
            | Action::Submit { ref_id }
            | Action::UploadFile { ref_id, .. } => Some(ref_id),
            Action::Scroll { .. }
            | Action::PressKey { .. }
            | Action::Navigate { .. }
            | Action::Screenshot { .. }
            | Action::EvaluateJs { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_kinds_are_stable() {
        let a = Action::Click {
            ref_id: "b1".into(),
        };
        assert_eq!(a.kind(), "click");
        assert_eq!(a.ref_id(), Some("b1"));
    }

    #[test]
    fn unsupported_result_mentions_backend_and_action() {
        let a = Action::Screenshot { full_page: false };
        let r = ActionResult::unsupported(&a, "text");
        assert!(!r.ok);
        assert_eq!(r.verification, Verification::Unsupported);
        assert!(r.detail.as_deref().unwrap().contains("text"));
    }
}
