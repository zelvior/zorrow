//! Compile-time platform reporting.
//!
//! Zorrow targets an unusually wide platform range (modern 64-bit desktops
//! down to legacy 32-bit systems). Every binary must be able to state, fully
//! and honestly, what it was built for — see `docs/compatibility` in the
//! repository. A successful compilation is not proof of browser capability;
//! this module only reports build facts, never runtime promises.

/// Facts about the target this binary was compiled for.
#[derive(Debug, Clone, Copy)]
pub struct PlatformInfo {
    pub arch: &'static str,
    pub os: &'static str,
    pub family: &'static str,
    pub pointer_width: &'static str,
    pub endianness: &'static str,
    pub debug_assertions: bool,
}

impl PlatformInfo {
    /// Read the target properties known at compile time.
    pub fn detect() -> Self {
        Self {
            arch: std::env::consts::ARCH,
            os: std::env::consts::OS,
            family: std::env::consts::FAMILY,
            pointer_width: if cfg!(target_pointer_width = "32") {
                "32"
            } else {
                "64"
            },
            endianness: if cfg!(target_endian = "big") {
                "big"
            } else {
                "little"
            },
            debug_assertions: cfg!(debug_assertions),
        }
    }

    /// One-line human summary, e.g. `linux x86_64 (64-bit, little)`.
    pub fn summary(&self) -> String {
        format!(
            "{} {} ({}-bit, {})",
            self.os, self.arch, self.pointer_width, self.endianness
        )
    }

    /// True when the target is in the legacy/experimental class:
    /// 32-bit address space, non-Unix/non-Windows families, or
    /// architectures outside the mainstream x86_64/arm64 set.
    ///
    /// This is a *classification*, not a capability promise.
    pub fn is_legacy_class(&self) -> bool {
        self.pointer_width == "32"
            || !matches!(self.arch, "x86_64" | "aarch64")
            || !matches!(self.family, "unix" | "windows")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_contains_os_and_arch() {
        let info = PlatformInfo::detect();
        let s = info.summary();
        assert!(s.contains(info.os));
        assert!(s.contains(info.arch));
    }
}
