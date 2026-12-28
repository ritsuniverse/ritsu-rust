fn main() {
    #[cfg(all(windows, target_env = "msvc"))]
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rerun-if-changed=src/dx11.cpp");
        prepare_stroke();
        cc::Build::new()
            .cpp(true)
            .flag("/std:c++17")
            .flag("/EHsc")
            .file("src/dx11.cpp")
            .compile("ritsu_dx11");
        for name in ["d3d11", "dxgi", "d3dcompiler"] {
            println!("cargo:rustc-link-lib={name}");
        }
    }
}

// Use the Windows SDK compiler when available. Builds without it keep the
// original source compilation path in setup_stroke.
#[cfg(all(windows, target_env = "msvc"))]
fn prepare_stroke() {
    use std::{env, fs, path::PathBuf, process::Command};
    const SOURCE: &str = "src/stroke.hlsl";
    println!("cargo:rerun-if-changed={SOURCE}");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("stroke.cso");
    let tool = cc::Build::new().get_compiler();
    let compiler = tool
        .get_envs()
        .filter(|(k, _)| k.eq_ignore_ascii_case("PATH"))
        .flat_map(|(_, v)| env::split_paths(v))
        .map(|dir| dir.join("fxc.exe"))
        .find(|path| path.is_file())
        .unwrap_or_else(|| PathBuf::from("fxc.exe"));
    match Command::new(compiler)
        .args(["/nologo", "/T", "cs_5_0", "/E", "main", "/Gis", "/Fo"])
        .arg(&out)
        .arg(SOURCE)
        .status()
    {
        Ok(status) => assert!(status.success(), "fxc failed for {SOURCE}"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            println!("cargo:warning=fxc unavailable, compiling slider shader at startup");
            fs::copy(SOURCE, out).unwrap();
        }
        Err(e) => panic!("cannot run fxc: {e}"),
    }
}
