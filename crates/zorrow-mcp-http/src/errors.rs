//! Error types for the HTTP/SSE client.

/// All errors that can arise talking to a remote MCP server.
#[derive(Debug, thiserror::Error)]
pub enum McpError {
    #[error("network: {0}")]
    Network(#[from] zorrow_core::ZorrowError),

    #[error("sse read: {0}")]
    SseRead(#[from] std::io::Error),

    #[error("deserialize: {0}")]
    Deserialize(#[from] serde_json::Error),

    #[error("unexpected status {0}: {1}")]
    UnexpectedStatus(u16, String),

    #[error("missing required field {0} in response")]
    MissingField(&'static str),

    #[error("protocol mismatch: expected {expected}, got {actual}")]
    ProtocolMismatch { expected: String, actual: String },
}


pub type Result<T> = std::result::Result<T, McpError>;

impl From<McpError> for zorrow_core::ZorrowError {
    fn from(e: McpError) -> Self {
        use zorrow_core::ZorrowError;
        match e {
            McpError::Network(err) => err,
            other => ZorrowError::Network(format!("mcp client: {other}")),
        }
    }
}
