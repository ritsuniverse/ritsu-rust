//! Drawing a screen nests many functions. Windows gives 1 MB of stack to the
//! main thread, which a build that is not optimised can fill. Others give 8.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows_icon();
    }
    let target = |name: &str| std::env::var(name).unwrap_or_default();
    if target("CARGO_CFG_TARGET_ENV") == "msvc" {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    } else if target("CARGO_CFG_TARGET_OS") == "windows" {
        println!("cargo:rustc-link-arg-bins=-Wl,--stack,8388608");
    }
}

#[cfg(windows)]
fn windows_icon() {
    use std::{env, path::PathBuf, process::Command};
    println!("cargo:rerun-if-changed=../../tools/ritsu.ico");
    println!("cargo:rerun-if-changed=ritsu.rc");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut res = out.join("ritsu.res");
    let status = if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let tool = cc::Build::new().get_compiler();
        let rc = tool
            .get_envs()
            .filter(|(k, _)| k.eq_ignore_ascii_case("PATH"))
            .flat_map(|(_, v)| env::split_paths(v))
            .map(|dir| dir.join("rc.exe"))
            .find(|path| path.is_file())
            .unwrap_or_else(|| "rc.exe".into());
        Command::new(rc)
            .args(["/nologo", "/fo"])
            .arg(&res)
            .arg("ritsu.rc")
            .status()
    } else {
        res.set_extension("o");
        Command::new("windres")
            .args(["ritsu.rc", "-O", "coff", "-o"])
            .arg(&res)
            .status()
    };
    assert!(
        status
            .expect("Windows resource compiler required")
            .success(),
        "Cannot embed Ritsu icon"
    );
    println!("cargo:rustc-link-arg-bins={}", res.display());
}
