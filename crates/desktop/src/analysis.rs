//! The calculator: what a play would give, from its numbers and its mods.
use super::{difficulty, App, Context, Layer, Screen};
use ritsu_contracts::{
    profiles::{PlayConfig, Timing},
    simulation::{Change, Limits, Part, Simulation},
    Difficulty, Stats,
};
use rosu_pp::{any::DifficultyAttributes, osu::OsuDifficultyAttributes, Beatmap};
use std::{io::Read, sync::Arc, thread::JoinHandle};

struct Rated {
    config: PlayConfig,
    attrs: OsuDifficultyAttributes,
    info: Difficulty,
}

pub(super) struct Panel {
    pub sim: Simulation,
    /// The scores of the difficulty are over it.
    listed: bool,
    bytes: Arc<Vec<u8>>,
    rated: Rated,
    /// The difficulty with other mods.
    job: Option<JoinHandle<Result<Rated, String>>>,
}

fn rate(bytes: &[u8], config: PlayConfig) -> Result<Rated, String> {
    let mut map = Beatmap::from_bytes(bytes).map_err(|e| e.to_string())?;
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
    Ok(Rated {
        config,
        attrs,
        info,
    })
}

impl Rated {
    fn pp(&self, s: &Stats) -> Option<f64> {
        if !self.config.supports_pp() {
            return None;
        }
        self.attrs
            .clone()
            .performance()
            .mods(self.config.mods)
            .clock_rate(self.config.rate())
            .lazer(true)
            .combo(s.max_combo)
            .n300(s.n300)
            .n100(s.n100)
            .n50(s.n50)
            .misses(s.misses)
            .large_tick_hits(s.tick_hits)
            .slider_end_hits(s.tail_hits)
            .calculate()
            .ok()
            .map(|p| p.pp)
            .filter(|pp| pp.is_finite())
    }
}

impl Panel {
    fn load(app: &App, config: PlayConfig) -> Result<Self, String> {
        let path = app.lib.source(app.selected)?;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(8_000_001).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes.len() > 8_000_000 {
            return Err("Difficulty exceeds the local calculator limit".into());
        }
        let rated = rate(&bytes, config.clone())?;
        let mut sim = Simulation {
            config,
            limits: Limits {
                objects: rated.attrs.n_circles + rated.attrs.n_sliders + rated.attrs.n_spinners,
                combo: rated.info.max_combo,
                ticks: rated.attrs.n_large_ticks,
                ends: rated.attrs.n_sliders,
            },
            ..Default::default()
        };
        sim.perfect();
        let mut panel = Self {
            sim,
            listed: false,
            bytes: bytes.into(),
            rated,
            job: None,
        };
        panel.work_out();
        Ok(panel)
    }

    fn work_out(&mut self) {
        // The pp wait for the difficulty of the new mods.
        if self.rated.config != self.sim.config {
            self.sim.pp = None;
            return;
        }
        self.sim.stars = self.rated.info.stars;
        self.sim.full = self.rated.info.max_pp;
        self.sim.pp = match &self.sim.from {
            Some((_, pp @ Some(_))) if !self.sim.changed => *pp,
            _ => self.rated.pp(&self.sim.stats),
        };
    }

    /// Starts from a real play of the difficulty.
    fn start_from(&mut self, stats: Stats, pp: Option<f64>, timing: Option<Timing>) {
        let pp = pp.or_else(|| self.rated.pp(&stats));
        self.sim.timing = timing;
        self.sim.from = Some((stats, pp));
        self.sim.reset();
        self.work_out();
    }

    fn rate_again(&mut self) {
        self.poll();
        if self.job.is_none() && self.rated.config != self.sim.config {
            let (bytes, config) = (self.bytes.clone(), self.sim.config.clone());
            self.job = Some(std::thread::spawn(move || rate(&bytes, config)));
        }
    }

    /// True while something is still worked out.
    fn poll(&mut self) -> bool {
        if self.job.as_ref().is_some_and(|job| job.is_finished()) {
            if let Ok(Ok(rated)) = self.job.take().unwrap().join() {
                self.sim.limits.combo = rated.info.max_combo;
                self.rated = rated;
                self.work_out();
            }
        }
        self.job.is_some()
    }

    fn change(&mut self, change: Change) {
        match change {
            Change::Set(Part::Pp, _) if self.rated.config != self.sim.config => {}
            Change::Set(Part::Pp, value) => {
                let rated = &self.rated;
                self.sim.aim_pp(value, |stats| rated.pp(stats));
            }
            Change::Set(part, value) => self.sim.set(part, value),
            Change::Mod(bit) => self.sim.toggle(bit),
            Change::NoMods => self.sim.no_mods(),
            Change::Reset => self.sim.reset(),
            Change::Perfect => self.sim.perfect(),
            Change::Close | Change::From(_) => return,
        }
        self.work_out();
        self.rate_again();
    }
}

/// A play of the book keeps its numbers. Older ones only have a part of them.
fn stats_of(play: &ritsu_contracts::profiles::Play, limits: Limits) -> Stats {
    if let Some(stats) = &play.stats {
        return stats.clone();
    }
    let mut sim = Simulation {
        limits,
        ..Default::default()
    };
    sim.perfect();
    sim.set(Part::Misses, play.misses.into());
    sim.set(Part::Accuracy, play.accuracy);
    // A real one, whatever cut it.
    (sim.stats.max_combo, sim.stats.combo) = (play.combo, play.combo);
    sim.stats.score = play.score;
    sim.stats
}

impl App {
    /// For captures.
    pub(super) fn try_simulation(&mut self) {
        use ritsu_contracts::mods;
        if let Some(panel) = &mut self.analysis {
            panel.change(Change::Set(Part::Misses, 2.));
            panel.change(Change::Set(Part::Accuracy, 97.5));
            panel.change(Change::Mod(mods::HD));
        }
    }

    fn open_panel(&mut self, panel: Result<Panel, String>) {
        match panel {
            Ok(panel) => self.analysis = Some(panel),
            Err(e) => self.ui.warn(e),
        }
    }

    /// From a perfect play, or from the play that is on the results.
    pub(super) fn open_analysis(&mut self, listed: bool) {
        let shown = self.screen == Screen::Results && !self.game.health.failed;
        let config = match &self.chart {
            Some(chart) if shown => chart.config.clone(),
            _ => self.config.clone(),
        };
        let panel = Panel::load(self, config).map(|mut panel| {
            panel.listed = listed;
            if shown {
                let pp = self.ui.result_pp();
                let rate = panel.sim.config.rate();
                let timing = Timing::from_hits(&self.game.result_timing, rate);
                panel.start_from(self.game.stats.clone(), pp, timing);
            }
            panel
        });
        self.open_panel(panel);
    }

    /// From a play of the book.
    pub(super) fn simulate_score(&mut self, index: usize) -> Result<(), String> {
        let plays = &self.ui.command_book().plays;
        let play = plays.get(index).ok_or("Unknown play")?.clone();
        let row = self.score_map(&play)?;
        if row != self.selected {
            self.lib.select_cover(row)?;
            self.selected = row;
        }
        let mut panel = Panel::load(self, play.replay_config()?)?;
        let stats = stats_of(&play, panel.sim.limits);
        panel.start_from(stats, play.pp, play.timing.clone());
        self.analysis = Some(panel);
        Ok(())
    }

    pub(super) fn analysis_frame(&mut self, ctx: &Context, audio: &mut super::Audio) {
        if self.analysis.as_mut().is_some_and(Panel::poll) {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
        let action = self.draw_layer(ctx, Layer::Simulation);
        if let Err(e) = self.command(action, audio) {
            self.ui.warn(e);
        }
        let Some(change) = self.simulated.take() else {
            return;
        };
        ctx.request_repaint();
        match change {
            Change::Close => self.analysis = None,
            Change::From(index) => {
                if let Err(e) = self.simulate_score(index) {
                    self.ui.warn(e);
                }
            }
            change => {
                if let Some(panel) = &mut self.analysis {
                    panel.change(change);
                }
            }
        }
    }
}

impl Panel {
    pub(super) fn parts(&mut self) -> (&Simulation, &mut bool) {
        (&self.sim, &mut self.listed)
    }
    /// For captures and tests.
    #[cfg(test)]
    fn wait(&mut self) {
        while self.poll() {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{profiles, Audio};
    use ritsu_contracts::{mods, Action};

    fn app(tmp: &tempfile::TempDir) -> App {
        App::new(tmp.path().to_owned(), None).unwrap()
    }

    #[test]
    fn perfect_simulation_matches_rating_and_is_read_only() {
        let tmp = tempfile::tempdir().unwrap();
        let app = app(&tmp);
        let mut panel = Panel::load(&app, app.config.clone()).unwrap();
        let perfect = panel.sim.full.unwrap();
        assert!((perfect - panel.sim.pp.unwrap()).abs() < 1e-6);
        panel.change(Change::Set(Part::Misses, 1.));
        panel.change(Change::Set(Part::Accuracy, 80.));
        assert!(panel.sim.pp.unwrap() <= perfect);
        panel.change(Change::Mod(mods::DT));
        panel.wait();
        assert!(panel.sim.full.unwrap() > perfect);
        panel.change(Change::Mod(mods::DT));
        panel.change(Change::Perfect);
        panel.wait();
        assert!((perfect - panel.sim.pp.unwrap()).abs() < 1e-6);
        assert!(!tmp.path().join(profiles::HISTORY).exists());
    }

    #[test]
    fn typed_pp_give_the_nearest_play() {
        let tmp = tempfile::tempdir().unwrap();
        let app = app(&tmp);
        let mut panel = Panel::load(&app, app.config.clone()).unwrap();
        let full = panel.sim.full.unwrap();
        let start = std::time::Instant::now();
        for share in [0.95, 0.8, 0.5, 0.2, 0.7] {
            panel.change(Change::Set(Part::Pp, full * share));
            let got = panel.sim.pp.unwrap();
            println!("{:.2} -> {got:.2} {:?}", full * share, panel.sim.stats);
            // The built-in beatmap is short: one hit is worth a lot. No simple
            // play may be clearly closer.
            let far = (got - full * share).abs();
            for (misses, n100) in (0..4).flat_map(|m| (0..12).map(move |n| (m, n))) {
                let mut other = panel.sim.clone();
                other.perfect();
                other.set(Part::Misses, misses.into());
                other.set(Part::N100, n100.into());
                let pp = panel.rated.pp(&other.stats).unwrap();
                let near = (pp - full * share).abs();
                assert!(far <= near.max(0.5), "{share}: {got}, not {pp}");
            }
        }
        println!("{:?}", start.elapsed());
        panel.change(Change::Set(Part::Pp, full * 2.));
        assert_eq!(panel.sim.stats.accuracy(), 100.);
    }

    #[test]
    fn it_opens_changes_and_closes_on_its_own_screen() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = app(&tmp);
        app.settings.language = "en".into();
        let mut audio = Audio::default();
        app.command(Action::Simulate, &mut audio).unwrap();
        let ctx = Context::default();
        let frame = |app: &mut App, audio: &mut Audio, events| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1920., 1080.),
                )),
                focused: true,
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.analysis_frame(ctx, audio));
        };
        frame(&mut app, &mut audio, vec![]);
        frame(&mut app, &mut audio, vec![]);
        assert!(app.analysis.is_some());
        let escape = egui::Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        };
        frame(&mut app, &mut audio, vec![escape]);
        assert!(app.analysis.is_none());
    }

    #[test]
    fn an_older_play_keeps_what_it_has() {
        let limits = Limits {
            objects: 100,
            combo: 150,
            ticks: 0,
            ends: 50,
        };
        let play = ritsu_contracts::profiles::Play {
            score: 777,
            accuracy: 95.,
            combo: 90,
            misses: 2,
            ..Default::default()
        };
        let stats = stats_of(&play, limits);
        assert_eq!((stats.score, stats.misses, stats.max_combo), (777, 2, 90));
        assert!((stats.accuracy() - 95.).abs() < 0.3);
    }
}
