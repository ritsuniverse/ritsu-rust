//! Hot code in the development client never receives game, GUI or audio references.
use std::{fs, sync::Arc};
pub(super) type Dispatch = Arc<dyn Fn(usize, &[u64]) -> Option<u64> + Send + Sync>;

#[repr(C)]
struct Inputs([u64; 8]);
#[repr(C)]
struct Reply {
    value: u64,
    handled: u64,
}
type Entry = extern "C" fn(usize, Inputs) -> Reply;

pub(super) fn compile(arms: &str) -> Result<Dispatch, String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let path = dir
        .path()
        .join(format!("ritsu_logic{}", std::env::consts::DLL_SUFFIX));
    let src = dir.path().join("logic.rs");
    let source = format!(
        r#"
#[repr(C)]
pub struct Inputs([u64; 8]);
#[repr(C)]
pub struct Reply {{ value: u64, handled: u64 }}
#[unsafe(no_mangle)]
pub extern "C" fn ritsu_logic_v1(id: usize, args: Inputs) -> Reply {{
    let input = args.0;
    let result=std::panic::catch_unwind(|| {{
        let value=match id {{
            {arms}
            _ => return None,
        }};
        Some(value)
    }});
    match result {{
        Ok(Some(value)) => Reply {{value,handled:1}},
        _ => Reply {{ value:0,handled:0 }},
    }}
}}
"#
    );
    fs::write(&src, source).map_err(|e| e.to_string())?;
    let mut rustc = std::process::Command::new("rustc");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        rustc.creation_flags(0x08000000);
    }
    let output = rustc
        .args([
            "--edition=2024",
            "--crate-type=cdylib",
            "-Copt-level=1",
            "-o",
        ])
        .arg(&path)
        .arg(&src)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr)
            .lines()
            .take(10)
            .collect::<Vec<_>>()
            .join("\n"));
    }
    // SAFETY: this exact bridge was just compiled in our private directory.
    // The exported C signature uses only machine words and two repr(C) records.
    // The closure owns the library for the lifetime of the copied function pointer.
    let (library, entry) = unsafe {
        let library = libloading::Library::new(&path).map_err(|e| e.to_string())?;
        let entry = *library
            .get::<Entry>(b"ritsu_logic_v1")
            .map_err(|e| e.to_string())?;
        (library, entry)
    };
    let keep = (library, dir);
    Ok(Arc::new(move |id, args| {
        let _keep = &keep;
        let mut input = Inputs([0; 8]);
        input.0.get_mut(..args.len())?.copy_from_slice(args);
        let reply = entry(id, input);
        (reply.handled == 1).then_some(reply.value)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_branching_keeps_the_previous_module_on_error() {
        let first = compile("4 => { if input[0] < 5 { input[0] * 2 } else { 77 } },").unwrap();
        assert_eq!(first(4, &[3]), Some(6));
        assert_eq!(first(4, &[10]), Some(77));
        assert_eq!(first(5, &[10]), None);
        assert!(compile("4 => broken(").is_err());
        assert_eq!(first(4, &[4]), Some(8));
        let next = compile("4 => input[0] + 1,").unwrap();
        assert_eq!(next(4, &[4]), Some(5));
        assert_eq!(first(4, &[4]), Some(8));
    }
}
