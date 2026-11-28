//! Minimal JSON-RPC 2.0 envelope types.
//!
//! These define the wire format for the future JSON-RPC server (Phase 4).
//! Keeping the envelope in the protocol crate means the TypeScript and
//! Python SDKs can be validated against the exact same contract.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// JSON-RPC protocol version marker; always serializes as `"2.0"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct JsonRpcVersion;

impl Serialize for JsonRpcVersion {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str("2.0")
    }
}

impl<'de> Deserialize<'de> for JsonRpcVersion {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        if s == "2.0" {
            Ok(JsonRpcVersion)
        } else {
            Err(serde::de::Error::custom("expected JSON-RPC \"2.0\""))
        }
    }
}

/// A JSON-RPC request (notification when `id` is absent).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcRequest {
    pub jsonrpc: JsonRpcVersion,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<Value>,
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<Value>,
}

/// A JSON-RPC error object.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcError {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
}

/// Reserved and Zorrow-specific JSON-RPC error codes.
pub mod codes {
    pub const PARSE_ERROR: i32 = -32700;
    pub const INVALID_REQUEST: i32 = -32600;
    pub const METHOD_NOT_FOUND: i32 = -32601;
    pub const INVALID_PARAMS: i32 = -32602;
    pub const INTERNAL_ERROR: i32 = -32603;
    /// Zorrow-specific: the requested operation is unsupported by the
    /// selected engine backend.
    pub const UNSUPPORTED_BY_BACKEND: i32 = -32002;
    /// Zorrow-specific: a resource budget was exceeded.
    pub const BUDGET_EXCEEDED: i32 = -32003;
}

/// A JSON-RPC response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: JsonRpcVersion,
    pub id: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcError>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_round_trip() {
        let req = JsonRpcRequest {
            jsonrpc: JsonRpcVersion,
            id: Some(serde_json::json!(7)),
            method: "page.observe".into(),
            params: Some(serde_json::json!({"mode": "semantic"})),
        };
        let json = serde_json::to_string(&req).expect("serialize");
        assert!(json.contains("\"jsonrpc\":\"2.0\""));
        let back: JsonRpcRequest = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back.method, "page.observe");
    }

    #[test]
    fn wrong_version_is_rejected() {
        let err = serde_json::from_str::<JsonRpcRequest>(
            r#"{"jsonrpc":"1.0","id":1,"method":"x"}"#,
        );
        assert!(err.is_err());
    }
}
