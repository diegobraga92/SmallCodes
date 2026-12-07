//! A workspace member crate with a `build.rs`-injected constant and an optional
//! (`extras`) code path gated behind a cargo feature. Enable it with
//! `cargo test --features extras`.

/// The crate version, stamped in by `build.rs` via `cargo:rustc-env`.
pub fn version() -> &'static str {
    env!("LADDER_CORE_VERSION")
}

/// A plain function every downstream member can call.
pub fn base() -> u32 {
    21
}

/// Only compiled when the `extras` feature is on.
#[cfg(feature = "extras")]
pub fn expanded() -> u32 {
    base() * 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_script_stamped_a_version() {
        assert!(!version().is_empty());
        assert!(version().contains('.'));
    }

    #[test]
    fn base_value() {
        assert_eq!(base(), 21);
    }

    #[cfg(feature = "extras")]
    #[test]
    fn extras_feature_compiles() {
        assert_eq!(expanded(), 42);
    }
}
