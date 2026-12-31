//! Catch playback and live input use the unscaled beatmap clock.
use crate::{
    catch_scores::{Replay, Score, Strike},
    native_hub::{mode_io, names, Cmd, Mode, Track},
    Audio,
};
use egui::{pos2, vec2, Color32, Context, Event, Rect, Stroke};
use ritsu_core::catch::{Engine, Kind, MIRROR};
use ritsu_framework::{keyboard, GameplayInputKind};
use std::{path::Path, sync::Arc};
pub(super) const MODS: &[(u32, &str)] = &[
    (1, "NF"),
    (2, "EZ"),
    (256, "HT"),
    (16, "HR"),
    (32, "SD"),
    (16416, "PF"),
    (64, "DT"),
    (576, "NC"),
    (8, "HD"),
    (1024, "FL"),
    (MIRROR, "MR"),
];
pub(super) struct Game {
    track: Arc<Track>,
    engine: Engine,
    mods: u32,
    offset: f64,
    controls: crate::native_hub::controls::Controls,
    paused: bool,
    playback: Option<Replay>,
    events: Vec<Strike>,
    cursor: usize,
    held: u8,
    last: f64,
    sample: f64,
    result: Option<Score>,
    message: String,
}
impl Mode<6> for Game {
    mode_io!(catch_maps, catch_scores);
    const RULESET: ritsu_contracts::profiles::Ruleset = ritsu_contracts::profiles::Ruleset::Catch;
    const TITLE: &'static str = "osu!catch";
    const KEYS: &'static str = "catch-keys.json";
    fn keys(keys: &mut ritsu_contracts::NativeKeys) -> &mut [u16; 6] {
        &mut keys.catch
    }
    const LEGEND: &'static str = "hub.catch_keys";
    fn start(
        track: Arc<Track>,
        mods: u32,
        speed: f64,
        offset: f64,
        playback: Option<Replay>,
    ) -> Result<Self, String> {
        let engine = Engine::with_rate(&track.bytes, mods, speed)?;
        Ok(Self {
            track,
            mods,
            engine,
            offset,
            controls: Default::default(),
            paused: false,
            playback,
            events: vec![],
            cursor: 0,
            held: 0,
            last: -86400000.,
            sample: -86400000.,
            result: None,
            message: String::new(),
        })
    }
    fn capture(audio: &mut Audio, keys: [u16; 6]) {
        audio.set_catch_input(Some(keys));
    }
    fn result_view(&self) -> Option<ritsu_client::results::NativeResult<'_>> {
        use ritsu_client::results::{Judgements, NativeResult};
        use ritsu_contracts::profiles::{mode_grade, Ruleset};
        let r = self.result.as_ref()?;
        Some(NativeResult {
            id: &r.id,
            bits: r.mods,
            title: &self.track.title,
            mods: crate::native_hub::speed_label(names(MODS, r.mods), r.rate),
            stars: self.engine.stars,
            replay: self.playback.is_some(),
            score: r.score,
            combo: r.combo,
            accuracy: r.acc,
            grade: mode_grade(Ruleset::Catch, r.acc, r.miss, r.failed),
            pp: r.pp,
            failed: r.failed,
            message: &self.message,
            judgements: Judgements::Catch {
                fruits: r.fruits,
                droplets: r.droplets,
                miss: r.miss,
                tiny: r.tiny,
                tiny_miss: r.tiny_miss,
                bananas: r.bananas,
            },
        })
    }
    fn finish(&mut self) -> Result<(), String> {
        self.replay_to(self.engine.end())?;
        self.result = Some(self.score());
        Ok(())
    }
    fn completed_live(&self) -> bool {
        self.result.is_some() && self.playback.is_none()
    }
    fn replay(&mut self, cmd: Cmd) -> Option<Replay> {
        if cmd == Cmd::PlayAgain {
            return None;
        }
        self.playback.take().or_else(|| {
            (cmd == Cmd::Watch).then(|| {
                Replay::local(
                    self.mods,
                    self.engine.rate,
                    std::mem::take(&mut self.events),
                )
            })
        })
    }
    fn run(
        &mut self,
        ctx: &Context,
        audio: &mut Audio,
        keys: [u16; 6],
        dir: &Path,
        settings: &mut ritsu_contracts::Settings,
    ) -> Cmd {
        use crate::native_hub::controls::{adjacent, Input, Session};
        let live = self.playback.is_none();
        if live && !self.paused {
            crate::break_skip::offer(
                ctx,
                audio,
                settings,
                &self.engine.skips,
                self.engine.first_hit(),
                self.offset,
            );
        }
        let position = audio.position_ms() - self.offset;
        let command = self.controls.input(
            ctx,
            audio,
            settings,
            Session {
                mode: ritsu_contracts::profiles::Ruleset::Catch,
                replay: !live,
                paused: self.paused,
                position,
                end: self.engine.end(),
                first: self.engine.first_hit(),
                accuracy: self.engine.accuracy(),
                keys: &keys,
                dir,
            },
            |forward| {
                self.playback
                    .as_ref()
                    .and_then(|r| adjacent(&r.events, position, forward, |ev| ev.0))
            },
        );
        let pause_after_input = matches!(command, Input::Pause);
        match command {
            Input::Exit(cmd) => return cmd,
            Input::Resume => {
                self.paused = false;
                audio.resume();
                if live {
                    Self::capture(audio, keys);
                }
            }
            Input::Seek(target, paused) => {
                self.paused = paused;
                match self.replay_to(target) {
                    Ok(()) => audio.seek_with_lead_in(target + self.offset),
                    Err(e) => self.message = e,
                }
            }
            _ => {}
        }
        let raw = if live && !self.paused && self.result.is_none() {
            audio.drain_catch_input()
        } else {
            None
        };
        let now = (audio.position_ms() - self.offset).max(self.last);
        if self.result.is_none() && !self.paused {
            let before = self.caught();
            if let Some(replay) = &self.playback {
                replay.advance(&mut self.engine, &mut self.cursor, now);
            } else {
                if let Some(events) = raw {
                    for ev in events {
                        if let GameplayInputKind::Button { mask, pressed } = ev.kind {
                            if mask.is_power_of_two() && mask <= 64 {
                                self.edge(
                                    (ev.ms - self.offset).min(now),
                                    mask.trailing_zeros() as u8,
                                    pressed,
                                );
                            }
                        }
                    }
                } else {
                    ctx.input(|i| {
                        for event in &i.events {
                            if let Event::Key {
                                key,
                                physical_key,
                                pressed,
                                repeat: false,
                                ..
                            } = event
                            {
                                if let Some(k) = keys.iter().position(|v| {
                                    Some(*v) == keyboard::fallback(physical_key.unwrap_or(*key))
                                }) {
                                    self.edge(now, k as u8, *pressed);
                                }
                            }
                        }
                        if let Some(k) = keys.iter().position(|v| matches!(v, 160 | 161)) {
                            self.edge(now, k as u8, i.modifiers.shift);
                        }
                        self.edge(now, 6, i.pointer.primary_down());
                    });
                }
                if pause_after_input {
                    for lane in 0..7 {
                        self.edge(now, lane, false);
                    }
                }
                self.engine.advance(now);
                if now >= 0. && now - self.sample >= 1000. / 60. {
                    self.events
                        .push(Strike(now, 3, self.engine.dashing(), self.engine.x()));
                    self.sample = now;
                }
            }
            if pause_after_input {
                audio.pause();
                self.paused = true;
            }
            self.last = now;
            if self.caught() > before {
                audio.hit_sample_at(0, 1., self.engine.x() as f32 / 256. - 1.);
            }
            if self.engine.finished(now) {
                audio.pause();
                let row = self.score();
                if live {
                    self.message = match row.save(dir, &self.events) {
                        Ok(_) => "Saved locally".into(),
                        Err(e) => format!("Save failed · {e}"),
                    };
                }
                self.result = Some(row);
            }
            ctx.request_repaint();
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::from_rgb(22, 20, 35)))
            .show(ctx, |ui| self.draw(ui, now, keys, settings))
            .inner
    }
}
impl Game {
    fn score(&self) -> Score {
        Score::from_engine(
            &self.engine,
            self.track.id.clone(),
            self.track.md5.clone(),
            self.mods,
        )
    }
    fn replay_to(&mut self, target: f64) -> Result<(), String> {
        let mut engine = Engine::with_rate(&self.track.bytes, self.mods, self.engine.rate)?;
        let replay = self.playback.as_ref().ok_or("No replay available")?;
        self.cursor = 0;
        replay.advance(&mut engine, &mut self.cursor, target);
        self.engine = engine;
        self.last = target;
        Ok(())
    }
    fn caught(&self) -> u32 {
        let e = &self.engine;
        e.fruits + e.droplets + e.tiny + e.bananas
    }
    // An action stays down until all its physical bindings are released.
    fn edge(&mut self, ms: f64, lane: u8, down: bool) {
        let action = if lane == 6 { 2 } else { lane % 3 };
        let group = [9, 18, 100][action as usize];
        let before = self.held & group != 0;
        if down {
            self.held |= 1 << lane;
        } else {
            self.held &= !(1 << lane);
        }
        if before == (self.held & group != 0) {
            return;
        }
        let ms = ms.max(self.last);
        self.engine.input(ms, action, down);
        self.last = ms;
        self.events.push(Strike(ms, action, down, self.engine.x()));
    }
    fn draw(
        &self,
        ui: &mut egui::Ui,
        now: f64,
        keys: [u16; 6],
        settings: &ritsu_contracts::Settings,
    ) -> Cmd {
        let r = ui.max_rect();
        let e = &self.engine;
        let s = (r.width() / 960.).min(r.height() / 600.).clamp(0.35, 2.5);
        let width = (r.height() * 1.08).min(r.width() * 0.92);
        let scale = width / 512.;
        let left = r.center().x - width / 2.;
        let top = r.top() + r.height() * 0.155;
        let line = r.top() + r.height() * 0.78;
        let x = |v: f64| left + scale * v as f32;
        let p = ui.painter();
        let mint = Color32::from_rgb(125, 233, 193);
        p.rect_filled(
            Rect::from_min_max(pos2(left, top), pos2(left + width, line + 15. * s)),
            6.,
            Color32::from_rgb(38, 35, 57),
        );
        p.line_segment(
            [pos2(left, line), pos2(left + width, line)],
            Stroke::new(s, Color32::GRAY),
        );
        for item in e.visible(now) {
            let t = ((item.time - now) / e.preempt()).clamp(0., 1.) as f32;
            let at = pos2(x(item.x), line - (line - top) * t);
            let mut fade = ((1. - t) * 12.).min(1.);
            if self.mods & 8 != 0 {
                fade *= ((t - 0.18) * 3.2).clamp(0., 1.);
            }
            if self.mods & 1024 != 0 {
                fade *= ((180. - (item.x - e.x()).abs() as f32) / 45.).clamp(0., 1.);
            }
            let (radius, colour) = match item.kind {
                Kind::Fruit => (15., Color32::from_rgb(245, 104, 144)),
                Kind::Droplet => (9., Color32::from_rgb(92, 191, 255)),
                Kind::Tiny => (4., Color32::WHITE),
                Kind::Banana => (12., Color32::GOLD),
            };
            let rad = radius * scale;
            p.circle_filled(at, rad, colour.gamma_multiply(fade));
            if item.hyper {
                p.circle_stroke(
                    at,
                    rad + 3. * s,
                    Stroke::new(3. * s, Color32::RED.gamma_multiply(fade)),
                );
            }
            if matches!(item.kind, Kind::Fruit) {
                p.circle_filled(
                    at - vec2(rad * 0.32, rad * 0.32),
                    rad * 0.22,
                    Color32::WHITE.gamma_multiply(0.75 * fade),
                );
            }
        }
        let catcher = Rect::from_center_size(
            pos2(x(e.x()), line + 4. * s),
            vec2(2. * e.half_width() as f32 * scale, 9. * s),
        );
        p.rect_filled(
            catcher,
            4.,
            if e.hyper() {
                Color32::LIGHT_RED
            } else if e.dashing() {
                Color32::GOLD
            } else {
                mint
            },
        );
        let mods = crate::native_hub::speed_label(names(MODS, self.mods), Some(e.rate));
        ritsu_client::native_play::Hud {
            title: &self.track.title,
            mode: format!("Catch   {:.2}★   {}", e.stars, mods),
            score: e.score(),
            combo: e.combo,
            accuracy: e.accuracy(),
            health: e.health(),
            time: now,
            end: e.end(),
            counts: ritsu_lang::fill(
                "other.catch_counts",
                &[
                    ("fruit", &e.fruits),
                    ("drops", &e.droplets),
                    ("tiny", &e.tiny),
                    ("all", &(e.tiny + e.tiny_miss)),
                    ("miss", &e.miss),
                    ("bananas", &e.bananas),
                ],
            ),
            replay: self.playback.is_some(),
            keys: &keys[..3],
            pressed: e
                .pressed_keys()
                .iter()
                .enumerate()
                .fold(0, |bits, (i, &down)| bits | ((down as u32) << i)),
            presses: &e.presses(),
        }
        .draw(ui, settings);
        Cmd::Stay
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catch_scores as scores, native_hub::Hub, App};
    fn run(bytes: &[u8], mods: u32, dir: &Path) {
        let mut live = Engine::with_mods(bytes, mods).unwrap();
        let mut events = vec![];
        // Deterministic keyboard path. Replay at a different cadence.
        let mut t = 0.;
        let end = live.end() + 1.;
        let mut right = true;
        while t < end && !live.failed() {
            let key = u8::from(right);
            live.input(t, key, true);
            events.push(Strike(t, key, true, live.x()));
            let release = (t + 387.375).min(end);
            live.input(release, key, false);
            events.push(Strike(release, key, false, live.x()));
            t += 461.125;
            right = !right;
        }
        live.advance(end);
        let id = blake3::hash(bytes).to_hex().to_string();
        let score = Score::from_engine(
            &live,
            id.clone(),
            format!("{:x}", md5::compute(bytes)),
            mods,
        );
        let path = score.save(dir, &events).unwrap();
        let replay = scores::read(&path, &id).unwrap();
        let mut other = Engine::with_mods(bytes, replay.mods).unwrap();
        let mut cursor = 0;
        let mut now = 0.;
        while now < end && !other.failed() {
            replay.advance(&mut other, &mut cursor, now);
            now += 73.25;
        }
        replay.advance(&mut other, &mut cursor, end);
        assert!(live.finished(end) && other.finished(end));
        assert_eq!(
            (
                live.score(),
                live.pp(),
                live.fruits,
                live.droplets,
                live.tiny,
                live.miss,
                live.tiny_miss,
                live.bananas,
                live.max_combo()
            ),
            (
                other.score(),
                other.pp(),
                other.fruits,
                other.droplets,
                other.tiny,
                other.miss,
                other.tiny_miss,
                other.bananas,
                other.max_combo()
            )
        );
        if mods == 1 && live.fruits + live.droplets + live.miss > 0 {
            assert!(live.pp().is_some());
        }
    }
    #[test]
    fn catch_hub_bindings_and_recording() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let mut hub = Hub::<Game, 6>::new(&mut app).unwrap();
        let data = hub.loading.take().unwrap().join().unwrap().unwrap();
        let mut g = Game::start(data.track.clone(), 1, 1., 0., None).unwrap();
        g.edge(100., 0, true);
        g.edge(101., 3, true);
        g.edge(102., 0, false);
        g.edge(103., 3, false);
        assert_eq!(g.events.len(), 2);
        assert_eq!(g.events[1].0, 103.);
        g.edge(104., 6, true);
        g.edge(105., 2, true);
        g.edge(106., 6, false);
        assert!(g.engine.dashing());
        g.edge(107., 2, false);
        assert!(!g.engine.dashing());
        run(&data.track.bytes, 1, dir.path());
        let mut audio = Audio::default();
        audio.start_silent(false);
        let ctx = Context::default();
        let _ = ctx.run(
            egui::RawInput {
                focused: true,
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(640., 360.))),
                ..Default::default()
            },
            |ctx| {
                assert!(
                    g.run(
                        ctx,
                        &mut audio,
                        ritsu_contracts::NativeKeys::default().catch,
                        dir.path(),
                        &mut app.settings
                    ) == Cmd::Stay
                );
            },
        );
    }
    #[test]
    #[ignore = "explicit local lazer corpus"]
    fn catch_local_corpus() {
        let profile = tempfile::tempdir().unwrap();
        let root = std::env::var_os("RITSU_CATCH_ROOT").unwrap();
        let maps = crate::catch_maps::scan(profile.path(), Some(Path::new(&root)), None).unwrap();
        assert!(!maps.is_empty());
        let mut total = 0;
        for map in &maps {
            let bytes = map.read().unwrap();
            let mut audio = Audio::default();
            audio.prepare_music(&map.audio).unwrap();
            for mods in [0, 1, 2, 8, 16, 32, 64, 256, 576, 1024, 16416, MIRROR] {
                run(&bytes, mods, profile.path());
                total += 1;
            }
        }
        println!("Catch native {} · deterministic runs {total}", maps.len());
        let mut converted = 0;
        if let Some(paths) = std::env::var_os("RITSU_RATINGS_FILES") {
            for path in std::fs::read_to_string(paths)
                .unwrap()
                .trim_start_matches('\u{feff}')
                .lines()
            {
                let bytes = std::fs::read(path).unwrap();
                run(&bytes, 1, profile.path());
                converted += 1;
            }
        }
        println!("Converted standard charts {converted}");
    }
}
