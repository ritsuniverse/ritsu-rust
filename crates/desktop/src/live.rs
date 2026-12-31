//! Native input is timestamped by the capture thread. This worker advances the
//! ruleset and plays samples between presents, including during a render stall.
use super::*;
use ritsu_framework::{GameplayInput, GameplayInputKind};
use std::sync::{Arc, Mutex};

pub struct Live {
    pub game: Game,
    pub frames: Vec<Frame>,
    pub chart: Arc<Chart>,
    pub bank: bank::Bank,
    pub rect: egui::Rect,
    pub settings: Settings,
    pub debounce: KeyDebounce,
}

pub type Slot = Arc<Mutex<Option<Live>>>;

pub fn spawn(slot: &Slot, audio: &Arc<Mutex<Audio>>) {
    let weak = Arc::downgrade(slot);
    let sound = Arc::downgrade(audio);
    std::thread::Builder::new()
        .name("ritsu-simulation".into())
        .spawn(move || {
            while let (Some(slot), Some(audio)) = (weak.upgrade(), sound.upgrade()) {
                let active = {
                    let mut audio = audio.lock().unwrap();
                    let mut guard = slot.lock().unwrap();
                    if let Some(state) = guard.as_mut() {
                        if !state.game.health.failed {
                            let started = std::time::Instant::now();
                            if let Some(events) = audio.drain_gameplay_input() {
                                let now = time(
                                    &state.settings,
                                    audio.position_ms(),
                                    &state.chart,
                                    state.chart.config.rate(),
                                )
                                .max(state.game.input.ms);
                                raw(
                                    &mut state.game,
                                    &mut state.frames,
                                    &state.chart,
                                    &state.settings,
                                    &mut state.debounce,
                                    events,
                                    state.rect,
                                    now,
                                );
                                state
                                    .bank
                                    .play(&mut audio, &mut state.game, &state.settings);
                                audio.record_worker(started.elapsed());
                            }
                        }
                        true
                    } else {
                        false
                    }
                };
                std::thread::sleep(std::time::Duration::from_millis(if active { 1 } else { 5 }));
            }
        })
        .expect("simulation thread");
}

// Subtract this delay from both the clock and raw input. Universal offset
// advances gameplay, online offset delays it. Both are in real milliseconds.
// The per-map delay stays in beatmap milliseconds, independent of speed.
pub fn delay(settings: &Settings, chart: &Chart, rate: f64) -> f64 {
    f64::from(settings.map_offset_ms)
        + (f64::from(chart.info.catalogue.online_offset_ms) - f64::from(settings.offset_ms)) * rate
}

pub fn time(settings: &Settings, position: f64, chart: &Chart, rate: f64) -> f64 {
    (position - delay(settings, chart, rate)).clamp(0., chart.info.duration_ms + 1000.)
}
pub fn convert(p: [f32; 2], rect: egui::Rect, gain: f32) -> [f32; 2] {
    // Absolute pointers cannot travel past the monitor edge. Blend low
    // sensitivity back to unity at the edge so every note stays reachable.
    let axis = |v: f32| v * (gain + (1. - gain).max(0.) * v.abs().min(1.).powi(2));
    [
        256. + 256. * axis((p[0] - rect.center().x) * 2. / rect.width().max(1.)),
        192. + 192. * axis((p[1] - rect.center().y) * 2. / rect.height().max(1.)),
    ]
}
pub fn record(game: &mut Game, frames: &mut Vec<Frame>, chart: &Chart, f: Frame) {
    game.step(chart, f);
    if frames
        .last()
        .is_none_or(|last| last.keys != f.keys || last.pos != f.pos)
    {
        frames.push(f)
    }
}
/// Tracks the last accepted release for each keyboard hit action. Suppressed
/// presses never set the hit bit and therefore never enter the replay.
#[derive(Default)]
pub struct KeyDebounce {
    released: [Option<f64>; 2],
    pen_position: bool,
    tip: bool,
    mouse_left: bool,
}
impl KeyDebounce {
    fn apply(&mut self, f: &mut Frame, event: GameplayInput, rect: egui::Rect, s: &Settings) {
        use GameplayInputKind::*;
        match event.kind {
            Pen { pressed } => {
                self.pen_position = true;
                f.pos = convert(event.pos, rect, 1.);
                self.tip = pressed;
            }
            PenLeave => self.tip = false,
            Move => {
                self.pen_position = false;
                f.pos = convert(event.pos, rect, s.sensitivity);
            }
            Button { mask, pressed } => {
                let Ok(mask) = u8::try_from(mask) else { return };
                // Raw keyboard packets carry the untransformed OS cursor.
                if mask >= 4 || !self.pen_position {
                    self.pen_position = false;
                    f.pos = convert(event.pos, rect, s.sensitivity);
                }
                if mask == 4 {
                    self.mouse_left = pressed && s.mouse_buttons;
                } else if mask < 4 || s.mouse_buttons {
                    self.button(&mut f.keys, mask, pressed, event.ms, s);
                }
            }
        }
        // Both devices share M1 in scores and replays.
        self.button(&mut f.keys, 4, self.mouse_left || self.tip, event.ms, s);
    }

    pub fn button(&mut self, keys: &mut u8, mask: u8, pressed: bool, ms: f64, settings: &Settings) {
        if settings.key_debounce && (mask == 1 || mask == 2) {
            let index = usize::from(mask - 1);
            if pressed {
                if self.released[index]
                    .is_some_and(|last| ms - last < settings.key_debounce_ms as f64)
                {
                    return;
                }
            } else if *keys & mask != 0 {
                self.released[index] = Some(ms);
            }
        }
        if pressed {
            *keys |= mask;
        } else {
            *keys &= !mask;
        }
    }
}

#[allow(clippy::too_many_arguments)] // Shared by the simulation worker and the inline replay harness.
pub fn raw(
    game: &mut Game,
    frames: &mut Vec<Frame>,
    chart: &Chart,
    settings: &Settings,
    debounce: &mut KeyDebounce,
    events: Vec<GameplayInput>,
    rect: egui::Rect,
    now: f64,
) {
    let mut f = game.input;
    let offset = delay(settings, chart, chart.config.rate());
    for event in events {
        f.ms = (event.ms - offset).clamp(f.ms, now);
        debounce.apply(&mut f, event, rect, settings);
        record(game, frames, chart, f);
        if game.health.failed {
            return;
        }
    }
    record(game, frames, chart, Frame { ms: now, ..f });
}

impl App {
    pub fn spawn_frame(&mut self, ctx: &Context, shared: &Arc<Mutex<Audio>>, slot: &Slot) {
        let begin = std::time::Instant::now();
        ritsu_client::shortcuts::install(ctx, &self.settings);
        self.profile_poll(ctx);
        if !self.ui.settings_open() && !ctx.wants_keyboard_input() {
            self.monitor.shortcut(ctx, self.settings.performance);
        }
        let prepare = self.prepare_frame(ctx);
        let lock_start = std::time::Instant::now();
        let mut audio = shared.lock().unwrap();
        self.profiler.audio_wait(lock_start.elapsed());
        if let Some(live) = slot.lock().unwrap().take() {
            self.game = live.game;
            self.chart = Some(live.chart);
            self.bank = live.bank;
            self.frames = live.frames;
            self.debounce = live.debounce;
        }
        if let Err(e) = prepare {
            self.load_error(&mut audio, e);
        } else {
            self.guided_frame(ctx, &mut audio);
        }
        let map_ms = self.game.input.ms;
        if self.screen == Screen::Playing
            && !self.loader.armed
            && self.playback.is_none()
            && !self.synthetic
            && self.bot.is_none()
        {
            *slot.lock().unwrap() = Some(Live {
                game: std::mem::take(&mut self.game),
                frames: std::mem::take(&mut self.frames),
                chart: self.chart.take().unwrap(),
                bank: std::mem::take(&mut self.bank),
                rect: ritsu_client::game_field(ctx.screen_rect(), &self.settings),
                settings: self.settings.clone(),
                debounce: std::mem::take(&mut self.debounce),
            })
        }
        let metrics = audio.take_metrics();
        drop(audio);
        self.monitor
            .present(ctx, self.settings.performance, begin, metrics);
        self.profile_frame(ctx, begin, map_ms, metrics);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debounce_uses_each_keys_last_accepted_release_and_leaves_mouse_unchanged() {
        let settings = Settings {
            key_debounce: true,
            key_debounce_ms: 15,
            ..Default::default()
        };
        let mut filter = KeyDebounce::default();
        let mut keys = 0;
        filter.button(&mut keys, 1, true, 100., &settings);
        assert_eq!(keys, 1);
        filter.button(&mut keys, 1, false, 110., &settings);
        filter.button(&mut keys, 1, true, 124., &settings);
        assert_eq!(keys, 0);
        filter.button(&mut keys, 2, true, 124., &settings);
        assert_eq!(keys, 2);
        filter.button(&mut keys, 1, false, 124., &settings);
        filter.button(&mut keys, 1, true, 125., &settings);
        assert_eq!(keys, 3);
        filter.button(&mut keys, 4, true, 126., &settings);
        filter.button(&mut keys, 4, false, 127., &settings);
        filter.button(&mut keys, 4, true, 128., &settings);
        assert_eq!(keys, 7);
    }

    #[test]
    fn tablet_keeps_keyboard_aim_and_shares_clicks_with_mouse() {
        use GameplayInputKind::*;
        let s = Settings {
            sensitivity: 2.,
            ..Default::default()
        };
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(512., 384.));
        let mut f = Frame {
            ms: 0.,
            pos: [0.; 2],
            keys: 0,
        };
        let mut filter = KeyDebounce::default();
        let mut send = |kind, pos| {
            filter.apply(&mut f, GameplayInput { ms: 0., kind, pos }, rect, &s);
            (f.pos, f.keys)
        };
        let p = [300., 200.];
        assert_eq!(send(Pen { pressed: true }, p), (p, 4));
        assert_eq!(
            send(
                Button {
                    mask: 1,
                    pressed: true
                },
                [0.; 2]
            ),
            (p, 5)
        );
        assert_eq!(
            send(
                Button {
                    mask: 4,
                    pressed: true
                },
                p
            ),
            ([344., 208.], 5)
        );
        assert_eq!(send(PenLeave, [0.; 2]).1, 5);
        assert_eq!(
            send(
                Button {
                    mask: 4,
                    pressed: false
                },
                p
            )
            .1,
            1
        );
    }

    #[test]
    fn default_settings_accept_rapid_taps() {
        let settings = Settings::default();
        let mut filter = KeyDebounce::default();
        let mut keys = 0;
        filter.button(&mut keys, 1, true, 100., &settings);
        filter.button(&mut keys, 1, false, 101., &settings);
        filter.button(&mut keys, 1, true, 102., &settings);
        assert_eq!(keys, 1);
        let old: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(
            old,
            Settings {
                hit_lighting: false,
                hit_effect: ritsu_contracts::HitEffect::Classic,
                ..settings
            }
        );
    }
}
