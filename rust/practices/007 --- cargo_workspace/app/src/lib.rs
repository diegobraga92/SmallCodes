//! A second workspace member that depends on `ladder_core` by path, proving the
//! workspace wiring: one build, shared crates, a single lockfile.

use ladder_core::base;

/// Builds on `ladder_core::base`, doubling it.
pub fn answer() -> u32 {
    base() * 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_builds_on_core() {
        assert_eq!(answer(), 42);
    }

    #[test]
    fn core_version_is_visible() {
        assert!(!ladder_core::version().is_empty());
    }
}
