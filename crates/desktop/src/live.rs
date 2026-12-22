//! Native input is timestamped by the capture thread. This worker advances the
//! ruleset and plays samples between presents, including during a render stall.
use super::*;
use ritsu_framework::{GameplayInput, GameplayInputKind};
use std::sync::{Arc, Mutex};

pub struct Live {
    pub game: Game,
    pub frames: Vec<Frame>,
    pub chart: Chart,
    pub bank: bank::Bank,
    pub rect: egui::Rect,
    pub settings: Settings,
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
                                    state.chart.info.duration_ms,
                                )
                                .max(state.game.input.ms);
                                raw(
                                    &mut state.game,
                                    &mut state.frames,
                                    &state.chart,
                                    &state.settings,
                                    events,
                                    state.rect,
                                    now,
                                );
                                state.bank.play(&mut audio, &mut state.game);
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

pub fn time(settings: &Settings, position: f64, duration: f64) -> f64 {
    (position - settings.offset_ms as f64).clamp(0., duration + 1000.)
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
pub fn raw(
    game: &mut Game,
    frames: &mut Vec<Frame>,
    chart: &Chart,
    settings: &Settings,
    events: Vec<GameplayInput>,
    rect: egui::Rect,
    now: f64,
) {
    let mut f = game.input;
    for event in events {
        f.ms = (event.ms - settings.offset_ms as f64).clamp(f.ms, now);
        f.pos = convert(event.pos, rect, settings.sensitivity);
        if let GameplayInputKind::Button { mask, pressed } = event.kind {
            if settings.mouse_buttons || mask < 4 {
                if pressed {
                    f.keys |= mask
                } else {
                    f.keys &= !mask
                }
            }
        }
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
        self.profile_poll(ctx);
        let keys = self.settings.keys;
        let shortcut_bound = keys.contains(&122) && (keys.contains(&162) || keys.contains(&163));
        if self.screen != Screen::Playing || !shortcut_bound {
            self.monitor.shortcut(ctx, self.settings.performance);
        }
        let mut audio = shared.lock().unwrap();
        if let Some(live) = slot.lock().unwrap().take() {
            self.game = live.game;
            self.chart = Some(live.chart);
            self.bank = live.bank;
            self.frames = live.frames;
        }
        self.frame(ctx, &mut audio);
        let map_ms = self.game.input.ms;
        if self.screen == Screen::Playing && self.playback.is_none() && !self.synthetic {
            *slot.lock().unwrap() = Some(Live {
                game: std::mem::take(&mut self.game),
                frames: std::mem::take(&mut self.frames),
                chart: self.chart.take().unwrap(),
                bank: std::mem::take(&mut self.bank),
                rect: ritsu_client::field(ctx.screen_rect()),
                settings: self.settings.clone(),
            })
        }
        let metrics = audio.take_metrics();
        drop(audio);
        self.monitor
            .present(ctx, self.settings.performance, begin, metrics);
        self.profile_frame(ctx, begin, map_ms, metrics);
    }
}
