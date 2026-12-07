//! Stamp the crate version into the build so `env!` can read it at compile time.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    println!("cargo:rustc-env=LADDER_CORE_VERSION={version}");
}
