//! Zorrow foundation layer.
//!
//! Shared error type, runtime/resource configuration, and platform reporting
//! used by every other Zorrow crate. This crate must stay small: it is linked
//! into everything, including legacy 32-bit targets.
//!
//! SPDX-License-Identifier: GPL-3.0-or-later

pub mod config;
pub mod error;
pub mod platform;
pub mod session;
pub mod text;

pub use config::RuntimeConfig;
pub use error::{ZResult, ZorrowError};
pub use platform::PlatformInfo;
pub use session::CookieJar;
pub use text::clamp_text;

/// Crate version, from Cargo.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Product version string used in user agents and diagnostics.
pub fn product_version() -> String {
    format!("Zorrow/{}", VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn product_version_matches_crate() {
        assert!(product_version().starts_with("Zorrow/0.1"));
    }

    #[test]
    fn clamp_text_respects_char_boundaries() {
        let s = "héllo wörld — ünïcode édge cases";
        let clamped = clamp_text(s, 10);
        assert!(clamped.len() <= 13); // 10 bytes + ellipsis
                                      // Must not panic on multi-byte boundaries.
        let cyrillic = "одна очень длинная строка для проверки";
        let _ = clamp_text(cyrillic, 5);
    }
}
