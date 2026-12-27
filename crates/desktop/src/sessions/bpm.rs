use super::*;
pub(super) struct Tempo {
    index: usize,
    revision: u64,
    hash: blake3::Hash,
    original: Setup,
    ar: f64,
    sections: Vec<(f64, f64)>,
    section: usize,
    keep: bool,
}
/// The tempo of the selected difficulty, before any target.
pub(crate) struct Known {
    pub reference: f64,
    /// It has several, to choose from in the dialog.
    pub changes: bool,
    tempo: Tempo,
}
pub(crate) struct Pace {
    pub rate: f64,
    /// The approach rate that is felt, when it is kept.
    pub ar: Option<f64>,
}
impl Known {
    pub fn at(&self, target: &str) -> Result<Pace, String> {
        let (setup, ar) = self.tempo.preview(target)?;
        Ok(Pace {
            rate: setup.rate(),
            ar,
        })
    }
}
fn number(input: &str) -> Option<f64> {
    input
        .trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v > 0.)
}
fn args(input: &str) -> Result<(String, bool), String> {
    let mut keep = false;
    let mut target = String::new();
    for token in input.split_whitespace() {
        if !keep && token.eq_ignore_ascii_case("--keep-ar") {
            keep = true;
        } else if target.is_empty() && number(token).is_some() {
            target = token.into();
        } else {
            return Err("Usage: /bpm [positive target] [--keep-ar]".into());
        }
    }
    Ok((target, keep))
}
fn source(app: &App) -> Result<Vec<u8>, String> {
    use crate::mode_index::Source;
    let index = if app.modes.active() {
        match app.modes.source().ok_or("Select a difficulty first.")? {
            Source::Native(entry) => return entry.read(),
            Source::Convert(i) => *i,
        }
    } else {
        app.selected
    };
    let mut bytes = vec![];
    File::open(app.lib.source(index)?)
        .and_then(|f| f.take(8_000_001).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() > 8_000_000 {
        return Err("Beatmap exceeds the timing preview limit.".into());
    }
    if app.modes.active()
        && app.browser_library().ids.get(app.browser_selected())
            != Some(&blake3::hash(&bytes).to_hex().to_string())
    {
        return Err("Beatmap changed. Refresh the list.".into());
    }
    Ok(bytes)
}
impl App {
    pub(crate) fn bpm_command(&mut self, input: &str) -> Result<(), String> {
        let (target, keep) = args(input)?;
        let tempo = self.read_tempo(keep)?;
        self.open_session_task(Task::Tempo(tempo), target);
        Ok(())
    }
    /// For the search, which shows the result of each target typed.
    pub(crate) fn tempo_of(&self, keep: bool) -> Result<Known, String> {
        let tempo = self.read_tempo(keep)?;
        Ok(Known {
            reference: tempo.sections[tempo.section].1,
            changes: tempo.sections.len() > 1,
            tempo,
        })
    }
    pub(crate) fn set_tempo(&mut self, input: &str) -> Result<(), String> {
        let (target, keep) = args(input)?;
        self.read_tempo(keep)?.apply(self, &target)
    }
    fn read_tempo(&self, keep: bool) -> Result<Tempo, String> {
        self.ready_for_session()?;
        if keep && self.modes.active() {
            return Err("Keeping approach rate is only available in osu!standard.".into());
        }
        let bytes = source(self)?;
        let map = rosu_pp::Beatmap::from_bytes(&bytes).map_err(|e| e.to_string())?;
        let reference = map.bpm();
        let mut sections: Vec<_> = map
            .timing_points
            .iter()
            .map(|p| (p.time, p.bpm()))
            .filter(|(t, b)| t.is_finite() && b.is_finite() && *b > 0.)
            .collect();
        if sections.is_empty() {
            return Err("No timing data available for this difficulty.".into());
        }
        if sections.iter().all(|p| p.1 == sections[0].1) {
            sections.truncate(1);
        }
        let section = sections
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| (a.1 - reference).abs().total_cmp(&(b.1 - reference).abs()))
            .map_or(0, |(i, _)| i);
        Ok(Tempo {
            index: self.browser_selected(),
            revision: self.browser_revision(),
            hash: blake3::hash(&bytes),
            original: Setup::current(self),
            ar: map.ar as f64,
            sections,
            section,
            keep,
        })
    }
}
fn preempt(ar: f64) -> f64 {
    (1200. - (ar - 5.) * if ar > 5. { 150. } else { 120. }).trunc()
}
fn inverse(ms: f64) -> f64 {
    5. + (1200. - ms) / if ms < 1200. { 150. } else { 120. }
}
fn build(
    original: &PlayConfig,
    reference: f64,
    target: f64,
    keep: Option<f64>,
) -> Result<(PlayConfig, Option<f64>), String> {
    original.validate()?;
    if !reference.is_finite() || reference <= 0. || !target.is_finite() || target <= 0. {
        return Err("Enter a positive target BPM.".into());
    }
    let rate = (target / reference * 100.).round() / 100.;
    if !(0.5..=2.).contains(&rate) {
        return Err("Choose a target between 0.50× and 2.00×.".into());
    }
    let mut config = original.clone();
    for m in ["DT", "HT", "NC", "DC"] {
        if config.active(m) {
            config.toggle(m);
        }
    }
    if rate != 1. {
        let code = if rate > 1. { "DT" } else { "HT" };
        config.parameters.entry(code.into()).or_default();
        config.mods |= if rate > 1. {
            ritsu_contracts::mods::DT
        } else {
            ritsu_contracts::mods::HT
        };
        config.set_value(code, "speed_change", rate);
    }
    let mut effective = None;
    if let Some(ar) = keep {
        let ms = preempt(ar.clamp(0., 10.)) * rate;
        let factor = if config.active("HFR") { 0.5 } else { 1. };
        let mut adjusted = (inverse(ms) / factor) as f32;
        if !(0.0..=10.).contains(&adjusted) {
            return Err("Keeping AR would exceed Difficulty Adjust limits (0–10).".into());
        }
        if preempt(adjusted as f64 * factor) < ms.floor() && adjusted > 0. {
            adjusted = adjusted.next_down();
        }
        config.parameters.entry("DA".into()).or_default();
        config.set_value("DA", "AR", adjusted as f64);
        effective = Some(inverse(preempt(adjusted as f64 * factor) / rate));
    }
    config.validate()?;
    Ok((config, effective))
}
impl Tempo {
    fn preview(&self, text: &str) -> Result<(Setup, Option<f64>), String> {
        let reference = self.sections[self.section].1;
        let target = number(text).ok_or("Enter a positive target BPM.")?;
        match &self.original {
            Setup::Standard(config) => {
                build(config, reference, target, self.keep.then_some(self.ar))
                    .map(|(cfg, ar)| (Setup::Standard(cfg), ar))
            }
            Setup::Mode {
                mode,
                mods,
                converted,
                keys,
                ..
            } => {
                let rate = (target / reference * 100.).round() / 100.;
                let bits = crate::mode_launch::speed_bits(*mods, rate);
                ritsu_contracts::mods::validate_native_rate(bits, rate)?;
                let setup = Setup::Mode {
                    mode: *mode,
                    mods: bits,
                    rate: (rate != ritsu_contracts::mods::native_rate(bits)).then_some(rate),
                    converted: *converted,
                    keys: *keys,
                };
                setup.validate()?;
                Ok((setup, None))
            }
        }
    }
    pub(super) fn controls(
        &mut self,
        ui: &mut egui::Ui,
        text: &mut String,
        focus: bool,
        confirm: &mut bool,
    ) -> bool {
        if self.sections.len() > 1 {
            egui::ComboBox::from_id_salt("tempo_section").show_index(
                ui,
                &mut self.section,
                self.sections.len(),
                |i| {
                    let (time, bpm) = self.sections[i];
                    let secs = (time.max(0.) / 1000.) as usize;
                    format!("{:02}:{:02} · {bpm:.2} BPM", secs / 60, secs % 60)
                },
            );
        } else {
            ui.label(ritsu_lang::fill(
                "session.reference",
                &[("bpm", &format!("{:.2}", self.sections[0].1))],
            ));
        }
        let input = ui.add(
            egui::TextEdit::singleline(text)
                .hint_text(ritsu_lang::tr("session.target"))
                .char_limit(32),
        );
        if focus {
            input.request_focus();
        }
        *confirm = input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if matches!(self.original, Setup::Standard(_)) {
            ritsu_client::controls::checkbox(ui, &mut self.keep, ritsu_lang::tr("session.keep"));
        } else {
            ui.horizontal_wrapped(|ui| {
                for rate in [0.75, 1., 1.5] {
                    let bpm = self.sections[self.section].1 * rate;
                    if ui.button(format!("{rate:.2}× · {bpm:.2}")).clicked() {
                        *text = bpm.to_string();
                    }
                }
            });
        }
        match self.preview(text) {
            Ok((cfg, ar)) => {
                let rate = cfg.rate();
                let bpm = rate * self.sections[self.section].1;
                let two = |v: f64| format!("{v:.2}");
                let (bpm, rate) = (two(bpm), two(rate));
                ui.strong(match ar {
                    Some(ar) => ritsu_lang::fill(
                        "session.result_ar",
                        &[("bpm", &bpm), ("rate", &rate), ("ar", &two(ar))],
                    ),
                    None => ritsu_lang::fill("session.result", &[("bpm", &bpm), ("rate", &rate)]),
                });
                true
            }
            Err(e) => {
                ui.weak(ritsu_lang::said(&e));
                false
            }
        }
    }
    pub(super) fn apply(&self, app: &mut App, text: &str) -> Result<(), String> {
        if self.index != app.browser_selected()
            || self.revision != app.browser_revision()
            || self.original != Setup::current(app)
            || blake3::hash(&source(app)?) != self.hash
        {
            return Err("The map or mods changed. Reopen this dialog.".into());
        }
        let (config, _) = self.preview(text)?;
        match config {
            Setup::Mode { mods, rate, .. } => {
                app.set_mode_rate(rate.unwrap_or_else(|| ritsu_contracts::mods::native_rate(mods)))?
            }
            Setup::Standard(_) => config.apply(app)?,
        }
        app.ui.note("Playback rate updated".into());
        Ok(())
    }
}
#[test]
fn target_uses_selected_native_or_conversion_and_rechecks_mode() {
    use ritsu_contracts::mods::{HD, HT, NC};
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(dir.path().into(), None).unwrap();
    let source = app.lib.source(0).unwrap();
    let native = source.with_file_name("session-native.osu");
    std::fs::write(
        &native,
        std::fs::read_to_string(&source)
            .unwrap()
            .replace("Mode: 0", "Mode: 1")
            .replace("Title:", "Title:NativeFixture "),
    )
    .unwrap();
    app.native_folder = Some(native.parent().unwrap().to_owned());
    app.switch_mode(Ruleset::Taiko).unwrap();
    app.set_mode_bits(HD | NC);
    assert!(app.bpm_command("").is_err());
    let start = std::time::Instant::now();
    while app.modes.source().is_none() {
        app.tick_mode_index().unwrap();
        assert!(start.elapsed().as_secs() < 30);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(app.bpm_command("--keep-ar").is_err());
    let mut audio = crate::Audio::default();
    let mut selected = |app: &mut App, path: &Path| {
        let i = app
            .browser_library()
            .files
            .iter()
            .position(|p| p == path)
            .unwrap();
        app.mode_action(crate::Action::Select(i), &mut audio)
            .unwrap();
        app.bpm_command("").unwrap();
        let Some(Task::Tempo(t)) = app.sessions.task.take() else {
            panic!()
        };
        assert_eq!(t.hash, blake3::hash(&std::fs::read(path).unwrap()));
        t
    };
    let conversion = selected(&mut app, &source);
    let native = selected(&mut app, &native);
    let reference = native.sections[native.section].1;
    let target = (reference * 0.75).to_string();
    assert!(conversion.apply(&mut app, &target).is_err());
    assert!(native
        .apply(&mut app, &(reference * 2.25).to_string())
        .is_err());
    assert_eq!(app.mode_bits(), HD | NC);
    native.apply(&mut app, &target).unwrap();
    assert_eq!(app.mode_bits(), HD | HT);
    app.switch_mode(Ruleset::Catch).unwrap();
    assert!(native.apply(&mut app, &target).is_err());
    assert_eq!(app.mode_bits(), 0);
}

#[test]
fn target_replaces_speed_preserves_other_settings_and_checks_conflicts() {
    use ritsu_contracts::mods::*;
    let base = PlayConfig::standard(NC | HD);
    let (cfg, ar) = build(&base, 120., 149.9, Some(9.)).unwrap();
    assert_eq!(cfg.mods, DT | HD);
    assert_eq!(cfg.rate(), 1.25);
    assert!((ar.unwrap() - 9.).abs() < 0.01);
    assert_eq!(build(&base, 120., 120., None).unwrap().0.mods, HD);
    assert_eq!(build(&base, 120., 90., None).unwrap().0.mods, HT | HD);
    assert!(build(&base, 120., 300., None).is_err());
    assert!(build(&base, 120., 60., Some(10.)).is_err());
    assert!(build(&PlayConfig::standard(HR), 120., 130., Some(7.)).is_err());
    assert!(args("--keep-ar 180,5").unwrap().1);
    for input in ["NaN", "-1", "1 2", "--keep-ar --keep-ar"] {
        assert!(args(input).is_err());
    }
}
