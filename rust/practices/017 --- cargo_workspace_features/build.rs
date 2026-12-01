use std::env;

fn main() {
    let profile = env::var("PROFILE").unwrap_or_else(|_| "unknown".into());
    println!("cargo:rustc-env=LADDER_BUILD_CHANNEL={profile}");
    println!("cargo:rerun-if-changed=build.rs");
}
