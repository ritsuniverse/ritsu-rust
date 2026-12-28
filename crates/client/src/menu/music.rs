//! What moves with the music. The state is updated once a frame, then drawn.
use super::BARS;
use egui::{Color32, Mesh, Painter, Pos2, Rect, Stroke, pos2, vec2};
use ritsu_contracts::home::Beat;
use ritsu_framework::ui::motion::out_quint;
use std::f32::consts::TAU;

/// Longest step, so a slow frame does not throw everything away.
const STEP: f32 = 0.05;
const FOUNTAIN: f32 = 0.8;
/// Stars per second from each side.
const FLOW: f32 = 240.;
const TINTS: [Color32; 3] = [
    Color32::WHITE,
    Color32::from_rgb(205, 176, 251),
    Color32::from_rgb(158, 201, 255),
];

/// Positions are fractions of the window, sizes fractions of its height.
#[derive(Clone, Copy, Debug)]
pub(super) struct Star {
    pub x: f32,
    pub y: f32,
    speed: [f32; 2],
    turn: f32,
    spin: f32,
    size: f32,
    life: f32,
    tint: usize,
}

/// A side of the window lit for one beat.
#[derive(Clone, Copy, Default)]
struct Flash {
    age: f32,
    length: f32,
    peak: f32,
}

impl Flash {
    fn opacity(self) -> f32 {
        if self.length <= 0. || self.age >= self.length {
            return 0.;
        }
        let rise = (0.065 / self.length).min(0.3);
        let t = self.age / self.length;
        if t < rise {
            self.peak * t / rise
        } else {
            self.peak * (1. - ((t - rise) / (1. - rise)).powf(1.7))
        }
    }
}

pub(super) struct Music {
    pub bars: [f32; BARS],
    pub glow: f32,
    /// Opacity of the left and right edges.
    pub sides: [f32; 2],
    pub stars: Vec<Star>,
    beat: Option<Beat>,
    flashes: [Flash; 2],
    /// Age and direction of the current fountains.
    fountain: Option<(f32, f32)>,
    owed: f32,
    random: u64,
}

impl Default for Music {
    fn default() -> Self {
        Self {
            bars: [0.; BARS],
            glow: 0.,
            sides: [0.; 2],
            stars: vec![],
            beat: None,
            flashes: Default::default(),
            fountain: None,
            owed: 0.,
            random: 0x9e37_79b9_7f4a_7c15,
        }
    }
}

impl Music {
    /// From 0 to 1.
    fn chance(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        (self.random >> 40) as f32 / (1 << 24) as f32
    }

    /// Without a beat, nothing new starts.
    pub fn update(&mut self, seconds: f32, beat: Option<Beat>, levels: &[f32; BARS]) {
        let dt = seconds.clamp(0., STEP);
        let frames = dt * 60.;
        let fall = 0.955_f32.powf(frames);
        for (i, bar) in self.bars.iter_mut().enumerate() {
            // Four times around the logo, low notes to high ones.
            let level = levels[(i % 25) * 4 + i / 25];
            let level = if level.is_finite() { level } else { 0. };
            *bar = (*bar * fall).max(level.clamp(0., 1.));
            if *bar < 0.001 {
                *bar = 0.;
            }
        }
        self.glow *= 0.93_f32.powf(frames);
        if self.glow < 0.001 {
            self.glow = 0.;
        }
        for flash in &mut self.flashes {
            flash.age += dt;
        }
        if let Some(new) = beat {
            self.follow(new);
        }
        self.beat = beat;
        self.sides = self.flashes.map(Flash::opacity);
        self.pour(dt);
    }

    fn follow(&mut self, new: Beat) {
        let old = self.beat;
        if new.kiai && !old.is_some_and(|old| old.kiai) {
            let way = (self.chance() * 3.).floor() - 1.;
            self.fountain = Some((0., way));
        }
        if old.is_some_and(|old| old.index == new.index) {
            return;
        }
        if new.kiai {
            self.glow = 1.;
        }
        // A jump in the song is not a beat.
        if !old.is_some_and(|old| old.index + 1 == new.index) {
            return;
        }
        for (side, flash) in self.flashes.iter_mut().enumerate() {
            let (due, peak) = if new.kiai {
                (new.index.rem_euclid(2) == side as i64, 0.62)
            } else {
                (new.index.rem_euclid(4) == 0, 0.34)
            };
            if due {
                *flash = Flash {
                    age: 0.,
                    length: (new.length_ms / 1000.).clamp(0.1, 2.),
                    peak,
                };
            }
        }
    }

    fn pour(&mut self, dt: f32) {
        self.stars.retain_mut(|star| {
            star.x += star.speed[0] * dt;
            star.y += star.speed[1] * dt;
            star.speed[1] += 1.15 * dt;
            star.turn += star.spin * dt;
            star.life -= 0.62 * dt;
            star.life > 0. && star.y < 1.04
        });
        let Some((age, way)) = self.fountain else {
            return;
        };
        self.fountain = (age + dt < FOUNTAIN).then_some((age + dt, way));
        self.owed += FLOW * dt;
        while self.owed >= 1. {
            self.owed -= 1.;
            for (x, way) in [(0.13, way), (0.87, -way)] {
                let sweep = way * (age / FOUNTAIN * 2. - 1.) * 0.22;
                let star = Star {
                    x,
                    y: 1.01,
                    speed: [
                        sweep + (self.chance() - 0.5) * 0.09,
                        -1.05 - 0.3 * self.chance(),
                    ],
                    turn: self.chance() * TAU,
                    spin: (self.chance() - 0.5) * 7.,
                    size: (0.5 + 0.7 * self.chance()) / 90.,
                    life: 1.,
                    tint: match self.chance() {
                        0. ..0.3 => 0,
                        0.3..0.65 => 1,
                        _ => 2,
                    },
                };
                self.stars.push(star);
            }
        }
    }

    /// Something still moves without the music.
    pub fn moving(&self) -> bool {
        self.glow > 0.
            || self.fountain.is_some()
            || !self.stars.is_empty()
            || self.sides != [0.; 2]
            || self.bars.iter().any(|b| *b > 0.)
    }

    /// Bars and rings behind the logo. `opened` is the age of the last opening.
    pub fn around(&self, p: &Painter, center: Pos2, logo: f32, time: f64, opened: f32) {
        let size = logo * 2.;
        let ink = |alpha: f32| {
            Color32::from_rgba_unmultiplied(247, 244, 255, (alpha * 255.).round() as u8)
        };
        let color = ink(0.22 + 0.16 * self.glow);
        let mut mesh = Mesh::default();
        let turn = (time / 9.).rem_euclid(f64::from(TAU)) as f32;
        for (i, level) in self.bars.iter().enumerate() {
            if *level <= 0. {
                continue;
            }
            let along = egui::Vec2::angled(turn + i as f32 / BARS as f32 * TAU);
            let across = along.rot90() * size * 0.00475;
            let from = center + along * size * 0.268;
            let to = from + along * size * 0.2 * *level;
            let at = mesh.vertices.len() as u32;
            for corner in [from - across, from + across, to + across, to - across] {
                mesh.colored_vertex(corner, color);
            }
            mesh.add_triangle(at, at + 1, at + 2);
            mesh.add_triangle(at, at + 2, at + 3);
        }
        p.add(mesh);
        let ring = |radius: f32, alpha: f32, width: f32| {
            p.circle_stroke(center, radius * size, Stroke::new(width, ink(alpha)));
        };
        if let Some(beat) = self.beat {
            let out = out_quint(beat.phase.clamp(0., 1.));
            ring(0.25 * (1. + 0.06 * out), 0.3 * (1. - out), size * 0.008);
        }
        let t = (opened - 0.2) / 0.3;
        if (0. ..1.).contains(&t) {
            let left = 1. - t;
            let width = size * 0.014 * left + 1.;
            ring(0.25 * (1. + 0.22 * t), 0.8 * left * left, width);
        }
    }

    pub fn edges(&self, p: &Painter, screen: Rect, u: f32) {
        for (side, opacity) in self.sides.into_iter().enumerate() {
            if opacity <= 0. {
                continue;
            }
            let light = 0.6 * opacity;
            // Without alpha, the colour adds to the background.
            let blue = Color32::from_rgba_premultiplied(
                (102. * light) as u8,
                (204. * light) as u8,
                (255. * light) as u8,
                0,
            );
            let (from, to) = if side == 0 {
                (screen.left(), screen.left() + 20. * u)
            } else {
                (screen.right(), screen.right() - 20. * u)
            };
            let mut mesh = Mesh::default();
            for (x, color) in [(from, blue), (to, Color32::TRANSPARENT)] {
                mesh.colored_vertex(pos2(x, screen.top()), color);
                mesh.colored_vertex(pos2(x, screen.bottom()), color);
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(1, 2, 3);
            p.add(mesh);
        }
    }

    pub fn fountains(&self, p: &Painter, screen: Rect) {
        let mut mesh = Mesh::default();
        for star in &self.stars {
            let color = TINTS[star.tint].gamma_multiply((star.life * 1.6).min(1.));
            let center = screen.min + vec2(star.x, star.y) * screen.size();
            let at = mesh.vertices.len() as u32;
            mesh.colored_vertex(center, color);
            for i in 0..10_u32 {
                let radius = if i % 2 == 0 { 1. } else { 0.45 };
                let along = egui::Vec2::angled(star.turn + i as f32 * TAU / 10.);
                let point = center + along * radius * star.size * screen.height();
                mesh.colored_vertex(point, color);
                mesh.add_triangle(at, at + 1 + i, at + 1 + (i + 1) % 10);
            }
        }
        p.add(mesh);
    }
}
