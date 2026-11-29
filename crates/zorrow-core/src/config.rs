//! Runtime configuration and resource budgets.
//!
//! Zorrow's philosophy is *maximum useful browser capability per megabyte of
//! RAM and per CPU cycle*. Every resource-consuming subsystem takes its
//! budgets from this struct instead of hard-coding limits, so agents and
//! users on constrained hardware can trade capability for footprint
//! explicitly.

use crate::error::{ZResult, ZorrowError};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Default user agent: identifies the product without pretending to be
/// another browser (engines that spoof user agents corrupt compatibility
/// data for everyone).
pub const DEFAULT_USER_AGENT: &str =
    "Mozilla/5.0 (compatible; Zorrow/0.1; +https://github.com/zelvior/zorrow) Zorrow-Agent-Runtime";

/// Default cookies + IndexedDB persistence directory (~/.local/share/zorrow).
pub const DEFAULT_STORAGE_PATH: &str = ".local/share/zorrow";

/// Five mebibytes: the default response body cap.
pub const DEFAULT_MAX_RESPONSE_BYTES: usize = 5 * 1024 * 1024;

/// Default cap for extracted text observations (256 KiB).
pub const DEFAULT_MAX_TEXT_BYTES: usize = 256 * 1024;

/// Default cap for nodes in a DOM outline observation.
pub const DEFAULT_MAX_DOCUMENT_NODES: usize = 20_000;

/// All resource budgets and knobs for the fetch/browser runtime.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeConfig {
    pub user_agent: String,
    /// Overall navigation timeout in seconds.
    pub timeout_secs: u64,
    /// Maximum bytes of a response body to read. Guards against
    /// unbounded downloads and memory exhaustion.
    pub max_response_bytes: usize,
    /// Maximum HTTP redirects to follow.
    pub max_redirects: u32,
    /// Allow plain-text HTTP. Disabling restricts navigation to HTTPS.
    pub allow_http: bool,
    /// Node cap for DOM outline observations.
    pub max_document_nodes: usize,
    /// Byte cap for extracted text observations.
    pub max_text_bytes: usize,
    /// Optional cookies + IndexedDB persistence directory. Default: ~/.local/share/zorrow.
    pub storage_path: Option<PathBuf>,
}

impl Default for RuntimeConfig {
    fn default() -> Self {
        Self {
            user_agent: DEFAULT_USER_AGENT.to_string(),
            timeout_secs: 30,
            max_response_bytes: DEFAULT_MAX_RESPONSE_BYTES,
            max_redirects: 10,
            allow_http: true,
            max_document_nodes: DEFAULT_MAX_DOCUMENT_NODES,
            max_text_bytes: DEFAULT_MAX_TEXT_BYTES,
            storage_path: None,
        }
    }
}

impl RuntimeConfig {
    /// Validate the configuration. Returns [`ZorrowError::Config`] with a
    /// specific message rather than failing later at use sites.
    pub fn validate(&self) -> ZResult<()> {
        if self.user_agent.trim().is_empty() {
            return Err(ZorrowError::Config("user_agent must not be empty".into()));
        }
        if self.timeout_secs == 0 {
            return Err(ZorrowError::Config("timeout_secs must be > 0".into()));
        }
        if self.max_response_bytes == 0 {
            return Err(ZorrowError::Config("max_response_bytes must be > 0".into()));
        }
        if self.max_redirects == 0 {
            return Err(ZorrowError::Config("max_redirects must be > 0".into()));
        }
        if self.max_document_nodes == 0 {
            return Err(ZorrowError::Config("max_document_nodes must be > 0".into()));
        }
        if self.max_text_bytes == 0 {
            return Err(ZorrowError::Config("max_text_bytes must be > 0".into()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        assert!(RuntimeConfig::default().validate().is_ok());
    }

    #[test]
    fn zero_timeout_is_rejected() {
        let cfg = RuntimeConfig {
            timeout_secs: 0,
            ..RuntimeConfig::default()
        };
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn default_storage_path_is_none() {
        let cfg = RuntimeConfig::default();
        assert!(cfg.storage_path.is_none());
    }
}
