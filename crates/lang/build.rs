//! Lists the files of `texts`, so a new language needs no change in the code.
use std::{env, fmt::Write, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=texts");
    println!("cargo:rerun-if-changed=build.rs");
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("texts");
    let mut files: Vec<_> = fs::read_dir(&folder)
        .expect("texts folder")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .collect();
    files.sort();
    let mut list = String::from("&[");
    for path in &files {
        println!("cargo:rerun-if-changed={}", path.display());
        let code = path.file_stem().unwrap().to_str().expect("language code");
        let file = path.to_str().expect("path in UTF-8");
        writeln!(list, "({code:?}, include_str!({file:?})),").unwrap();
    }
    list.push(']');
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("files.rs");
    fs::write(out, list).unwrap();
}
