//! Records the target the command is built for, which `wasiverse --version` prints.

fn main() {
    let target = std::env::var("TARGET").unwrap_or_else(|_| "unknown".to_string());
    println!("cargo:rustc-env=WASIVERSE_BUILD_TARGET={target}");
    println!("cargo:rerun-if-changed=build.rs");
}
