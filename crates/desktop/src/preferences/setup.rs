//! A new profile starts with the settings, the keys, the skin, the presets and
//! the library of the one in use. Its scores and its collections are its own.
use super::*;
use ritsu_contracts::Settings;

const TEXTS: [&str; 3] = ["folder.txt", "lazer.txt", "skin.txt"];
const LISTS: [&str; 5] = [
    "sources.json",
    "mod-presets-v1.json",
    "mode-presets-v1.json",
    "skin-labels.json",
    "workshop-skins-v1.json",
];
const SKINS: &str = "lazer-skins";

pub(crate) struct Setup {
    from: PathBuf,
    settings: Settings,
}

impl Setup {
    pub fn of(app: &App) -> Self {
        Self {
            from: app.lib.dir.clone(),
            settings: Settings {
                // Its rules lead away from the profile that has them.
                automatic_profile: false,
                ..app.settings.clone()
            },
        }
    }
    /// What cannot be copied starts as in a new installation.
    pub fn set_up(&self, to: &Path) {
        if let Err(e) = settings::save(to, &Settings::default(), &self.settings) {
            eprintln!("Settings not copied: {e}");
        }
        // The list of linked skins is kept in each profile.
        let (old, new) = (self.from.to_string_lossy(), to.to_string_lossy());
        let quoted = |path: &str| path.replace('\\', "\\\\");
        for name in TEXTS.into_iter().chain(LISTS) {
            let Ok(text) = fs::read_to_string(self.from.join(name)) else {
                continue;
            };
            let sep = std::path::MAIN_SEPARATOR;
            let (old, new) = (format!("{old}{sep}{SKINS}"), format!("{new}{sep}{SKINS}"));
            let text = if name.ends_with(".json") {
                text.replace(&quoted(&old), &quoted(&new))
            } else {
                text.replace(&old, &new)
            };
            if let Err(e) = atomic(&to.join(name), text.as_bytes()) {
                eprintln!("{name} not copied: {e}");
            }
        }
        let Ok(skins) = fs::read_dir(self.from.join(SKINS)) else {
            return;
        };
        let _ = fs::create_dir(to.join(SKINS));
        for skin in skins.flatten() {
            if skin.file_type().is_ok_and(|kind| kind.is_file()) {
                let _ = fs::copy(skin.path(), to.join(SKINS).join(skin.file_name()));
            }
        }
    }
}
