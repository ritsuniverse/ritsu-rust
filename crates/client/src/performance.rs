//! The counters of the bottom right corner: frames, their length, the input.
use crate::theme::{BACKGROUND, BLUE, CONTROL, CYAN, GOLD, LILAC, LIME, PINK, SECONDARY, TEXT};
use egui::{Align2, Color32, Mesh, Painter, Pos2, Rect, Shape, pos2, vec2};
use ritsu_contracts::Performance;
use ritsu_framework::ui::{Grid, Label, Panel, Region};
use ritsu_lang::{fill, tr};

#[derive(Default)]
pub struct PerformanceView {
    pub fps: f64,
    pub frame_ms: f64,
    pub max_ms: f64,
    pub p99_ms: f64,
    pub ticks: f64,
    pub events: f64,
    pub input_ms: Option<f64>,
    pub native: bool,
    pub update_ms: f64,
    pub sim_ms: f64,
    pub pacer_ms: f64,
    pub buffer_ms: f64,
    pub cache_mb: f64,
    pub latency: Option<f64>,
    pub history: Vec<[f32; 6]>,
}

/// In units.
const LINE: f32 = 3.2;
const PAD: f32 = 1.2;
const WIDE: f32 = 46.;
const ROW: f32 = 3.6;
const FOOT: f32 = 2.2;

fn ms(value: f64) -> String {
    format!("{value:.2} ms")
}
fn maybe(value: Option<f64>) -> String {
    value.map_or_else(|| "—".into(), ms)
}

/// The usual panel of the client, light enough to play next to it.
fn back(p: &Painter, rect: Rect, u: f32) {
    Panel::new(BACKGROUND.gamma_multiply(0.9))
        .rounded(0.8 * u)
        .paint(p, Region::new(rect));
}

pub fn show(ctx: &egui::Context, mode: Performance, v: &PerformanceView) {
    if mode == Performance::Off {
        return;
    }
    let p = &crate::screen_overlay(ctx);
    let screen = ctx.screen_rect();
    let u = Grid::new(screen).unit;
    let corner = screen.right_bottom() - vec2(0.8, 0.8) * u;
    if mode == Performance::Advanced {
        let height = 2. * PAD + LINE + 6. * ROW + 3. * FOOT;
        let rect = Rect::from_min_max(corner - vec2(WIDE, height) * u, corner);
        return details(p, rect, u, v);
    }
    let mut told = vec![(format!("{:.0}", v.fps), "FPS")];
    if mode == Performance::Basic {
        told.push((format!("{:.2}", v.frame_ms), "ms"));
        told.push((maybe(v.latency), tr("perf.input")));
    }
    line(p, corner, u, &told);
}

/// Numbers and what they are. A digit more or less moves nothing: every number
/// has room for a wide one.
fn line(p: &Painter, corner: Pos2, u: f32, told: &[(String, &str)]) {
    let ctx = p.ctx();
    let number = Label::new(1.6 * u, TEXT).bold().tabular();
    let name = Label::new(1.3 * u, SECONDARY);
    let widths: Vec<_> = told
        .iter()
        .map(|(value, unit)| {
            let usual = if unit.len() > 3 { "00.00 ms" } else { "0000" };
            let first = number.measure(ctx, value).x;
            let first = first.max(number.measure(ctx, usual).x);
            (first, name.measure(ctx, unit).x)
        })
        .collect();
    let gaps = 0.5 * told.len() as f32 + 1.6 * (told.len() - 1) as f32 + 2. * PAD;
    let width = widths.iter().map(|(a, b)| a + b).sum::<f32>() + gaps * u;
    let rect = Rect::from_min_max(corner - vec2(width, LINE * u), corner);
    back(p, rect, u);
    let mut x = rect.left() + PAD * u;
    for ((value, unit), (first, second)) in told.iter().zip(widths) {
        let cell = |x: f32, width: f32| {
            let size = vec2(width + 0.1 * u, rect.height());
            Region::new(Rect::from_min_size(pos2(x, rect.top()), size))
        };
        number.paint(p, cell(x, first), Align2::RIGHT_CENTER, value);
        x += first + 0.5 * u;
        name.paint(p, cell(x, second), Align2::LEFT_CENTER, unit);
        x += second + 1.6 * u;
    }
}

fn details(p: &Painter, rect: Rect, u: f32, v: &PerformanceView) {
    back(p, rect, u);
    let inner = rect.shrink(PAD * u);
    let cell = |x: f32, y: f32, width: f32, height: f32| {
        Rect::from_min_size(inner.min + vec2(x, y) * u, vec2(width, height) * u)
    };
    let wide = inner.width() / u;
    let small = Label::new(1.3 * u, SECONDARY).tabular();
    let head = cell(0., 0., wide, LINE - 0.6);
    let fps = format!("{:.0} FPS", v.fps);
    let big = Label::new(1.9 * u, TEXT).bold().tabular();
    big.paint(p, Region::new(head), Align2::LEFT_CENTER, &fps);
    let slow = format!(
        "{} {} · {} {}",
        tr("perf.one_percent"),
        ms(v.p99_ms),
        tr("perf.slowest"),
        ms(v.max_ms)
    );
    let right = Region::new(head.with_min_x(head.left() + 10. * u));
    small.paint(p, right, Align2::RIGHT_CENTER, &slow);

    let rows = [
        (tr("perf.frame"), PINK, ms(v.frame_ms)),
        (tr("perf.update"), BLUE, ms(v.update_ms)),
        (tr("perf.play"), LIME, ms(v.sim_ms)),
        (tr("perf.queue"), GOLD, maybe(v.input_ms)),
        (tr("perf.limiter"), LILAC, ms(v.pacer_ms)),
        (tr("perf.input"), CYAN, maybe(v.latency)),
    ];
    let named = Label::new(1.4 * u, SECONDARY);
    let number = Label::new(1.5 * u, TEXT).bold().tabular();
    for (row, (name, ink, value)) in rows.into_iter().enumerate() {
        let y = LINE + row as f32 * ROW;
        let at = Region::new(cell(0., y, 12.5, ROW));
        named.paint(p, at, Align2::LEFT_CENTER, name);
        let at = Region::new(cell(12.6, y, 7.6, ROW));
        number.paint(p, at, Align2::RIGHT_CENTER, &value);
        let past = || v.history.iter().map(|all| all[row]);
        let peak = past().fold(0.1_f32, f32::max);
        curve(p, cell(21.2, y + 0.4, 15., ROW - 0.8), u, ink, peak, past());
        let said = fill("perf.peak", &[("n", &format!("{peak:.1}"))]);
        let at = Region::new(cell(36.6, y, wide - 36.6, ROW));
        small.paint(p, at, Align2::RIGHT_CENTER, &said);
    }

    let buffer = maybe((v.buffer_ms > 0.).then_some(v.buffer_ms));
    let key = crate::shortcuts::Command::Stats.active(p.ctx()).label();
    let raw = if v.native {
        tr("perf.raw")
    } else {
        tr("perf.no_raw")
    };
    let (ticks, events) = (format!("{:.0}", v.ticks), format!("{:.0}", v.events));
    let size = format!("{:.1}", v.cache_mb);
    let lines = [
        fill("perf.rates", &[("ticks", &ticks), ("events", &events)]),
        fill("perf.audio", &[("buffer", &buffer), ("size", &size)]),
        format!("{raw} · {}", fill("perf.close", &[("key", &key)])),
    ];
    for (n, text) in lines.iter().enumerate() {
        let y = LINE + 6. * ROW + FOOT * n as f32;
        let at = Region::new(cell(0., y, wide, FOOT));
        small.paint(p, at, Align2::LEFT_CENTER, text);
    }
}

/// The last five seconds of one of them, as bars in one drawing.
fn curve(
    p: &Painter,
    rect: Rect,
    u: f32,
    ink: Color32,
    peak: f32,
    past: impl ExactSizeIterator<Item = f32>,
) {
    p.rect_filled(rect, 0.4 * u, CONTROL.gamma_multiply(0.6));
    let step = rect.width() / past.len().max(1) as f32;
    let mut mesh = Mesh::default();
    for (i, value) in past.enumerate() {
        if value > 0. {
            let height = (value / peak * rect.height()).max(1.);
            let left = rect.left() + step * i as f32;
            let min = pos2(left, rect.bottom() - height);
            let max = pos2(left + step, rect.bottom());
            mesh.add_colored_rect(Rect::from_min_max(min, max), ink);
        }
    }
    p.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_framework::ui::painted;

    #[test]
    fn every_counter_fits_in_every_language() {
        let view = PerformanceView {
            fps: 1000.,
            frame_ms: 16.67,
            max_ms: 123.45,
            p99_ms: 23.45,
            ticks: 1000.,
            events: 8000.,
            input_ms: Some(12.34),
            native: true,
            update_ms: 10.12,
            sim_ms: 10.12,
            pacer_ms: 16.12,
            buffer_ms: 10.67,
            cache_mb: 123.4,
            latency: Some(23.45),
            history: vec![[25.; 6]; 100],
        };
        let modes = [Performance::Fps, Performance::Basic, Performance::Advanced];
        let mut wide = Vec::new();
        for (code, _) in ritsu_lang::all() {
            for mode in modes {
                for size in [vec2(1920., 1080.), vec2(1024., 768.)] {
                    let ctx = egui::Context::default();
                    painted(&ctx);
                    let screen = Rect::from_min_size(Pos2::ZERO, size);
                    ritsu_lang::with(code, || {
                        let input = egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        };
                        let _ = ctx.run(input, |ctx| show(ctx, mode, &view));
                    });
                    let texts = painted(&ctx);
                    assert!(!texts.is_empty());
                    for text in texts {
                        if text.cut || !screen.contains_rect(text.rect) {
                            wide.push(format!("{code} {mode:?} {size:?} {}", text.text));
                        }
                    }
                }
            }
        }
        assert!(wide.is_empty(), "{wide:#?}");
    }
}
