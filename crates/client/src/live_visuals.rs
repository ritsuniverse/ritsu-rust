use crate::visuals;
use egui::{Pos2, Vec2, vec2};
use std::cell::RefCell;

macro_rules! invoke {
    ($name:ident($($arg:ident),*)) => { visuals::$name($($arg),*) };
}

include!("visual_api.rs");

pub struct VisualPatch {
    functions: Visuals,
    _library: libloading::Library,
    _directory: tempfile::TempDir,
}

thread_local! {
    static ACTIVE: RefCell<Option<VisualPatch>> = const { RefCell::new(None) };
}

impl VisualPatch {
    pub fn compile(source: &str) -> Result<Self, String> {
        let directory = tempfile::tempdir().map_err(|e| e.to_string())?;
        let root = directory.path();
        let library = root.join(format!("ritsu_visuals{}", std::env::consts::DLL_SUFFIX));
        std::fs::write(root.join("visuals.rs"), source).map_err(|e| e.to_string())?;
        std::fs::write(root.join("baseline.rs"), include_str!("visuals.rs"))
            .map_err(|e| e.to_string())?;
        let bridge = concat!(
            r#"mod baseline;
            macro_rules! invoke {
                ($name:ident($($arg:ident),*)) => {
                    std::panic::catch_unwind(|| visuals::$name($($arg),*))
                        .unwrap_or_else(|_| baseline::$name($($arg),*))
                };
            }
            "#,
            "mod visuals;\n",
            include_str!("visual_api.rs"),
            "\n#[unsafe(no_mangle)] pub extern \"C\" fn ritsu_visuals() -> Visuals { Visuals::BUILTIN }"
        );
        let entry = root.join("bridge.rs");
        std::fs::write(&entry, bridge).map_err(|e| e.to_string())?;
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
            .arg(&library)
            .arg(entry)
            .output()
            .map_err(|e| format!("rustc: {e}"))?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr)
                .lines()
                .take(12)
                .collect::<Vec<_>>()
                .join("\n"));
        }
        // The bridge is embedded in this executable. Only C scalars and repr(C)
        // values cross it. ACTIVE keeps the private build loaded for every call.
        unsafe {
            let library = libloading::Library::new(library).map_err(|e| e.to_string())?;
            let entry = library
                .get::<extern "C" fn() -> Visuals>(b"ritsu_visuals")
                .map_err(|e| e.to_string())?;
            Ok(Self {
                functions: entry(),
                _library: library,
                _directory: directory,
            })
        }
    }

    pub fn clear() {
        ACTIVE.with(|active| active.replace(None));
    }

    pub fn install(self) -> Option<Self> {
        ACTIVE.with(|active| active.replace(Some(self)))
    }
}

fn current<T>(call: impl FnOnce(&Visuals) -> T) -> T {
    ACTIVE.with(|active| {
        let patch = active.borrow();
        call(patch.as_ref().map_or(&Visuals::BUILTIN, |p| &p.functions))
    })
}

pub fn menu_tint(open: f32) -> egui::Color32 {
    let [_, r, g, b] = current(|v| (v.menu_tint)(open)).to_be_bytes();
    egui::Color32::from_rgb(r, g, b)
}

pub fn menu_response(seconds: f32, response_ms: f32) -> f32 {
    current(|v| (v.menu_response)(seconds, response_ms))
}

pub fn menu_offset(lean: Vec2) -> Vec2 {
    let Pair(x, y) = current(|v| (v.menu_offset)(lean.x, lean.y));
    vec2(x, y)
}

pub fn logo_offset(lean: Vec2) -> Vec2 {
    let Pair(x, y) = current(|v| (v.logo_offset)(lean.x, lean.y));
    vec2(x, y)
}

pub fn silk(uv: Pos2, t: f32) -> Vec2 {
    let Pair(x, y) = current(|v| (v.silk)(uv.x, uv.y, t));
    vec2(x, y)
}

pub fn row_inset(slanted: bool, difficulty: bool, selected: f32, distance: f32) -> f32 {
    current(|v| (v.row_inset)(slanted, difficulty, selected, distance))
}

pub fn play_response(step: f32) -> f32 {
    current(|v| (v.play_response)(step))
}

pub fn play_depth(depth: f32) -> f32 {
    current(|v| (v.play_depth)(depth))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replace_rust_twice_and_keep_the_previous_module_on_build_failure() {
        let source = include_str!("visuals.rs").replace("\r\n", "\n");
        let original = play_depth(1.);
        let rewrite = |body: &str| {
            let start = source.find("pub fn play_depth(").unwrap();
            let end = start + source[start..].find("\n}").unwrap() + 2;
            format!(
                "{}pub fn play_depth(depth: f32) -> f32 {{ {body} }}{}",
                &source[..start],
                &source[end..]
            )
        };
        let first = rewrite("0.125 * depth * depth");
        VisualPatch::compile(&first).unwrap().install();
        assert_eq!(play_depth(0.5), 0.03125);
        assert!(VisualPatch::compile("pub fn broken(").is_err());
        assert_eq!(play_depth(0.5), 0.03125);
        let second = rewrite("0.5 * depth");
        let old = VisualPatch::compile(&second).unwrap().install();
        drop(old);
        assert_eq!(play_depth(0.5), 0.25);
        ACTIVE.with(|active| active.replace(None));
        assert_eq!(play_depth(1.), original);
    }
}
