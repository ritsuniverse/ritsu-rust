use super::{difficulty, profiles, App, Context};
use ritsu_contracts::{
    profiles::{Play, PlayConfig},
    Difficulty,
};
use rosu_pp::{any::DifficultyAttributes, osu::OsuDifficultyAttributes, Beatmap};
use std::io::Read;

pub(super) struct Panel {
    title: String,
    config: PlayConfig,
    attrs: OsuDifficultyAttributes,
    info: Difficulty,
    scores: Vec<Play>,
    simulate: bool,
    compare: bool,
    accuracy: f64,
    combo: u32,
    misses: u32,
}

impl Panel {
    fn load(app: &App, simulate: bool, compare: bool) -> Result<Self, String> {
        let i = app.selected;
        let path = app.lib.source(i)?;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(8_000_001).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes.len() > 8_000_000 {
            return Err("Difficulty exceeds the local calculator limit".into());
        }
        let id = blake3::hash(&bytes).to_hex().to_string();
        let mut map = Beatmap::from_bytes(&bytes).map_err(|e| e.to_string())?;
        let config = app.config.clone();
        difficulty::apply_stats(&mut map, &config);
        let DifficultyAttributes::Osu(attrs) = rosu_pp::Difficulty::new()
            .mods(config.mods)
            .clock_rate(config.rate())
            .checked_calculate(&map)
            .map_err(|_| "Cannot calculate this map")?
        else {
            return Err("Select an osu!standard difficulty".into());
        };
        let info = difficulty::from_attributes(&map, &config, -1., attrs.clone())
            .ok_or("Missing map attributes")?;
        let mut scores = profiles::read(&app.lib.dir)?.plays;
        scores.retain(|p| p.map == id);
        scores.sort_by_key(|p| std::cmp::Reverse(p.unix_seconds));
        let m = &app.lib.maps[i];
        Ok(Self {
            title: format!("{} — {} [{}]", m.artist, m.title, m.version),
            config,
            attrs,
            combo: info.max_combo,
            info,
            scores,
            simulate,
            compare,
            accuracy: 100.,
            misses: 0,
        })
    }
    fn estimate(&self) -> Option<f64> {
        if !self.config.supports_pp() {
            return None;
        }
        self.attrs
            .clone()
            .performance()
            .mods(self.config.mods)
            .clock_rate(self.config.rate())
            .lazer(true)
            .accuracy(self.accuracy)
            .misses(self.misses)
            .combo(self.combo)
            .calculate()
            .ok()
            .map(|p| p.pp)
            .filter(|pp| pp.is_finite())
    }
    fn show(&mut self, ui: &mut egui::Ui) {
        ui.heading(&self.title);
        let d = &self.info;
        ui.label(format!(
            "{:.2} ★    {:.1} BPM    {}×    {}",
            d.stars,
            d.bpm,
            d.max_combo,
            pp(d.max_pp)
        ));
        ui.label(format!(
            "CS {:.1}   AR {:.1}   OD {:.1}   HP {:.1}   Rate {:.2}×",
            d.cs, d.ar, d.od, d.hp, d.clock_rate
        ));
        ui.label(ritsu_lang::fill(
            "analysis.objects",
            &[
                ("circles", &d.circles),
                ("sliders", &d.sliders),
                ("spinners", &d.spinners),
            ],
        ));
        ui.horizontal_wrapped(|ui| {
            ui.toggle_value(&mut self.simulate, ritsu_lang::tr("analysis.simulate"));
            ui.toggle_value(&mut self.compare, ritsu_lang::tr("analysis.compare"));
        });
        if self.simulate {
            ui.separator();
            let count = (d.circles + d.sliders + d.spinners) as u32;
            ui.add(
                egui::Slider::new(&mut self.misses, 0..=count).text(ritsu_lang::tr("results.miss")),
            );
            let limit = d.max_combo.saturating_sub(self.misses);
            self.combo = self.combo.min(limit);
            ui.add(
                egui::Slider::new(&mut self.combo, 0..=limit).text(ritsu_lang::tr("rule.combo")),
            );
            let max = 100. * count.saturating_sub(self.misses) as f64 / count.max(1) as f64;
            self.accuracy = self.accuracy.min(max);
            ui.add(
                egui::Slider::new(&mut self.accuracy, 0.0..=max)
                    .fixed_decimals(2)
                    .text(ritsu_lang::tr("analysis.target")),
            );
            ui.heading(pp(self.estimate()));
            ui.weak(ritsu_lang::tr("analysis.estimate"));
        }
        if self.compare {
            ui.separator();
            ui.label(ritsu_lang::fill(
                "analysis.plays",
                &[("n", &self.scores.len())],
            ));
            if self.scores.is_empty() {
                ui.weak(ritsu_lang::tr("analysis.none"));
            }
            egui::ScrollArea::vertical().max_height(225.).show_rows(
                ui,
                22.,
                self.scores.len(),
                |ui, range| {
                    for i in range {
                        let s = &self.scores[i];
                        let line = format!(
                            "#{}   {}   {:.2}%   {}×   {} miss   {}",
                            i + 1,
                            s.score,
                            s.accuracy,
                            s.combo,
                            s.misses,
                            pp(s.pp)
                        );
                        if ui
                            .selectable_label(false, line)
                            .on_hover_text(ritsu_lang::tr("other.analysis_tip"))
                            .clicked()
                        {
                            self.accuracy = s.accuracy;
                            self.combo = s.combo;
                            self.misses = s.misses;
                            self.simulate = true;
                        }
                    }
                },
            );
        }
    }
}
fn pp(value: Option<f64>) -> String {
    value.map_or_else(|| "PP unavailable".into(), |v| format!("{v:.2} pp"))
}
impl App {
    pub(super) fn open_analysis(&mut self, simulate: bool, compare: bool) {
        match Panel::load(self, simulate, compare) {
            Ok(p) => self.analysis = Some(p),
            Err(e) => self.ui.warn(e),
        }
    }
    pub(super) fn analysis_frame(&mut self, ctx: &Context) {
        let mut open = true;
        egui::Window::new(ritsu_lang::tr("analysis.title"))
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .collapsible(false)
            .open(&mut open)
            .vscroll(true)
            .show(ctx, |ui| self.analysis.as_mut().unwrap().show(ui));
        if !open || ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.analysis = None;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn perfect_simulation_matches_rating_and_is_read_only() {
        let tmp = tempfile::tempdir().unwrap();
        let app = App::new(tmp.path().to_owned(), None).unwrap();
        let mut panel = Panel::load(&app, true, true).unwrap();
        let perfect = panel.info.max_pp.unwrap();
        assert!((perfect - panel.estimate().unwrap()).abs() < 1e-6);
        panel.accuracy = 80.;
        panel.combo = 1;
        panel.misses = 1;
        assert!(panel.estimate().unwrap() <= perfect);
        assert!(!tmp.path().join(profiles::HISTORY).exists());
    }
}
