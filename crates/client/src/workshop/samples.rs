//! Workshop sample browser. Only explicit picks enter the profile.
use super::*;
use crate::{SkinArchive, controls};
use base64::{Engine, engine::general_purpose::STANDARD};
use ritsu_framework::Audition;
use std::{collections::BTreeMap, sync::Arc};
const BANKS: [&str; 3] = ["normal", "soft", "drum"];
const SAMPLES: [&str; 5] = [
    "hitnormal",
    "hitwhistle",
    "hitfinish",
    "hitclap",
    "slidertick",
];
const LABELS: [&str; 5] = ["Normal", "Whistle", "Finish", "Clap", "Tick"];
const EXTS: [&str; 3] = ["wav", "ogg", "mp3"];
const LIMIT: u64 = 2 * 1024 * 1024;
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Sample {
    file: String,
    payload: String,
}
impl Sample {
    fn new(file: String, bytes: &[u8]) -> Result<Self, String> {
        let _ = Audition::decode(bytes, Path::new(&file))?;
        Ok(Self {
            file,
            payload: STANDARD.encode(bytes),
        })
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        if self.payload.len() > 3 * 1024 * 1024 {
            return Err("Sample too large".into());
        }
        let data = STANDARD.decode(&self.payload).map_err(|e| e.to_string())?;
        if data.len() > LIMIT as usize {
            return Err("Sample too large".into());
        }
        Ok(data)
    }
    fn preview(&self) -> Result<Audition, String> {
        Audition::decode(&self.bytes()?, Path::new(&self.file))
    }
    fn extension(&self) -> Result<&str, String> {
        let ext = Path::new(&self.file)
            .extension()
            .and_then(|v| v.to_str())
            .unwrap_or_default();
        EXTS.into_iter()
            .find(|e| e.eq_ignore_ascii_case(ext))
            .ok_or_else(|| "Unsupported sample".into())
    }
}
#[derive(Clone, Debug, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct SoundEdits(BTreeMap<String, Arc<Sample>>);
impl SoundEdits {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub(crate) fn bake(
        &self,
        prefix: &str,
        files: &mut BTreeMap<String, Vec<u8>>,
    ) -> Result<(), String> {
        let mut skin = Skin::default();
        self.install(&mut skin)?;
        for (name, bytes) in skin.sounds {
            let stem = name.split_once('.').ok_or("Missing sample extension")?.0;
            Audition::decode(&bytes, Path::new(&name))?;
            files.retain(|path, _| {
                !EXTS
                    .iter()
                    .any(|ext| path.eq_ignore_ascii_case(&format!("{prefix}{stem}.{ext}")))
            });
            files.insert(format!("{prefix}{name}"), bytes);
        }
        Ok(())
    }

    pub(super) fn install(&self, skin: &mut Skin) -> Result<(), String> {
        for (stem, sample) in &self.0 {
            if !BANKS
                .iter()
                .any(|b| SAMPLES.iter().any(|s| format!("{b}-{s}") == *stem))
            {
                return Err("Unknown sample slot".into());
            }
            for ext in EXTS {
                skin.sounds.remove(&format!("{stem}.{ext}"));
            }
            skin.sounds
                .insert(format!("{stem}.{}", sample.extension()?), sample.bytes()?);
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Library {
    bank: usize,
    sample: usize,
    search: String,
    files: BTreeMap<PathBuf, Result<Vec<String>, String>>,
}
impl Library {
    pub(super) fn invalidate(&mut self) {
        self.files.clear();
    }
    fn stem(&self) -> String {
        format!("{}-{}", BANKS[self.bank], SAMPLES[self.sample])
    }
    fn names(&mut self, path: &Path) -> &Result<Vec<String>, String> {
        if !self.files.contains_key(path) {
            let found = SkinArchive::open(path).map(|a| {
                a.files()
                    .map(|name| {
                        name.strip_prefix(a.prefix())
                            .unwrap_or(name)
                            .trim_start_matches('/')
                            .to_lowercase()
                    })
                    .collect()
            });
            self.files.insert(path.to_owned(), found);
        }
        &self.files[path]
    }
}
fn original_sample(path: &Path, stem: &str) -> Result<Audition, String> {
    let mut source = SkinArchive::open(path)?;
    for ext in EXTS {
        let file = format!("{stem}.{ext}");
        if let Some(bytes) = source.read_relative(&file, LIMIT)? {
            return Audition::decode(&bytes, Path::new(&file));
        }
    }
    Err(format!("No custom {stem} in the original skin."))
}

fn from_skin(path: &Path, name: &str) -> Result<Sample, String> {
    let bytes = SkinArchive::open(path)?
        .read_relative(name, LIMIT)?
        .ok_or("Sound no longer available")?;
    Sample::new(name.to_owned(), &bytes)
}
impl Panel {
    fn choose_sample(&mut self, p: &mut Project<'_>, sample: Result<Sample, String>, apply: bool) {
        self.message = match sample.and_then(|sample| {
            self.audition = Some(sample.preview()?);
            if apply && !self.original {
                p.sources
                    .sounds
                    .0
                    .insert(self.samples.stem(), Arc::new(sample));
            }
            Ok(())
        }) {
            Ok(()) => String::new(),
            Err(e) => e,
        };
    }
    pub(super) fn sound_grid(&mut self, ui: &mut Ui, p: &mut Project<'_>) {
        let s = controls::scale(ui);
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(ui.max_rect().shrink(12. * s)));
        let compact = ui.available_width() < 450. * s;
        ui.horizontal(|ui| {
            for (i, name) in ["Normal", "Soft", "Drum"].iter().enumerate() {
                if controls::tab(ui, name, self.samples.bank == i).clicked() {
                    self.samples.bank = i;
                }
            }
            if !compact {
                let w = ui.available_width().min(213. * s);
                ui.add_space((ui.available_width() - w).max(0.));
                controls::search(ui, &mut self.samples.search, "Search skins", w);
            }
        });
        if compact {
            let width = ui.available_width();
            controls::search(&mut ui, &mut self.samples.search, "Search skins", width);
        }
        ui.add_space(8. * s);
        ui.horizontal_wrapped(|ui| {
            for (i, name) in LABELS.iter().enumerate() {
                if button(ui, name, self.samples.sample == i).clicked() {
                    self.samples.sample = i;
                }
            }
        });
        ui.add_space(12. * s);
        let stem = self.samples.stem();
        let needle = self.samples.search.trim().to_lowercase();
        egui::ScrollArea::vertical()
            .id_salt("sample_skins")
            .show(&mut ui, |ui| {
                for path in p.skins {
                    let Some(label) = path.file_name().and_then(|v| v.to_str()) else {
                        continue;
                    };
                    if !label.to_lowercase().contains(&needle) {
                        continue;
                    }
                    let (r, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 45. * s), Sense::hover());
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let names = self.samples.names(path);
                    let name = EXTS
                        .iter()
                        .map(|ext| format!("{stem}.{ext}"))
                        .find(|f| names.as_ref().is_ok_and(|list| list.contains(f)));
                    let tint = if name.is_some() { TEXT } else { SECONDARY };
                    let resp = ui.interact(r, ui.id().with(path), Sense::click());
                    ui.painter()
                        .rect_filled(r, 5, if resp.hovered() { CONTROL } else { RAISED });
                    let mut line = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(r.shrink(5. * s))
                            .layout(egui::Layout::right_to_left(egui::Align::Center)),
                    );
                    if let Some(file) = name {
                        let play =
                            button(&mut line, "Play", false).clicked() || resp.secondary_clicked();
                        let tip = if self.original {
                            "Play sample"
                        } else {
                            "Click to copy and listen. Right-click to listen."
                        };
                        let click = resp.on_hover_text(tip).clicked();
                        if click || play {
                            self.choose_sample(p, from_skin(path, &file), click && !play);
                        }
                    } else {
                        line.label(RichText::new("Missing").color(SECONDARY));
                    }
                    controls::caption(
                        &line,
                        line.available_rect_before_wrap().shrink(5.),
                        label,
                        13. * s,
                        tint,
                    );
                }
                if p.skins.is_empty() {
                    ui.label("Add a skin from the Skin menu or pick a sound in Files.");
                }
            });
    }
    pub(super) fn sound_inspector(&mut self, ui: &mut Ui, p: &mut Project<'_>) {
        controls::heading(ui, "Sounds", "", controls::Icon::Sounds, PINK);
        egui::ScrollArea::vertical()
            .id_salt("sample_detail")
            .show(ui, |ui| {
                section(ui, "Hit sounds");
                let s = controls::scale(ui);
                let gap = 4. * s;
                let width = ui.available_width();
                let step = width / 6.;
                for row in 0..=BANKS.len() {
                    let (r, _) = ui.allocate_exact_size(vec2(width, 30. * s), Sense::hover());
                    let cell = |col: usize| {
                        Rect::from_min_size(
                            r.min + vec2(step * col as f32, 0.),
                            vec2(step - gap, r.height()),
                        )
                    };
                    if row == 0 {
                        for (i, name) in ["Hit", "Whistle", "Finish", "Clap", "Tick"]
                            .iter()
                            .enumerate()
                        {
                            text(
                                ui.painter(),
                                cell(i + 1).center(),
                                egui::Align2::CENTER_CENTER,
                                name,
                                11. * s,
                                SECONDARY,
                            );
                        }
                        continue;
                    }
                    let b = row - 1;
                    controls::caption(ui, cell(0), BANKS[b], 11.5 * s, TEXT);
                    for (i, sample) in SAMPLES.iter().enumerate() {
                        let stem = format!("{}-{sample}", BANKS[b]);
                        let bounds = cell(i + 1);
                        let resp = ui.interact(bounds, ui.id().with(&stem), Sense::click());
                        let active = (self.samples.bank, self.samples.sample) == (b, i);
                        let changed = p.sources.sounds.0.get(&stem);
                        ui.painter().rect_filled(
                            bounds,
                            4,
                            if resp.hovered() || active {
                                CONTROL
                            } else {
                                RAISED
                            },
                        );
                        if active {
                            ui.painter().rect_stroke(
                                bounds,
                                4,
                                Stroke::new(1.3_f32, PINK),
                                egui::StrokeKind::Inside,
                            );
                        }
                        if changed.is_some() {
                            controls::icon_scaled(
                                ui.painter(),
                                bounds.center(),
                                controls::Icon::Sounds,
                                PINK,
                                s * 0.85,
                            );
                        } else {
                            ui.painter()
                                .circle_filled(bounds.center(), 1.7 * s, SECONDARY);
                        }
                        if resp
                            .on_hover_text(changed.map_or(stem.as_str(), |v| &v.file))
                            .clicked()
                        {
                            self.samples.bank = b;
                            self.samples.sample = i;
                        }
                    }
                }
                section(ui, "Files");
                let stem = self.samples.stem();
                ui.label(&stem);
                if let Some(path) = p.active_skin
                    && button(ui, "Play original", false).clicked()
                {
                    match original_sample(path, &stem) {
                        Ok(audio) => {
                            self.audition = Some(audio);
                            self.message.clear();
                        }
                        Err(error) => self.message = error,
                    }
                }
                ui.add_enabled_ui(!self.original, |ui| {
                    if let Some(sample) = p.sources.sounds.0.get(&stem) {
                        ui.add(egui::Label::new(&sample.file).truncate());
                        if button(ui, "Play", false).clicked() {
                            match sample.preview() {
                                Ok(s) => self.audition = Some(s),
                                Err(e) => self.message = e,
                            }
                        }
                        if button(ui, "Reset sound", false).clicked() {
                            p.sources.sounds.0.remove(&stem);
                        }
                    }
                    if button(ui, "Choose sound", false).clicked()
                        && let Some(file) = rfd::FileDialog::new()
                            .add_filter("Sound", &EXTS)
                            .pick_file()
                    {
                        let load = || {
                            use std::io::Read;
                            let mut data = Vec::new();
                            std::fs::File::open(&file)
                                .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut data))
                                .map_err(|e| e.to_string())?;
                            let sample = Sample::new(
                                file.file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                                    .to_string(),
                                &data,
                            )?;
                            sample.extension()?;
                            Ok(sample)
                        };
                        self.choose_sample(p, load(), true);
                    }
                });
            });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exported_draft_roundtrips_without_scorebar_or_donor() {
        use crate::{Component, ComponentData};
        use std::fs;
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().join("base");
        fs::create_dir(&base).unwrap();
        let donor = tempfile::tempdir().unwrap();
        let ini=b"[General]\r\nName: Original\r\n[Fonts]\r\nScorePrefix: score\r\nComboPrefix: score\r\n[Colours]\r\nCombo1: 1,2,3\r\n";
        fs::write(base.join("skin.ini"), ini).unwrap();
        fs::write(base.join("NORMAL-HITNORMAL.ogg"), b"superseded").unwrap();
        fs::write(donor.path().join("skin.ini"), "[Fonts]\nScoreOverlap: 5").unwrap();
        for name in [
            "score-0.png",
            "score-1.png",
            "SliderB0@2x.png",
            "sliderb1.png",
            "hitcircle1.png",
        ] {
            image::RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255]))
                .save(base.join(name))
                .unwrap();
        }
        for name in ["score-1@2x.png", "sliderb.png", "hitcircle.png"] {
            image::RgbaImage::from_pixel(12, 12, image::Rgba([4, 5, 6, 255]))
                .save(donor.path().join(name))
                .unwrap();
        }
        let mut panel = Panel::default();
        panel.remember_source(&base);
        panel.export_name = "New skin".into();
        let mut edits = Sources::default();
        for c in [
            Component::ScoreNumbers,
            Component::SliderBall,
            Component::HitCircle,
        ] {
            edits
                .components
                .apply(&ComponentData::read(donor.path(), c).unwrap())
                .unwrap();
        }
        let wav=b"RIFF,\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x08\0\0\0\0\0\0\x20\0\xe0\0\0";
        edits.sounds.0.insert(
            "normal-hitnormal".into(),
            Arc::new(Sample::new("pick.wav".into(), wav).unwrap()),
        );
        donor.close().unwrap();
        let draft: Sources = serde_json::from_slice(&serde_json::to_vec(&edits).unwrap()).unwrap();
        let dest = temp.path().join("copy.osk");
        panel.export_legacy(&base, None, &draft, &dest).unwrap();
        let mut archive = SkinArchive::open(&dest).unwrap();
        assert_eq!(
            archive
                .read_relative("normal-hitnormal.wav", 1024)
                .unwrap()
                .unwrap(),
            wav
        );
        for obsolete in [
            "normal-hitnormal.ogg",
            "sliderb0@2x.png",
            "sliderb1.png",
            "hitcircle1.png",
        ] {
            assert!(archive.read_relative(obsolete, 1024).unwrap().is_none());
        }
        assert!(original_sample(&dest, "normal-hitnormal").is_ok());
        assert!(original_sample(&dest, "drum-hitclap").is_err());
        let restored = Skin::load(&dest).unwrap();
        assert_eq!(restored.name, "New skin");
        assert_eq!(restored.score_overlap, 5.);
        assert_eq!(restored.combo_prefix, "score");
        assert_ne!(restored.combo_prefix, restored.score_prefix);
        let score = ComponentData::read(&dest, Component::ScoreNumbers).unwrap();
        assert!(score.files().iter().any(|file| file.ends_with("-0.png")));
        assert!(score.files().iter().any(|file| file.ends_with("-1@2x.png")));
        assert!(
            draft
                .components
                .matches(&ComponentData::read(&dest, Component::SliderBall).unwrap())
        );
        assert_eq!(fs::read(base.join("skin.ini")).unwrap(), ini);
        assert!(panel.export_legacy(&base, None, &draft, &dest).is_err());
        fs::write(base.join("change.txt"), b"changed").unwrap();
        let stale = temp.path().join("stale.osk");
        assert!(panel.export_legacy(&base, None, &draft, &stale).is_err());
        assert!(!stale.exists());
    }

    #[test]
    fn rejects_invalid_sample_and_slot() {
        assert!(Sample::new("bad.wav".into(), b"noise").is_err());
        let mut edits = SoundEdits::default();
        edits.0.insert(
            "../name".into(),
            Arc::new(Sample {
                file: "x.wav".into(),
                payload: String::new(),
            }),
        );
        assert!(edits.install(&mut Skin::default()).is_err());
    }
}
