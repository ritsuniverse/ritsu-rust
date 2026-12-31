//! Development builds only. Rewrite runtime numeric literals in a disposable
//! mirror, leaving the checkout and normal Cargo builds untouched.
mod logic;
use logic::Logic;
use std::{collections::BTreeMap, fs, ops::Range, path::Path};
use syn::{
    visit::{self, Visit},
    Expr, Lit,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Default)]
struct Slots(Vec<(Range<usize>, &'static str, u64)>);
impl<'a> Visit<'a> for Slots {
    fn visit_item_fn(&mut self, f: &'a syn::ItemFn) {
        if f.sig.constness.is_none() && f.sig.unsafety.is_none() {
            self.visit_block(&f.block)
        }
    }
    fn visit_impl_item_fn(&mut self, f: &'a syn::ImplItemFn) {
        if f.sig.constness.is_none() && f.sig.unsafety.is_none() {
            self.visit_block(&f.block)
        }
    }
    fn visit_item_const(&mut self, _: &'a syn::ItemConst) {}
    fn visit_impl_item_const(&mut self, _: &'a syn::ImplItemConst) {}
    fn visit_item_static(&mut self, _: &'a syn::ItemStatic) {}
    fn visit_item_trait(&mut self, _: &'a syn::ItemTrait) {}
    fn visit_item_enum(&mut self, _: &'a syn::ItemEnum) {}
    fn visit_type(&mut self, _: &'a syn::Type) {}
    fn visit_generic_argument(&mut self, _: &'a syn::GenericArgument) {}
    fn visit_pat(&mut self, _: &'a syn::Pat) {}
    fn visit_expr(&mut self, e: &'a Expr) {
        match e {
            Expr::Reference(_) | Expr::Const(_) | Expr::Unsafe(_) | Expr::Repeat(_) => (),
            Expr::Lit(x) => {
                let (kind, bits) = match &x.lit {
                    Lit::Float(v) => match v.base10_parse::<f64>() {
                        Ok(n) if n.is_finite() && n <= f32::MAX as f64 => ("float", n.to_bits()),
                        _ => return,
                    },
                    Lit::Int(v) => match v.base10_parse::<u64>() {
                        Ok(n) if n <= 255 => ("small", n),
                        _ => return,
                    },
                    Lit::Bool(v) => ("flag", v.value as u64),
                    _ => return,
                };
                self.0.push((x.lit.span().byte_range(), kind, bits));
            }
            _ => visit::visit_expr(self, e),
        }
    }
}

fn transform(src: &str, base: usize, local: bool) -> Result<(String, String, Vec<u64>)> {
    let mut slots = Slots::default();
    slots.visit_file(&syn::parse_file(src)?);
    let mut shape = String::new();
    let mut generated = String::new();
    let mut values = Vec::new();
    let prefix = if local { "crate" } else { "::ritsu_contracts" };
    let mut cursor = 0;
    for (range, kind, bits) in slots.0 {
        let before = &src[cursor..range.start];
        generated.push_str(before);
        shape.push_str(before);
        let literal = &src[range.clone()];
        let suffix = match syn::parse_str::<Lit>(literal)? {
            Lit::Float(n) => n.suffix().to_owned(),
            Lit::Int(n) => n.suffix().to_owned(),
            _ => String::new(),
        };
        shape.push_str(&format!("\0{kind}{suffix}\0"));
        let i = base + values.len();
        generated.push_str(&format!(" {prefix}::live_values::get({i},{literal})"));
        values.push(bits);
        cursor = range.end;
    }
    shape.push_str(&src[cursor..]);
    generated.push_str(&src[cursor..]);
    Ok((
        generated,
        blake3::hash(shape.as_bytes()).to_hex().to_string(),
        values,
    ))
}

fn save(path: &Path, data: &[u8]) -> Result<()> {
    if fs::read(path).ok().as_deref() != Some(data) {
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, data)?;
    }
    Ok(())
}
fn prepare(out: &Path) -> Result<()> {
    if out != Path::new("target/live-src") {
        return Err("The mirror belongs in target/live-src".into());
    }
    let mut base = 0;
    let mut first = 0;
    let mut index = BTreeMap::new();
    let mut names = String::new();
    for dir in [
        "Cargo.toml",
        "Cargo.lock",
        "vendor",
        "fixtures",
        "tools/ritsu.ico",
        "crates",
    ] {
        for entry in walkdir::WalkDir::new(dir)
            .sort_by_file_name()
            .into_iter()
            .filter_entry(|e| {
                !matches!(
                    e.file_name().to_str(),
                    Some("target" | ".git" | "node_modules")
                )
            })
        {
            let entry = entry?;
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            let key = path.to_string_lossy().replace('\\', "/");
            let mut data = fs::read(path)?;
            if key.ends_with(".rs")
                && key.contains("/src/")
                && key.starts_with("crates/")
                && !key.starts_with("crates/lang/")
                && !key.ends_with("tests.rs")
                && !matches!(
                    entry.file_name().to_str(),
                    Some(
                        "visuals.rs"
                            | "visual_api.rs"
                            | "live_visuals.rs"
                            | "live_logic.rs"
                            | "workspace_reload.rs"
                            | "rust_reload.rs"
                            | "hot_reload.rs"
                    )
                )
            {
                let src = std::str::from_utf8(&data)?;
                let (code, shape, values) =
                    transform(src, base, key.starts_with("crates/contracts/"))
                        .map_err(|e| format!("{key}: {e}"))?;
                let logic = Logic::parse(src)?;
                for name in logic.names() {
                    names.push_str(&format!("{key}  {name}\n"));
                }
                if !values.is_empty() || !logic.hashes.is_empty() {
                    let count = logic.hashes.len();
                    let code = if count == 0 {
                        code
                    } else {
                        Logic::instrument(code, first, key.starts_with("crates/contracts/"))?
                    };
                    index.insert(
                        key.clone(),
                        (base, shape, values.len(), first, logic.shape, logic.hashes),
                    );
                    first += count;
                    base += values.len();
                    data = code.into_bytes();
                }
            }
            if key == "crates/desktop/src/workspace_reload.rs" {
                let code = std::str::from_utf8(&data)?;
                let marker = "const LIVE: Option<Backend> = None;";
                if !code.contains(marker) {
                    return Err("missing live backend marker".into());
                }
                data=code.replace(marker,r#"const LIVE: Option<Backend> = Some((include_bytes!("../../../values.json"), ritsu_contracts::live_values::install));"#).into_bytes();
            }
            if key == "crates/contracts/src/lib.rs" {
                data.extend_from_slice(b"\npub mod live_values;\n");
            }
            save(&out.join(path), &data)?;
        }
    }
    if first > 1024 {
        return Err("live function limit reached".into());
    }
    if base > 65536 {
        return Err("live slot limit reached".into());
    }
    save(
        &out.join("crates/contracts/src/live_values.rs"),
        include_bytes!("../runtime.rs"),
    )?;
    save(&out.join("functions.txt"), names.as_bytes())?;
    save(&out.join("values.json"), &serde_json::to_vec(&index)?)?;
    println!(
        "{} Rust files, {base} live values, {first} function hooks",
        index.len()
    );
    Ok(())
}
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap();
    let dir = args.next().unwrap();
    if mode == "prepare" {
        return prepare(Path::new(&dir));
    }
    if mode != "patch" {
        return Err("Expected prepare or patch".into());
    }
    type Entry = (usize, String, usize, usize, String, Vec<String>);
    let index: BTreeMap<String, Entry> = serde_json::from_slice(&fs::read(dir)?)?;
    let mut patch = Vec::new();
    let mut arms = String::new();
    let mut changed = Vec::new();
    for path in args {
        let key = path.replace('\\', "/");
        let Some((base, old, count, first, outside, hashes)) = index.get(&key) else {
            std::process::exit(2)
        };
        let src = fs::read_to_string(path)?;
        let (_, shape, values) = transform(&src, *base, false)?;
        if *old == shape && values.len() == *count {
            patch.push((*base, values));
        } else {
            let logic = Logic::parse(&src)?;
            if *outside != logic.shape || hashes.len() != logic.hashes.len() {
                std::process::exit(2)
            }
            for (i, (a, b)) in hashes.iter().zip(&logic.hashes).enumerate() {
                if a != b {
                    changed.push(first + i);
                }
            }
            arms.push_str(&logic.arms(&src, *first, hashes));
            // The new function has its own literals. Do not retain earlier overrides.
            patch.push((*base, vec![u64::MAX; *count]));
        }
    }
    println!("{}", serde_json::to_string(&(patch, arms, changed))?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    mod live {
        include!("../runtime.rs");
    }

    #[test]
    fn only_compatible_edits_share_the_same_slots() {
        let src = "// été\nfn draw() { let t = 1500. * 1.5; let c = (32, true); }";
        let (generated, signature, _) = transform(src, 5, false).unwrap();
        syn::parse_file(&generated).unwrap();
        let (_, updated, values) = transform(
            &src.replace("1500.", "1250.")
                .replace("32", "90")
                .replace("true", "false"),
            5,
            false,
        )
        .unwrap();
        assert_eq!(signature, updated);
        assert_eq!(values.len(), 4);
        live::apply(&[(5, values)]);
        assert_eq!(live::get(5, 1500_f64), 1250.);
        assert_eq!(live::get(7, 32u8), 90);
        assert!(!live::get(8, true));
        for other in ["1500f32", "1500", "value()", "1. + 2."] {
            assert_ne!(
                signature,
                transform(&src.replace("1500.", other), 5, false).unwrap().1
            );
        }
    }

    #[test]
    fn const_and_unsafe_contexts_are_never_instrumented() {
        let src = "const C: u8 = 5; fn f(){ let a = [0; 8]; let _ = &4; let _ = const { 9 }; unsafe { foo(4) } }";
        assert_eq!(transform(src, 0, true).unwrap().0, src);
    }
}
