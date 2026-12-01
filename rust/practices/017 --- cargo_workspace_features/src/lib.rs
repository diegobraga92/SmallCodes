//! Cargo features, build scripts and profile-dependent constants.

/// Whether the `fast` feature is enabled.
pub fn feature_name() -> &'static str {
    if cfg!(feature = "fast") { "fast" } else { "slow" }
}

/// A value exported by `build.rs`.
pub fn build_channel() -> &'static str {
    env!("LADDER_BUILD_CHANNEL")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feature_flag_is_visible() {
        assert!(matches!(feature_name(), "fast" | "slow"));
    }

    #[test]
    fn build_script_export_is_visible() {
        assert!(!build_channel().is_empty());
    }
}
