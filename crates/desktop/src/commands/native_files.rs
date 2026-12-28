use super::*;
use ritsu_client::finder::Icon;
use ritsu_contracts::profiles::Ruleset;
use ritsu_framework::ui::drawing;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    io::{Read, Write},
    path::Path,
};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Preset {
    name: String,
    mode: Ruleset,
    mods: String,
    rate: f64,
}
impl Preset {
    fn bits(&self) -> Result<u32, String> {
        if self.mode == Ruleset::Osu
            || self.name.is_empty()
            || self.name.trim() != self.name
            || self.name.chars().count() > 80
            || self.name.chars().any(char::is_control)
        {
            return Err("Invalid mode or preset name".into());
        }
        let bits = modes::parse_mods(self.mode, &self.mods)?;
        ritsu_contracts::mods::validate_native_rate(bits, self.rate)?;
        Ok(bits)
    }
}
fn load(path: &Path) -> Result<Vec<Preset>, String> {
    let mut data = Vec::new();
    fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(4_194_305)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() > 4_194_304 {
        return Err("Preset file exceeds 4 MiB".into());
    }
    let list: Vec<Preset> = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    validate(&list)?;
    Ok(list)
}
fn validate(list: &[Preset]) -> Result<(), String> {
    let mut names = HashSet::new();
    for p in list {
        p.bits()?;
        if !names.insert((p.mode, p.name.to_lowercase())) {
            return Err(format!("Duplicate preset: {}", p.name));
        }
    }
    Ok(())
}
impl App {
    fn preset_file(&self) -> std::path::PathBuf {
        self.lib.dir.join("mode-presets-v1.json")
    }
    fn read_presets(&self) -> Result<Vec<Preset>, String> {
        let path = self.preset_file();
        if path.try_exists().map_err(|e| e.to_string())? {
            load(&path)
        } else {
            Ok(vec![])
        }
    }
    /// The presets of this mode, to load or delete one.
    pub(super) fn preset_rows(&self, mode: Ruleset, name: &'static str) -> Result<Report, String> {
        let delete = name == "mods delete";
        let list = self.read_presets()?.into_iter();
        let rows = list.filter(|p| p.mode == mode).map(|p| {
            let codes = p.mods.split(' ').filter(|code| *code != "NM");
            let row = Row {
                chips: codes.map(Into::into).collect(),
                value: format!("{:.2}×", p.rate),
                icon: Icon::Drawing(if delete {
                    drawing::TRASH
                } else {
                    drawing::MODS
                }),
                sure: delete,
                keep: delete,
                ..Row::new("preset", &p.name)
            };
            (row, Choice::Run(name, p.name))
        });
        Ok(Report {
            rows: rows.collect(),
            ..Default::default()
        })
    }
    pub(super) fn mode_presets(
        &mut self,
        mode: Ruleset,
        name: &'static str,
        arg: &str,
    ) -> Result<Option<Report>, String> {
        let path = self.preset_file();
        let mut list = self.read_presets()?;
        let found = list
            .iter()
            .position(|p| p.mode == mode && p.name.to_lowercase() == arg.to_lowercase());
        let message = match name {
            "mods save" => {
                let preset = Preset {
                    name: arg.trim().into(),
                    mode,
                    mods: modes::label(mode, self.mode_bits()),
                    rate: self.mode_rate(),
                };
                if found.is_some() {
                    return Err("Name already used. Choose a new name.".into());
                }
                list.push(preset);
                "Saved preset".to_owned()
            }
            "mods export" => {
                let selected: Vec<_> = list.iter().filter(|p| p.mode == mode).collect();
                if selected.is_empty() {
                    return Err("No presets for this mode".into());
                }
                if let Some(target) = ritsu_client::Client::mode_preset_file(true) {
                    crate::presets::export_bytes(
                        &serde_json::to_vec_pretty(&selected).map_err(|e| e.to_string())?,
                        &target,
                    )?;
                    self.ui
                        .notify(format!("Exported {} presets", selected.len()));
                }
                return Ok(None);
            }
            "mods import" => {
                let Some(source) = ritsu_client::Client::mode_preset_file(false) else {
                    return Ok(None);
                };
                let mut incoming = load(&source)?;
                if incoming.is_empty() || incoming.iter().any(|p| p.mode != mode) {
                    return Err(format!("Choose a {mode:?} preset file"));
                }
                let before = list.len();
                incoming.retain(|p| !list.contains(p));
                list.extend(incoming);
                format!("Imported {} presets", list.len() - before)
            }
            _ => {
                let i = found.ok_or("Preset unavailable")?;
                if name == "mods load" {
                    self.set_mode_config(list[i].bits()?, list[i].rate)?;
                    self.ui.note(format!("Loaded {}", list[i].name));
                    return Ok(None);
                }
                format!("Deleted {}", list.remove(i).name)
            }
        };
        validate(&list)?;
        let data = serde_json::to_vec_pretty(&list).map_err(|e| e.to_string())?;
        if data.len() > 4_194_304 {
            return Err("Preset file exceeds 4 MiB".into());
        }
        atomic(&path, &data)?;
        self.ui.note(message);
        Ok(None)
    }
    pub(super) fn import_native_files(&mut self, mode: Ruleset) -> Result<Option<Report>, String> {
        let Some(dir) = ritsu_client::Client::mode_replay_folder() else {
            return Ok(None);
        };
        let (added, skipped) = transfer(&dir, &self.lib.dir, mode)?;
        if added > 0 {
            self.speedrun.refresh(mode);
            self.modes.refresh_after_play = true;
        }
        self.ui.notify(format!(
            "{mode:?} · Imported {added} replays · {skipped} skipped"
        ));
        Ok(None)
    }
}

fn transfer(from: &Path, to: &Path, mode: Ruleset) -> Result<(usize, usize), String> {
    use crate::preferences::check_directory;
    let (folder, ext) = match mode {
        Ruleset::Taiko => ("taiko-v1", "rtk"),
        Ruleset::Catch => ("catch-v1", "rct"),
        Ruleset::Mania => ("mania-v1", "rmn"),
        _ => return Err("Choose a non-standard mode".into()),
    };
    let err = |e: std::io::Error| e.to_string();
    check_directory(from)?;
    check_directory(to)?;
    let source = from.join(folder);
    check_directory(&source)?;
    let target = to.join(folder);
    check_directory(&target)?;
    let mut added = 0;
    let mut skipped = 0;
    for item in fs::read_dir(source).map_err(err)? {
        let item = item.map_err(err)?;
        let id = item.file_name().to_string_lossy().to_string();
        if !item.file_type().map_err(err)?.is_dir()
            || id.len() != 64
            || !id.bytes().all(|b| b.is_ascii_hexdigit())
        {
            continue;
        }
        check_directory(&item.path())?;
        let dst = target.join(&id);
        check_directory(&dst)?;
        let mut hashes = HashSet::new();
        if dst.exists() {
            for f in fs::read_dir(&dst).map_err(err)? {
                let f = f.map_err(err)?;
                if f.file_type().map_err(err)?.is_file()
                    && f.path().extension().is_some_and(|s| s == ext)
                    && f.metadata().map_err(err)?.len() <= 64 * 1024 * 1024
                {
                    hashes.insert(blake3::hash(&fs::read(f.path()).map_err(err)?));
                }
            }
        }
        for f in fs::read_dir(item.path()).map_err(err)? {
            let f = f.map_err(err)?;
            if !f.file_type().map_err(err)?.is_file()
                || !f.path().extension().is_some_and(|e| e == ext)
            {
                continue;
            }
            if f.metadata().map_err(err)?.len() > 64 * 1024 * 1024 {
                skipped += 1;
                continue;
            }
            let bytes = fs::read(f.path()).map_err(err)?;
            let hash = blake3::hash(&bytes);
            if !hashes.insert(hash) {
                skipped += 1;
                continue;
            }
            fs::create_dir_all(&dst).map_err(err)?;
            let mut tmp = tempfile::NamedTempFile::new_in(&dst).map_err(err)?;
            tmp.write_all(&bytes).map_err(err)?;
            tmp.flush().map_err(err)?;
            let ok = match mode {
                Ruleset::Taiko => crate::taiko_scores::read(tmp.path(), &id).is_ok(),
                Ruleset::Catch => crate::catch_scores::read(tmp.path(), &id).is_ok(),
                Ruleset::Mania => crate::mania_scores::read(tmp.path(), &id).is_ok(),
                _ => false,
            };
            if !ok {
                skipped += 1;
                continue;
            }
            tmp.persist_noclobber(dst.join(format!("import-{}.{ext}", hash.to_hex())))
                .map_err(|e| e.to_string())?;
            added += 1;
        }
    }
    Ok((added, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presets_keep_rates_and_distinguish_modes() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let mode = Ruleset::Taiko;
        app.switch_mode(mode).unwrap();
        app.set_mode_rate(1.23).unwrap();
        app.mode_presets(mode, "mods save", "Test").unwrap();
        assert!(app.mode_presets(mode, "mods save", "test").is_err());
        app.set_mode_rate(1.).unwrap();
        app.mode_presets(mode, "mods load", "Test").unwrap();
        assert_eq!(app.mode_rate(), 1.23);
        let rows = |app: &App, mode| app.preset_rows(mode, "mods load").unwrap().rows;
        assert_eq!(rows(&app, mode)[0].0.value, "1.23×");
        assert!(rows(&app, Ruleset::Catch).is_empty());
        app.mode_presets(mode, "mods delete", "Test").unwrap();
        assert!(rows(&app, mode).is_empty());
    }
    #[test]
    fn native_import_skips_broken_and_duplicate_attempts() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let bytes=b"osu file format v14\n[General]\nMode:1\n[Difficulty]\nHPDrainRate:5\nCircleSize:4\nOverallDifficulty:5\nSliderMultiplier:1.4\nSliderTickRate:1\n[TimingPoints]\n0,500,4,2,1,50,1,0\n[HitObjects]\n256,96,1000,1,0\n";
        let id = blake3::hash(bytes).to_hex().to_string();
        let mut e = ritsu_core::taiko::Engine::new(bytes).unwrap();
        e.hit(1000., 1);
        e.advance(2000.);
        let p = crate::taiko_scores::Score::from_engine(
            &e,
            id,
            format!("{:x}", md5::compute(bytes)),
            0,
        )
        .save(a.path(), &[crate::taiko_scores::Strike(1000., 1, true)])
        .unwrap();
        fs::write(p.with_file_name("bad.rtk"), b"bad").unwrap();
        assert_eq!(
            transfer(a.path(), b.path(), Ruleset::Taiko).unwrap(),
            (1, 1)
        );
        assert_eq!(
            transfer(a.path(), b.path(), Ruleset::Taiko).unwrap(),
            (0, 2)
        );
    }
}
