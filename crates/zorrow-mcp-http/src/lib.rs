//! Zorrow MCP-over-HTTP client — speaks the protocol exposed by **Zorrow Link** (Android).
//!
//! Two transport strategies exist; defaults target the legacy protocol (`2024-11-05`) used by
//! the companion app today:
//!
//! * **Legacy SSE**: persistent `GET /sse` stream + JSON-RPC requests on `POST /messages`.
//! * **Stateless Streamable HTTP** (`2026-07-28`): single `POST /mcp`, optional SSE push.
//!
//! All public methods use the same `McpHttpClient` type. Callers decide which mode at startup
//! via [`Builder::protocol_version`]; switching mid-session is not supported.

mod errors;
mod session;
mod wire;

pub use crate::errors::McpError;
pub use crate::session::{Builder, McpHttpClient};
pub use crate::wire::{ClientInfo, ServerInfo, SseEvent, Tool};
