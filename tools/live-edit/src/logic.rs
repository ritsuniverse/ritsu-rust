//! A function may cross the module boundary only as primitive values.
//! Its signature and all text outside its body stay part of the compatibility key.
use super::Result;
use std::ops::Range;
use syn::{spanned::Spanned, FnArg, Item, Pat, ReturnType, Type};

pub struct Function {
    body: Range<usize>,
    signature: String,
    name: String,
    args: Vec<(String, String)>,
    output: String,
}

fn primitive(ty: &Type) -> Option<String> {
    let Type::Path(path) = ty else { return None };
    let name = path.path.get_ident()?.to_string();
    matches!(
        name.as_str(),
        "f32"
            | "f64"
            | "bool"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "isize"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "usize"
    )
    .then_some(name)
}

fn candidate(src: &str, item: &Item) -> Option<Function> {
    let Item::Fn(f) = item else { return None };
    let sig = &f.sig;
    if sig.constness.is_some()
        || sig.unsafety.is_some()
        || sig.asyncness.is_some()
        || sig.abi.is_some()
        || !sig.generics.params.is_empty()
        || sig.variadic.is_some()
        || sig.inputs.len() > 8
        || f.attrs.iter().any(|a| {
            !a.path().is_ident("doc") && !a.path().is_ident("inline") && !a.path().is_ident("allow")
        })
    {
        return None;
    }
    let ReturnType::Type(_, ty) = &sig.output else {
        return None;
    };
    let output = primitive(ty)?;
    let mut args = Vec::new();
    for input in &sig.inputs {
        let FnArg::Typed(a) = input else { return None };
        let Pat::Ident(id) = a.pat.as_ref() else {
            return None;
        };
        if !a.attrs.is_empty() || id.by_ref.is_some() || id.subpat.is_some() {
            return None;
        }
        args.push((id.ident.to_string(), primitive(&a.ty)?));
    }
    let body = f.block.brace_token.span.open().byte_range().start
        ..f.block.brace_token.span.close().byte_range().end;
    let signature = src[sig.fn_token.span().byte_range().start..body.start].to_owned();
    Some(Function {
        body,
        signature,
        args,
        output,
        name: sig.ident.to_string(),
    })
}

fn encode(name: &str, ty: &str) -> String {
    match ty {
        "f32" | "f64" => format!("({name}).to_bits() as u64"),
        _ => format!("({name}) as u64"),
    }
}
fn decode(bits: &str, ty: &str) -> String {
    match ty {
        "f32" => format!("f32::from_bits({bits} as u32)"),
        "f64" => format!("f64::from_bits({bits})"),
        "bool" => format!("{bits} != 0"),
        _ => format!("{bits} as {ty}"),
    }
}
fn hash(s: &str) -> String {
    blake3::hash(s.as_bytes()).to_hex().to_string()
}

pub struct Logic {
    pub shape: String,
    pub hashes: Vec<String>,
    functions: Vec<Function>,
}
impl Logic {
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.functions.iter().map(|f| f.name.as_str())
    }

    pub fn parse(src: &str) -> Result<Self> {
        let mut outside = String::new();
        let mut cursor = 0;
        let mut functions = Vec::new();
        let mut hashes = Vec::new();
        for f in syn::parse_file(src)?
            .items
            .iter()
            .filter_map(|item| candidate(src, item))
        {
            outside.push_str(&src[cursor..f.body.start]);
            outside.push_str("\0body\0");
            hashes.push(hash(&src[f.body.clone()]));
            cursor = f.body.end;
            functions.push(f);
        }
        outside.push_str(&src[cursor..]);
        Ok(Self {
            shape: hash(&outside),
            hashes,
            functions,
        })
    }

    // Insert after literal instrumentation, so slot numbers never count bridge code.
    pub fn instrument(mut code: String, first: usize, local: bool) -> Result<String> {
        let prefix = if local { "crate" } else { "::ritsu_contracts" };
        for (i, f) in Self::parse(&code)?.functions.into_iter().enumerate().rev() {
            let args = f
                .args
                .iter()
                .map(|(name, ty)| encode(name, ty))
                .collect::<Vec<_>>()
                .join(",");
            let result = decode("__ritsu_bits", &f.output);
            let hook=format!("if let Some(__ritsu_bits) = {prefix}::live_values::call({}, &[{args}]) {{return {result};}}",first+i);
            code.insert_str(f.body.start + 1, &hook);
        }
        Ok(code)
    }

    pub fn arms(&self, src: &str, first: usize, old: &[String]) -> String {
        let mut arms = String::new();
        for (i, f) in self.functions.iter().enumerate() {
            if old[i] == self.hashes[i] {
                continue;
            }
            let args = f
                .args
                .iter()
                .enumerate()
                .map(|(n, (_, ty))| decode(&format!("input[{n}]"), ty))
                .collect::<Vec<_>>()
                .join(",");
            let name = &f.name;
            let output = encode(&format!("{name}({args})"), &f.output);
            arms.push_str(&format!(
                "{} => {{ {} {} {} }},\n",
                first + i,
                f.signature,
                &src[f.body.clone()],
                output
            ));
        }
        arms
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_top_level_scalar_bodies_can_be_replaced() {
        let src = "fn f(x:f32, yes:bool)->f64 { x as f64 } fn borrowed(x:&f32)->f32{*x}";
        let old = Logic::parse(src).unwrap();
        assert_eq!(old.hashes.len(), 1);
        let edit = src.replace("x as f64", "if yes { x.sqrt() as f64 } else { -1. }");
        let new = Logic::parse(&edit).unwrap();
        assert_eq!(old.shape, new.shape);
        assert!(new.arms(&edit, 23, &old.hashes).contains("23 =>"));
        assert!(old.arms(src, 23, &old.hashes).is_empty());
        for incompatible in [
            src.replace("x:f32", "x:f64"),
            src.replace("*x", "-*x"),
            src.replace("yes", "ok"),
        ] {
            assert_ne!(old.shape, Logic::parse(&incompatible).unwrap().shape);
        }
        let wrapper = Logic::instrument(src.to_owned(), 23, false).unwrap();
        assert_eq!(wrapper.matches("live_values::call").count(), 1);
        syn::parse_file(&wrapper).unwrap();
    }
}
