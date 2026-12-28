//! One element of the skin, alone and large. It moves under the pointer, and
//! the cursor follows it.
use super::*;
use crate::{gameplay::GameplayState, skin::look::Size};
use ritsu_contracts::{GameplaySnapshot, Judged, Kind, Object, Settings, Stats, advanced::NONE};
use std::sync::Arc;

/// How far a playfield goes on each side of the middle of the view.
const FIELD: [f32; 2] = [256., 192.];

#[derive(Default)]
pub(super) struct Element {
    state: GameplayState,
    settings: Option<Box<Settings>>,
    since: Option<f64>,
    path: Option<(u32, Arc<[[f32; 2]]>)>,
}

/// Results that follow each other, so that all their colours are seen.
const RESULTS: [u32; 4] = [300, 100, 50, 0];

impl Element {
    pub fn reset(&mut self) {
        self.state.reset();
        self.since = None;
    }

    pub fn show(&mut self, ui: &Ui, area: Rect, p: &Project<'_>, category: Category, combo: usize) {
        let ctx = ui.ctx();
        let hover = ui
            .interact(area, Id::new("skin-element"), Sense::hover())
            .hover_pos();
        let now = ctx.input(|i| i.time);
        if hover.is_some() {
            if self.since.is_none() {
                self.state.reset();
            }
            ctx.request_repaint();
        } else if self.since.take().is_some() {
            self.state.reset();
        }
        let ms = hover.map(|_| (now - *self.since.get_or_insert(now)) * 1000.);
        let settings = self.settings.get_or_insert_with(|| {
            Box::new(Settings {
                show_hud: false,
                playfield_scale: 100,
                playfield_x: 50,
                playfield_y: 50,
                auto_cursor_size: false,
                cursor_scale: 2.6,
                trail: true,
                numbers: true,
                hit_lighting: true,
                snake_in: false,
                snake_out: false,
                cursor_ripples: false,
                playfield_border: false,
                low_health_red: false,
                ..Default::default()
            })
        });
        let look = &p.game.skin().look;
        let field = crate::theme::game_field(area, settings);
        let scale = field.width() / 512.;
        let half = area.height() * 0.5 / scale;
        let on_field = |at: egui::Pos2| {
            let at = (at - field.min) / scale;
            [at.x, at.y]
        };
        let object = |kind, pos, start: f64, end: f64| Object {
            index: 0,
            combo_start: start,
            decoy: None,
            flick: None,
            pos,
            start,
            end,
            kind,
            number: 1,
            combo_index: combo,
            map_colour: None,
            marks: Default::default(),
        };
        let mut hits = vec![];
        let mut cursor = [-9999.; 2];
        let mut pressed = false;
        let mut radius = 36.;
        let mut spun = (0., 0.);
        let mut objects = vec![];
        let mut leaving = vec![];
        let mut time = ms.unwrap_or(0.);
        match category {
            Category::Circles => {
                const CYCLE: f64 = 1500.;
                let size = look.size(Size::Circle).max(0.01);
                radius = (half * 0.5).min(half * 0.92 / size);
                // At rest, the approach circle is halfway.
                let time_in = ms.map_or(560., |ms| ms % CYCLE);
                let turn = (time / CYCLE) as usize;
                time = turn as f64 * CYCLE + time_in;
                let start = turn as f64 * CYCLE + 1000.;
                if time < start {
                    objects.push(object(Kind::Circle, FIELD, start, start));
                } else {
                    let result = RESULTS[turn % 4];
                    hits.push((FIELD, result, start));
                    let mut circle = object(Kind::Circle, FIELD, start, start);
                    circle.marks.head = Some(Judged { result, at: start });
                    leaving.push(circle);
                }
            }
            Category::Sliders => {
                let size = look.size(Size::Slider).max(0.01);
                radius = (half * 0.34).min(half * 0.55 / size);
                let wide = area.width() / scale;
                let key = wide.to_bits();
                if self.path.as_ref().is_none_or(|path| path.0 != key) {
                    self.path = Some((key, arc(wide, half * 2.)));
                }
                let path = self.path.as_ref().unwrap().1.clone();
                const CYCLE: f64 = 2800.;
                let time_in = ms.map_or(1200., |ms| ms % CYCLE);
                let start = (time / CYCLE).floor() * CYCLE + 600.;
                time = start - 600. + time_in;
                let kind = Kind::Slider {
                    path: path.clone(),
                    repeats: 2,
                    tick_positions: vec![],
                };
                pressed = time >= start;
                if time < start + 2000. {
                    objects.push(object(kind, path[0], start, start + 2000.));
                }
            }
            Category::Spinners => {
                let time_in = ms.map_or(900., |ms| ms % 3000.);
                time = (time / 3000.).floor() * 3000. + time_in;
                let start = time - time_in;
                spun = ((time_in / 3000.) as f32, (time_in / 1000. * 13.) as f32);
                objects.push(object(Kind::Spinner, FIELD, start, start + 3000.));
            }
            _ => {
                pressed = hover.is_some() && ctx.input(|i| i.pointer.primary_down());
                cursor = hover.map_or(FIELD, on_field);
                if hover.is_some() {
                    ctx.set_cursor_icon(egui::CursorIcon::None);
                }
            }
        }
        let stats = Stats::default();
        let view = GameplaySnapshot {
            mods: 0,
            config: &NONE,
            settings,
            stats: &stats,
            objects: &objects,
            time_ms: time,
            replay: true,
            duration_ms: f64::MAX,
            first_hit_ms: 0.,
            preempt_ms: 1000.,
            radius,
            cursor,
            show_cursor: category == Category::Cursor,
            timing: &[],
            windows: [30., 80., 140.],
            health: 1.,
            break_progress: 0.,
            failed: false,
            tracking: pressed,
            pressed,
            keys: u8::from(pressed),
            spinner_progress: spun.0,
            spinner_angle: spun.1,
            spinner_rpm: 0.,
            leaving: &leaving,
            beat: None,
            presses: [0; 4],
            hits: &hits,
            last_hit: None,
        };
        self.state.draw_in(ui.layer_id(), area);
        p.game.draw_alone(ctx, &mut self.state, area, &view);
    }
}

/// A curve from side to side, in the playfield.
fn arc(wide: f32, high: f32) -> Arc<[[f32; 2]]> {
    let at = |x: f32, y: f32| [FIELD[0] + (x - 0.5) * wide, FIELD[1] + (y - 0.5) * high];
    let [a, b, c] = [at(0.2, 0.66), at(0.5, 0.02), at(0.8, 0.66)];
    (0..=80)
        .map(|i| {
            let t = i as f32 / 80.;
            let mix = |n: usize| (1. - t).powi(2) * a[n] + 2. * t * (1. - t) * b[n] + t * t * c[n];
            [mix(0), mix(1)]
        })
        .collect()
}
