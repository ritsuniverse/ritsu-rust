fn main() {
    #[cfg(all(windows, target_env = "msvc"))]
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rerun-if-changed=src/dx11.cpp");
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
