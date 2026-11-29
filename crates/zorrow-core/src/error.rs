//! The Zorrow error type.
//!
//! One error type for the whole project. Variants are deliberate and small;
//! if a variant needs many fields it usually deserves its own variant.

use thiserror::Error;

/// Every fallible operation in Zorrow returns this error type.
#[derive(Debug, Error)]
pub enum ZorrowError {
    /// Network failure (DNS, TLS, transport, HTTP status).
    #[error("network error: {0}")]
    Network(String),

    /// The URL could not be parsed or used.
    #[error("invalid URL: {0}")]
    InvalidUrl(String),

    /// Content could not be parsed.
    #[error("parse error: {0}")]
    Parse(String),

    /// The current backend does not support the requested operation.
    /// Zorrow reports capability honestly instead of failing silently.
    #[error("unsupported by backend '{backend}': {feature}")]
    Unsupported { backend: String, feature: String },

    /// Bad configuration or bad arguments.
    #[error("configuration error: {0}")]
    Config(String),

    /// A resource budget (bytes, nodes, time) was exceeded.
    #[error("resource budget exceeded: {0}")]
    BudgetExceeded(String),

    /// The page id does not exist in this session.
    #[error("unknown page id: {0}")]
    UnknownPage(u64),

    /// Underlying I/O failure.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    /// JSON serialization/deserialization failure.
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Convenient result alias used across Zorrow crates.
pub type ZResult<T> = Result<T, ZorrowError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_error_formats_honestly() {
        let err = ZorrowError::Unsupported {
            backend: "text".into(),
            feature: "screenshots".into(),
        };
        assert_eq!(
            err.to_string(),
            "unsupported by backend 'text': screenshots"
        );
    }
}
