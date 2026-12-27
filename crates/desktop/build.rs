//! Drawing a screen nests many functions. Windows gives 1 MB of stack to the
//! main thread, which a build that is not optimised can fill. Others give 8.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let target = |name: &str| std::env::var(name).unwrap_or_default();
    if target("CARGO_CFG_TARGET_ENV") == "msvc" {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    } else if target("CARGO_CFG_TARGET_OS") == "windows" {
        println!("cargo:rustc-link-arg-bins=-Wl,--stack,8388608");
    }
}
