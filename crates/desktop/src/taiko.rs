use crate::{
    native_hub::{mode_io, names, Cmd, Hub, Mode, Track},
    taiko_engine::{Engine, SWAP},
    taiko_scores::{Replay, Score, Strike},
    App, Audio,
};
#[cfg(test)]
use crate::{
    native_hub::{toggle, valid},
    taiko_maps, taiko_scores as scores,
};
#[cfg(test)]
use egui::Key;
use egui::{pos2, Color32, Context, Event, Rect, Stroke};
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
    (SWAP, "SW"),
];

impl App {
    pub(super) fn start_taiko(&mut self, _audio: &mut Audio) -> Result<(), String> {
        self.practice = Hub::new(self);
        Ok(())
    }
}
impl Mode<4> for Game {
    mode_io!(taiko_maps, taiko_scores);
    const RULESET: ritsu_contracts::profiles::Ruleset = ritsu_contracts::profiles::Ruleset::Taiko;
    const TITLE: &'static str = "osu!taiko";
    const KEYS: &'static str = "taiko-keys.json";
    fn keys(keys: &mut ritsu_contracts::NativeKeys) -> &mut [u16; 4] {
        &mut keys.taiko
    }
    fn configure(&mut self, settings: &ritsu_contracts::Settings) {
        self.animation_ms = if !settings.taiko_hit_animations {
            0.
        } else if !settings.taiko_rate_adjusted {
            300. * self.engine.rate
        } else {
            300.
        };
    }
    const LEGEND: &'static str = "hub.taiko_keys";
    fn start(
        track: Arc<Track>,
        mods: u32,
        speed: f64,
        offset: f64,
        replay: Option<Replay>,
    ) -> Result<Self, String> {
        let engine = Engine::with_rate(&track.bytes, mods, speed)?;
        Ok(Self {
            track,
            mods,
            engine,
            offset,
            controls: Default::default(),
            paused: false,
            done: false,
            replay: replay.is_some(),
            events: replay.map(|r| r.events).unwrap_or_default(),
            cursor: 0,
            held: 0,
            presses: [0; 4],
            last_hit: None,
            animation_ms: 300.,
            result: None,
            message: String::new(),
        })
    }
    fn finish(&mut self) -> Result<(), String> {
        self.replay_to(self.engine.end() + 1000.)?;
        self.done = true;
        self.result = Some(self.score());
        Ok(())
    }
    fn capture(audio: &mut Audio, keys: [u16; 4]) {
        audio.set_taiko_input(Some(keys));
    }
    fn run(
        &mut self,
        ctx: &Context,
        audio: &mut Audio,
        keys: [u16; 4],
        dir: &Path,
        settings: &mut ritsu_contracts::Settings,
    ) -> Cmd {
        self.frame(ctx, audio, keys, dir, settings)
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
            replay: self.replay,
            score: r.score,
            combo: r.combo,
            accuracy: r.acc,
            grade: mode_grade(Ruleset::Taiko, r.acc, r.miss, r.failed),
            pp: r.pp,
            failed: r.failed,
            message: &self.message,
            judgements: Judgements::Taiko {
                great: r.great,
                ok: r.ok,
                miss: r.miss,
                strong: r.strong,
                bonus: r.bonus,
            },
        })
    }
    fn completed_live(&self) -> bool {
        self.done && !self.replay
    }
    fn replay(&mut self, cmd: Cmd) -> Option<Replay> {
        ((self.replay && cmd != Cmd::PlayAgain) || cmd == Cmd::Watch).then(|| Replay {
            mods: self.mods,
            rate: self.engine.rate,
            events: std::mem::take(&mut self.events),
        })
    }
}
pub(super) struct Game {
    track: Arc<Track>,
    engine: Engine,
    mods: u32,
    offset: f64,
    controls: crate::native_hub::controls::Controls,
    paused: bool,
    done: bool,
    replay: bool,
    events: Vec<Strike>,
    cursor: usize,
    held: u8,
    presses: [u32; 4],
    last_hit: Option<(f64, u8)>,
    animation_ms: f64,
    result: Option<Score>,
    message: String,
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
    fn seek(&mut self, target: f64, audio: &mut Audio) -> Result<(), String> {
        self.replay_to(target)?;
        audio.seek_with_lead_in(target + self.offset);
        Ok(())
    }
    fn replay_to(&mut self, target: f64) -> Result<(), String> {
        let mut e = Engine::with_rate(&self.track.bytes, self.mods, self.engine.rate)?;
        self.cursor = 0;
        self.last_hit = None;
        self.held = 0;
        self.presses = [0; 4];
        for &Strike(t, k, down) in self.events.iter().take_while(|s| s.0 <= target) {
            if down {
                e.hit(t, k);
                self.presses[usize::from(k)] += 1;
                self.held |= 1 << k;
            } else {
                e.release(k);
                self.held &= !(1 << k);
            }
            self.cursor += 1;
        }
        e.advance(target);
        self.engine = e;
        Ok(())
    }
    fn strike(&mut self, Strike(t, k, down): Strike, audio: &mut Audio) {
        if (self.held & (1 << k) != 0) == down {
            return;
        }
        self.held ^= 1 << k;
        if !self.replay {
            self.events.push(Strike(t, k, down));
        }
        if down {
            let hits = self.engine.great + self.engine.ok;
            self.engine.hit(t, k);
            self.presses[usize::from(k)] += 1;
            if self.engine.great + self.engine.ok > hits {
                self.last_hit = Some((t, k));
            }
            audio.hit_sample_at(
                if k == 0 || k == 3 { 8 } else { 0 },
                1.,
                if k < 2 { -0.5 } else { 0.5 },
            );
        } else {
            self.engine.release(k);
        }
    }
    fn frame(
        &mut self,
        ctx: &Context,
        audio: &mut Audio,
        keys: [u16; 4],
        profile: &std::path::Path,
        settings: &mut ritsu_contracts::Settings,
    ) -> Cmd {
        use crate::native_hub::controls::{adjacent, Input, Session};
        let live = !self.replay;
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
                mode: ritsu_contracts::profiles::Ruleset::Taiko,
                replay: !live,
                paused: self.paused,
                position,
                end: self.engine.end(),
                first: self.engine.first_hit(),
                accuracy: self.engine.accuracy(),
                keys: &keys,
                dir: profile,
            },
            |forward| adjacent(&self.events, position, forward, |ev| ev.0),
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
                if let Err(e) = self.seek(target, audio) {
                    self.message = e;
                }
            }
            _ => {}
        }
        let raw = if !self.done && !self.paused && !self.replay {
            audio.drain_taiko_input()
        } else {
            None
        };
        let now = audio.position_ms() - self.offset;
        if !self.paused && !self.done {
            if self.replay {
                while self.cursor < self.events.len() && self.events[self.cursor].0 <= now {
                    self.strike(self.events[self.cursor], audio);
                    self.cursor += 1;
                }
            } else if let Some(raw) = raw {
                for ev in raw {
                    if let GameplayInputKind::Button { mask, pressed } = ev.kind {
                        if matches!(mask, 1 | 2 | 4 | 8) {
                            let t = (ev.ms - self.offset)
                                .min(now)
                                .max(self.events.last().map_or(f64::NEG_INFINITY, |e| e.0));
                            self.strike(Strike(t, mask.trailing_zeros() as u8, pressed), audio);
                        }
                    }
                }
            } else {
                ctx.input(|i| {
                    for ev in &i.events {
                        if let Event::Key {
                            key,
                            physical_key,
                            pressed,
                            repeat: false,
                            ..
                        } = ev
                        {
                            if let Some(k) = keys.iter().position(|v| {
                                Some(*v) == keyboard::fallback(physical_key.unwrap_or(*key))
                            }) {
                                self.strike(Strike(now, k as u8, *pressed), audio);
                            }
                        }
                    }
                });
            }
            if pause_after_input {
                audio.pause();
                self.paused = true;
                if live {
                    for k in 0..4 {
                        self.strike(Strike(now, k, false), audio);
                    }
                }
            }
            self.engine.advance(now);
            self.done = self.engine.finished(now);
            if self.done {
                audio.pause();
                let s = self.score();
                if !self.replay {
                    self.message = match s.save(profile, &self.events) {
                        Ok(_) => "Saved locally".into(),
                        Err(e) => format!("Save failed · {e}"),
                    };
                }
                self.result = Some(s);
            }
            ctx.request_repaint();
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::from_rgb(22, 20, 35)))
            .show(ctx, |ui| self.draw(ui, now, keys, settings))
            .inner
    }
    fn draw(
        &self,
        ui: &mut egui::Ui,
        now: f64,
        keys: [u16; 4],
        settings: &ritsu_contracts::Settings,
    ) -> Cmd {
        let e = &self.engine;
        let r = ui.max_rect();
        let w = r.width();
        let s = (w / 1000.).min(r.height() / 500.).clamp(0.35, 2.);
        let p = ui.painter();
        let y = r.center().y;
        let speed = if self.mods & 2 != 0 {
            0.8
        } else if self.mods & 16 != 0 {
            1.4 * 4. / 3.
        } else {
            1.
        };
        let x = |t: f64| r.left() + w * (0.14 + ((t - now) * speed / 2000.) as f32 * 0.86);
        let lane = Rect::from_center_size(r.center(), egui::vec2(w, 116. * s));
        p.rect_filled(lane, 0., Color32::from_rgb(51, 46, 73));
        p.circle_stroke(
            pos2(x(now), y),
            43. * s,
            Stroke::new(4. * s, Color32::WHITE),
        );
        if let Some((at, key)) = self
            .last_hit
            .filter(|(at, _)| (0.0..self.animation_ms).contains(&(now - at)))
        {
            let progress = ((now - at) / self.animation_ms) as f32;
            let colour = if key == 0 || key == 3 {
                Color32::from_rgb(68, 184, 245)
            } else {
                Color32::from_rgb(249, 80, 74)
            };
            p.circle_stroke(
                pos2(x(now), y),
                (43. + progress * 33.) * s,
                Stroke::new(8. * s, colour.gamma_multiply(1. - progress)),
            );
        }
        let cutoff = if self.mods & 1024 != 0 {
            now + match e.combo {
                0..=99 => 900.,
                100..=199 => 700.,
                _ => 500.,
            } / speed
        } else {
            f64::INFINITY
        };
        for (a, b, sw) in e.bonuses(now) {
            if a > cutoff {
                continue;
            }
            p.line_segment(
                [pos2(x(a.max(now)), y), pos2(x(b.min(cutoff)), y)],
                Stroke::new(
                    32. * s,
                    if sw {
                        Color32::LIGHT_GREEN
                    } else {
                        Color32::GOLD
                    },
                ),
            );
        }
        for (t, rim, strong) in e.visible(now) {
            if t > cutoff {
                continue;
            }
            let fade = if self.mods & 8 != 0 {
                (((t - now) * speed - 180.) / 300.).clamp(0., 1.) as f32
            } else {
                1.
            };
            let at = pos2(x(t), y);
            let radius = if strong { 39. } else { 26. } * s;
            let colour = if rim {
                Color32::from_rgb(68, 184, 245)
            } else {
                Color32::from_rgb(249, 80, 74)
            };
            p.circle_filled(at, radius, colour.gamma_multiply(fade));
            p.circle_stroke(
                at,
                radius,
                Stroke::new(2. * s, Color32::WHITE.gamma_multiply(fade)),
            );
        }
        let mods = crate::native_hub::speed_label(names(MODS, self.mods), Some(e.rate));
        ritsu_client::native_play::Hud {
            title: &self.track.title,
            mode: format!("Taiko   {:.2}★   {}", e.stars, mods),
            score: e.score(),
            combo: e.combo,
            accuracy: e.accuracy(),
            health: e.health(),
            time: now,
            end: e.end(),
            counts: ritsu_lang::fill(
                "other.taiko_counts",
                &[
                    ("great", &e.great),
                    ("ok", &e.ok),
                    ("miss", &e.miss),
                    ("strong", &e.strong_hits),
                    ("bonus", &e.bonus_hits),
                ],
            ),
            replay: self.replay,
            keys: &keys,
            pressed: u32::from(self.held),
            presses: &self.presses,
        }
        .draw(ui, settings);
        Cmd::Stay
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const MAP:&[u8]=b"osu file format v14\n[General]\nMode:1\n[Difficulty]\nOverallDifficulty:5\nHPDrainRate:5\nSliderMultiplier:1.4\nSliderTickRate:1\n[TimingPoints]\n0,500,4,2,1,50,1,0\n[HitObjects]\n64,96,1000,1,8\n64,96,1500,1,0\n64,96,2000,1,4\n64,96,2500,1,2\n";
    fn simulate(bytes: &[u8], mods: u32, events: &[Strike]) -> Score {
        let mut e = Engine::with_mods(bytes, mods).unwrap();
        for &Strike(t, k, down) in events {
            if down {
                e.hit(t, k)
            } else {
                e.release(k)
            }
        }
        e.advance(86_400_000.);
        assert!(e.finished(86_400_000.));
        Score::from_engine(
            &e,
            blake3::hash(bytes).to_hex().to_string(),
            format!("{:x}", md5::compute(bytes)),
            mods,
        )
    }
    #[test]
    fn taiko_profile_replay_and_transfer() {
        let events = [
            Strike(1000.125, 0, true),
            Strike(1100., 0, false),
            Strike(1500., 1, true),
            Strike(1510., 1, false),
            Strike(2000., 2, true),
            Strike(2010., 1, true),
            Strike(2040., 2, false),
            Strike(2045., 1, false),
            Strike(2500., 3, true),
            Strike(2510., 3, false),
        ];
        let s = simulate(MAP, 64, &events);
        assert_eq!((s.great, s.combo, s.strong), (4, 4, 1));
        assert!(s.pp.is_some());
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let path = s.save(a.path(), &events).unwrap();
        assert!(scores::list(b.path(), &s.id).unwrap().is_empty());
        assert!(scores::read(&path, "other").is_err());
        let r = scores::read(&path, &s.id).unwrap();
        assert_eq!(r.events, events);
        assert_eq!(simulate(MAP, r.mods, &r.events).score, s.score);
        let osr = s.export(&r.events).unwrap();
        assert!(crate::osr::decode(&osr).is_err());
        for name in ["play.osr", "play.orr"] {
            let file = crate::files::export_source(a.path().join(name), &osr, false).unwrap();
            assert!(scores::import(&file, "different").is_err());
            let replay = scores::import(&file, &s.md5).unwrap();
            let other = simulate(MAP, replay.mods, &replay.events);
            assert_eq!((other.great, other.strong, other.score), (4, 1, s.score));
        }
        assert_eq!(scores::list(a.path(), &s.id).unwrap().len(), 1);
        assert!(!a.path().join("profile-scores-v1.json").exists());
        assert!(s.save(a.path(), &[Strike(f64::NAN, 0, true)]).is_err());
    }
    #[test]
    fn taiko_native_drop_and_conversion_are_loadable() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let mut audio = Audio::default();
        app.start_taiko(&mut audio).unwrap();
        let mut hub = app.practice.take().unwrap();
        let converted = hub.loading.take().unwrap().join().unwrap().unwrap();
        Engine::with_mods(&converted.track.bytes, 0).unwrap();
        let source = app.lib.source(app.selected).unwrap();
        let text = std::fs::read_to_string(&source)
            .unwrap()
            .replace("Mode: 0", "Mode: 1");
        let path = source.with_file_name("native.osu");
        std::fs::write(&path, text).unwrap();
        let entry = taiko_maps::single(&path).unwrap();
        hub.open_native(entry, &app.lib);
        let native = hub.loading.take().unwrap().join().unwrap().unwrap();
        assert_ne!(native.track.id, converted.track.id);
        Engine::with_mods(&native.track.bytes, 64).unwrap();
        hub.data = Some(native);
        hub.scan = None;
        hub.preview_attempted = true;
        let ctx = Context::default();
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(640., 360.),
                )),
                ..Default::default()
            },
            |ctx| {
                assert!(!hub.frame(ctx, &mut audio, &app.lib, &mut app.settings));
            },
        );
    }
    #[test]
    fn taiko_bindings_and_mod_exclusion() {
        assert!(valid([68, 70, 74, 75]));
        assert!(!valid([68, 70, 74, 68]));
        assert!(!valid([68, 70, 74, 32]));
        for &(a, _) in MODS {
            for &(b, _) in MODS {
                let bits = toggle(a, b);
                crate::taiko_engine::validate_mods(bits).unwrap();
                assert_eq!(toggle(a, a), 0);
            }
        }
    }
    #[test]
    fn taiko_pause_focus_and_back() {
        let mut audio = Audio::default();
        audio.start_silent(false);
        let ctx = Context::default();
        let mut m = Audio::default();
        let dir = tempfile::tempdir().unwrap();
        let demo = crate::library::demo(dir.path()).unwrap();
        let mut lib = crate::Library::new(dir.path().into());
        lib.scan(&demo).unwrap();
        m.prepare_music(&lib.load_chart(0).unwrap().audio).unwrap();
        let track = Arc::new(Track {
            title: "Test".into(),
            bytes: MAP.to_vec(),
            id: "test".into(),
            md5: String::new(),
            offset: 0,
            music: m.into_prepared().unwrap(),
            cue: 0.,
        });
        let mut game = Game {
            track,
            mods: 0,
            engine: Engine::new(MAP).unwrap(),
            offset: 0.,
            controls: Default::default(),
            paused: false,
            done: false,
            replay: false,
            events: vec![],
            cursor: 0,
            held: 0,
            presses: [0; 4],
            last_hit: None,
            animation_ms: 300.,
            result: None,
            message: String::new(),
        };
        let mut settings = ritsu_contracts::Settings::default();
        game.mods = 64;
        game.engine = Engine::with_mods(MAP, 64).unwrap();
        game.configure(&settings);
        assert_eq!(game.animation_ms, 300.);
        settings.taiko_rate_adjusted = false;
        game.configure(&settings);
        assert_eq!(game.animation_ms, 450.);
        settings.taiko_hit_animations = false;
        game.configure(&settings);
        assert_eq!(game.animation_ms, 0.);
        game.mods = 0;
        game.engine = Engine::new(MAP).unwrap();
        let mut run = |game: &mut Game, key: Key, focused: bool| {
            let mut cmd = Cmd::Stay;
            let input = egui::RawInput {
                focused,
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(640., 360.),
                )),
                events: [true, false]
                    .into_iter()
                    .map(|pressed| Event::Key {
                        key,
                        physical_key: Some(key),
                        pressed,
                        repeat: false,
                        modifiers: Default::default(),
                    })
                    .collect(),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                cmd = game.frame(ctx, &mut audio, [68, 70, 74, 75], dir.path(), &mut settings)
            });
            cmd
        };
        run(&mut game, Key::Space, true);
        assert!(game.paused);
        run(&mut game, Key::Space, true);
        assert!(!game.paused);
        run(&mut game, Key::D, false);
        assert!(game.paused);
        assert!(run(&mut game, Key::Escape, true) == Cmd::Stay);
        assert!(!game.paused);
    }
    #[test]
    #[ignore = "explicit local lazer corpus"]
    fn taiko_local_corpus() {
        let root = std::path::PathBuf::from(std::env::var_os("RITSU_TAIKO_ROOT").unwrap());
        let profile = tempfile::tempdir().unwrap();
        let maps = taiko_maps::scan(profile.path(), Some(&root), None).unwrap();
        assert!(!maps.is_empty());
        let mut total = 0;
        for map in &maps {
            let bytes = map.read().unwrap();
            let mut audio = Audio::default();
            audio.prepare_music(&map.audio).unwrap();
            for mods in [0, 1, 2, 8, 16, 32, 64, 256, 576, 1024, 16416, SWAP] {
                let e = Engine::with_mods(&bytes, mods).unwrap();
                let mut events = vec![];
                let mut t = -2000.;
                for _ in 0..1802 {
                    for (time, rim, strong) in e
                        .visible(t)
                        .filter(|(ms, _, _)| *ms >= t && *ms < t + 1000.)
                    {
                        let key = if rim { 0 } else { 1 };
                        events.push(Strike(time, key, true));
                        if strong {
                            events.push(Strike(time, 3 - key, true));
                            events.push(Strike(time, 3 - key, false));
                        }
                        events.push(Strike(time, key, false));
                    }
                    t += 1000.;
                }
                let score = simulate(&bytes, mods, &events);
                let path = score.save(profile.path(), &events).unwrap();
                let replay = scores::read(&path, &score.id).unwrap();
                let replayed = simulate(&bytes, replay.mods, &replay.events);
                assert!(
                    score.great > 0 && score.pp.is_some(),
                    "{} mods={mods} {score:?}",
                    map.title
                );
                assert_eq!(
                    (score.score, score.pp, score.miss),
                    (replayed.score, replayed.pp, replayed.miss)
                );
                total += 1;
            }
        }
        println!("Taiko maps {} · deterministic runs {total}", maps.len());
    }
}
