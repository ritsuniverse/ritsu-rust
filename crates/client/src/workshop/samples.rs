//! Sounds of the skin, and the ones the player puts in their place. They are
//! copied into the changes: the skin keeps its files.
use super::*;
use crate::{SkinArchive, bench::Column};
use base64::{Engine, engine::general_purpose::STANDARD};
use ritsu_framework::{
    Audition,
    ui::{
        kit::{self, Button},
        press,
    },
};
use std::{collections::BTreeMap, sync::Arc};
const BANKS: [&str; 3] = ["normal", "soft", "drum"];
const SAMPLES: [&str; 6] = [
    "hitnormal",
    "hitwhistle",
    "hitfinish",
    "hitclap",
    "slidertick",
    "sliderslide",
];
const OTHERS: [&str; 3] = ["spinnerspin", "spinnerbonus", "combobreak"];
const EXTS: [&str; 3] = ["wav", "ogg", "mp3"];
const LIMIT: u64 = 2 * 1024 * 1024;

pub(super) fn slots() -> impl Iterator<Item = String> {
    let hits = BANKS
        .iter()
        .flat_map(|bank| SAMPLES.iter().map(move |s| format!("{bank}-{s}")));
    hits.chain(OTHERS.iter().map(|s| (*s).to_owned()))
}
pub(super) fn known(stem: &str) -> bool {
    slots().any(|slot| slot == stem)
}
fn sample_name(sample: &str) -> &'static str {
    tr(match sample {
        "hitnormal" => "skin.sound.normal",
        "hitwhistle" => "skin.sound.whistle",
        "hitfinish" => "skin.sound.finish",
        "hitclap" => "skin.sound.clap",
        "slidertick" => "skin.sound.tick",
        "sliderslide" => "skin.sound.slide",
        "spinnerspin" => "skin.sound.spin",
        "spinnerbonus" => "skin.sound.bonus",
        _ => "skin.sound.break",
    })
}
fn bank_name(bank: &str) -> &'static str {
    tr(match bank {
        "normal" => "skin.sound.bank_normal",
        "soft" => "skin.sound.bank_soft",
        _ => "skin.sound.bank_drum",
    })
}
/// Soft · Clap
pub(super) fn title(stem: &str) -> String {
    match stem.split_once('-') {
        Some((bank, sample)) => format!("{} · {}", bank_name(bank), sample_name(sample)),
        None => sample_name(stem).to_owned(),
    }
}

/// Not the sound itself: a picture that is the same each time for a skin.
pub(super) fn bars(p: &egui::Painter, area: Rect, name: &str, u: f32) {
    let mut seed = name
        .bytes()
        .fold(7u32, |seed, b| seed.wrapping_mul(31).wrapping_add(b.into()));
    let count = 22;
    let step = area.width() * 0.8 / count as f32;
    for i in 0..count {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let random = 0.15 + 0.85 * (seed >> 16) as f32 / 65_535.;
        let shape = (std::f32::consts::PI * (i as f32 + 1.) / (count as f32 + 1.)).sin();
        let high = area.height() * 0.8 * random * shape;
        let x = area.left() + area.width() * 0.1 + step * (i as f32 + 0.5);
        let bar = Rect::from_center_size(
            pos2(x, area.center().y),
            vec2(0.5 * step, high.max(0.3 * u)),
        );
        p.rect_filled(bar, 0.2 * u, LILAC);
    }
}
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Sample {
    file: String,
    payload: String,
    /// The skin it was taken from.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    from: String,
}
impl Sample {
    fn new(file: String, bytes: &[u8]) -> Result<Self, String> {
        let _ = Audition::decode(bytes, Path::new(&file))?;
        Ok(Self {
            file,
            payload: STANDARD.encode(bytes),
            from: String::new(),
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
    pub(super) fn len(&self) -> usize {
        self.0.len()
    }
    /// Whether every sound that was changed is the one of this skin.
    pub(super) fn all_from(&self, skin: &str) -> bool {
        !self.0.is_empty() && self.0.values().all(|sample| sample.from == skin)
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
            if !known(stem) {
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

/// The sound that is being looked at.
pub(super) struct Library {
    at: String,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            at: "soft-hitclap".into(),
        }
    }
}
impl Library {
    pub(super) fn name(&self) -> String {
        title(&self.at)
    }
}

/// The file of a sound in a skin.
fn find(source: &mut SkinArchive, stem: &str) -> Result<Option<(String, Vec<u8>)>, String> {
    for ext in EXTS {
        let file = format!("{stem}.{ext}");
        if let Some(bytes) = source.read_relative(&file, LIMIT)? {
            return Ok(Some((file, bytes)));
        }
    }
    Ok(None)
}
fn original_sample(path: &Path, stem: &str) -> Result<Audition, String> {
    let (file, bytes) = find(&mut SkinArchive::open(path)?, stem)?
        .ok_or_else(|| ritsu_lang::fill("skin.sound.none", &[("name", &title(stem))]))?;
    Audition::decode(&bytes, Path::new(&file))
}

impl Panel {
    /// One sound of another skin.
    pub(super) fn take_sound(&mut self, p: &mut Project<'_>, path: &Path, name: &str) {
        let stem = self.samples.at.clone();
        let read = || {
            let (file, bytes) = find(&mut SkinArchive::open(path)?, &stem)?
                .ok_or_else(|| ritsu_lang::fill("skin.sound.none", &[("name", &title(&stem))]))?;
            let mut sample = Sample::new(file, &bytes)?;
            sample.from = name.to_owned();
            Ok(sample)
        };
        self.put(p, stem.clone(), read());
    }
    /// All the ones it has.
    pub(super) fn take_sounds(&mut self, p: &mut Project<'_>, path: &Path, name: &str) {
        let read = || {
            let mut source = SkinArchive::open(path)?;
            let mut all = BTreeMap::new();
            for stem in slots() {
                let Some((file, bytes)) = find(&mut source, &stem)? else {
                    continue;
                };
                // Many skins mute a sound with an empty file.
                let Ok(mut sample) = Sample::new(file, &bytes) else {
                    continue;
                };
                sample.from = name.to_owned();
                all.insert(stem, Arc::new(sample));
            }
            Ok::<_, String>(all)
        };
        match read() {
            Ok(all) if all.is_empty() => self.message = tr("skin.sound.empty").to_owned(),
            Ok(all) => {
                let first = all.get(&self.samples.at).or_else(|| all.values().next());
                self.audition = first.and_then(|sample| sample.preview().ok());
                p.sources.sounds = SoundEdits(all);
            }
            Err(why) => self.message = why,
        }
    }
    pub(super) fn take_file(&mut self, p: &mut Project<'_>, file: &Path, stem: &str) {
        let read = || {
            use std::io::Read;
            let mut data = Vec::new();
            std::fs::File::open(file)
                .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut data))
                .map_err(|e| e.to_string())?;
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            let sample = Sample::new(name.into_owned(), &data)?;
            sample.extension()?;
            Ok(sample)
        };
        self.samples.at = stem.to_owned();
        self.put(p, stem.to_owned(), read());
    }
    fn put(&mut self, p: &mut Project<'_>, stem: String, sample: Result<Sample, String>) {
        match sample.and_then(|sample| Ok((sample.preview()?, sample))) {
            Ok((heard, sample)) => {
                self.audition = Some(heard);
                p.sources.sounds.0.insert(stem, Arc::new(sample));
            }
            Err(why) => self.message = why,
        }
    }

    pub(super) fn sounds(&mut self, ui: &mut Ui, p: &mut Project<'_>, column: &mut Column) {
        let u = column.u;
        settings::part(ui, column, tr("skin.sound.hits"));
        let gap = 0.6 * u;
        let first = 8.4 * u;
        let wide = (column.width - first) / 3.;
        let small = Label::new(1.45 * u, SECONDARY);
        let head = column.next(2.4, 0.4);
        for (i, bank) in BANKS.iter().enumerate() {
            let left = head.left() + first + wide * i as f32;
            let cell = Rect::from_min_size(pos2(left, head.top()), vec2(wide - gap, head.height()));
            small.paint(
                ui.painter(),
                Region::new(cell),
                Align2::CENTER_CENTER,
                bank_name(bank),
            );
        }
        for sample in SAMPLES {
            let line = column.next(4.2, 0.6);
            let name = Region::new(line.with_max_x(line.left() + first - gap));
            small.paint(ui.painter(), name, Align2::LEFT_CENTER, sample_name(sample));
            for (i, bank) in BANKS.iter().enumerate() {
                let left = line.left() + first + wide * i as f32;
                let cell =
                    Rect::from_min_size(pos2(left, line.top()), vec2(wide - gap, line.height()));
                self.sound(ui, p, cell, u, &format!("{bank}-{sample}"));
            }
        }
        settings::part(ui, column, tr("skin.sound.others"));
        let names = column.next(2.4, 0.2);
        let line = column.next(4.2, 1.4);
        let wide = (column.width + gap) / 3.;
        for (i, stem) in OTHERS.into_iter().enumerate() {
            let left = line.left() + wide * i as f32;
            let place = |line: Rect| {
                Rect::from_min_size(pos2(left, line.top()), vec2(wide - gap, line.height()))
            };
            let name = Region::new(place(names));
            small.paint(ui.painter(), name, Align2::LEFT_CENTER, sample_name(stem));
            self.sound(ui, p, place(line), u, stem);
        }
        self.sound_card(ui, p, column);
    }

    fn sound(&mut self, ui: &Ui, p: &Project<'_>, cell: Rect, u: f32, stem: &str) {
        let own = p.sources.sounds.0.get(stem);
        let on = self.samples.at == stem;
        let shape = Plate::new(SURFACE).rounded(0.6 * u);
        let hit = press(ui, Id::new(("skin-sound", stem)), &shape, cell);
        let painter = ui.painter();
        let (fill, ink) = if own.is_some() {
            (PINK, bench::WINE)
        } else {
            (SURFACE.lerp_to_gamma(CONTROL, hit.hover), SECONDARY)
        };
        Plate::new(fill)
            .rounded(0.6 * u)
            .paint(painter, Region::new(cell));
        drawing::NOTE.paint(painter, cell.center(), 2. * u, ink, 0.);
        if on {
            shape
                .ring(0.3 * u, Color32::WHITE)
                .paint(painter, Region::new(cell));
        }
        hit.ring(painter, shape, cell, u);
        kit::tip(ui, &hit, u, &title(stem));
        if hit.clicked {
            self.samples.at = stem.to_owned();
            self.hear(p);
        }
    }
    /// The sound that is looked at, as it is now.
    fn hear(&mut self, p: &Project<'_>) {
        let stem = &self.samples.at;
        let heard = match (p.sources.sounds.0.get(stem), p.active_skin) {
            (Some(sample), _) => sample.preview(),
            (None, Some(path)) => original_sample(path, stem),
            // Ritsu's own sounds are not files.
            (None, None) => Err(tr("skin.sound.own").to_owned()),
        };
        match heard {
            Ok(sample) => self.audition = Some(sample),
            Err(why) => self.message = why,
        }
    }

    fn sound_card(&mut self, ui: &mut Ui, p: &mut Project<'_>, column: &mut Column) {
        let u = column.u;
        let stem = self.samples.at.clone();
        let area = column.next(11.4, 0.6);
        Plate::new(SURFACE)
            .rounded(0.9 * u)
            .paint(ui.painter(), Region::new(area));
        let inner = area.shrink2(vec2(1.4 * u, 1.2 * u));
        let own = p.sources.sounds.0.get(&stem);
        let name = Label::new(1.7 * u, TEXT).bold();
        name.at(ui.painter(), inner.min, Align2::LEFT_TOP, &title(&stem));
        let note = match own {
            Some(sample) if !sample.from.is_empty() => {
                ritsu_lang::fill("skin.sound.from", &[("name", &sample.from)])
            }
            Some(sample) => sample.file.clone(),
            None => tr("skin.from_skin").to_owned(),
        };
        let small = Region::new(Rect::from_min_size(
            inner.min + vec2(0., 2.2 * u),
            vec2(inner.width(), 2.4 * u),
        ));
        Label::new(1.5 * u, SECONDARY).paint(ui.painter(), small, Align2::LEFT_CENTER, &note);
        let changed = own.is_some();
        let label = Label::new(1.7 * u, TEXT).bold();
        let mut x = inner.left();
        for (i, text) in [tr("skin.play"), tr("skin.choose")].into_iter().enumerate() {
            let width = label.measure(ui.ctx(), text).x + 3. * u;
            let cell = Rect::from_min_size(pos2(x, inner.bottom() - 3.6 * u), vec2(width, 3.6 * u));
            x += width + 0.8 * u;
            let button = Button::new(text, Tone::Normal);
            if !button
                .show(ui, Id::new(("skin-sound-do", i)), cell, u)
                .clicked
            {
                continue;
            }
            if i == 0 {
                self.hear(p);
            } else if let Some(file) = rfd::FileDialog::new()
                .add_filter("Sound", &EXTS)
                .pick_file()
            {
                self.take_file(p, &file, &stem);
            }
        }
        let right = pos2(inner.right(), inner.bottom() - 1.8 * u);
        if changed && kit::reset(ui, Id::new("skin-sound-reset"), right, u) {
            p.sources.sounds.0.remove(&stem);
        }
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
                from: String::new(),
            }),
        );
        assert!(edits.install(&mut Skin::default()).is_err());
    }
}
