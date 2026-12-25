//! Adapted from Ritsu's V2ResultsPanel and V2ResultsFooter.
//! Copyright (c) ppy Pty Ltd <contact@ppy.sh>. MIT licence.
use crate::{
    controls::{self, FooterModule, Icon, plate},
    scene::LibraryHeading,
    theme::*,
};
use egui::{
    Align2, Color32, Context, FontId, Painter, Pos2, Rect, ScrollArea, Sense, Stroke, Ui,
    UiBuilder, vec2,
};
use ritsu_contracts::{Action, MapInfo, ResultReport, View};
mod analysis;
mod modern;
mod native;
mod ring;
#[cfg(test)]
#[path = "results/tests.rs"]
mod screen_tests;
mod timeline;
pub(crate) use modern::State;
pub use native::{Judgements, NativeResult};
use ritsu_contracts::interface::{InterfaceSettings, Slot};

/// The player placed the panels of the results elsewhere.
pub(super) fn moved(layout: &InterfaceSettings) -> bool {
    Slot::RESULTS.iter().any(|&slot| {
        layout.placement(slot) != Default::default() || layout.alignment(slot).is_some()
    })
}

#[derive(Clone, Copy)]
enum Panel<'a> {
    Standard(&'a View<'a>, Option<&'a ResultReport>),
    Native(&'a NativeResult<'a>, Option<&'a MapInfo>),
}

const WIDE: egui::Vec2 = vec2(1200., 636.);
const NARROW: egui::Vec2 = vec2(480., 1180.);

pub(super) fn show(
    ctx: &Context,
    view: &View<'_>,
    action: &mut Action,
    heading: &mut LibraryHeading,
    report: Option<&ResultReport>,
    collections: &mut bool,
) {
    render(
        ctx,
        Panel::Standard(view, report),
        &view.settings.interface,
        action,
        heading,
        collections,
    );
}

fn render(
    ctx: &Context,
    panel: Panel<'_>,
    layout: &InterfaceSettings,
    action: &mut Action,
    heading: &mut LibraryHeading,
    collections: &mut bool,
) {
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let bounds = ui.max_rect();
            backdrop(ui.painter(), bounds);
            heading.draw_cover(ui, bounds, 0.);
            ui.painter()
                .rect_filled(bounds, 0., BACKGROUND.gamma_multiply(0.58));
            let height = (68. * controls::scale(ui)).min(bounds.height() * 0.2);
            let footer = bounds.with_min_y(bounds.bottom() - height);
            let area = bounds.with_max_y(footer.top());
            let s = (area.width() / WIDE.x).min(area.height() / WIDE.y);
            // Below this scale the captions are too small. Stack and scroll instead.
            if s >= 0.75 {
                draw_panels(ui.painter(), area, s, panel, layout, false);
            } else {
                ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
                    ScrollArea::vertical()
                        .id_salt("results")
                        .auto_shrink(false)
                        .show(ui, |ui| {
                            let width = ui.available_width();
                            let s = (width / NARROW.x).clamp(0.01, 1.25);
                            let (r, _) =
                                ui.allocate_exact_size(vec2(width, NARROW.y * s), Sense::hover());
                            let left = r.center().x - NARROW.x * s * 0.5;
                            draw_panels(
                                ui.painter(),
                                Rect::from_min_size(egui::pos2(left, r.top()), NARROW * s),
                                s,
                                panel,
                                layout,
                                true,
                            );
                        });
                });
            }
            if let Panel::Standard(
                View {
                    error: Some(error), ..
                },
                _,
            ) = panel
            {
                let s = controls::scale(ui).max(1.);
                let strip = area.with_min_y(area.bottom() - 28. * s);
                let p = ui.painter();
                p.rect_filled(strip, 0., BACKGROUND);
                fit(
                    p,
                    strip.center(),
                    Align2::CENTER_CENTER,
                    error,
                    15. * s,
                    strip.width() - 16.,
                    RED,
                );
            }
            actions(ui, footer, panel, action, collections);
        });
}

// Keep reference positions shared with the workshop. The footer remains accessible.
fn frames(area: Rect, s: f32, layout: &InterfaceSettings, narrow: bool) -> [(Slot, Rect); 4] {
    let base = if narrow {
        area.min
    } else {
        egui::pos2(area.left(), area.center().y - WIDE.y * s * 0.5 + 18. * s)
    };
    let right = area.width() / s.max(0.001) - 510.;
    let shapes = if narrow {
        [
            (0., 0., 470., 158.),
            (0., 480., 480., 420.),
            (90., 168., 300., 300.),
            (5., 914., 470., 246.),
        ]
    } else {
        [
            (0., 0., 700., 158.),
            (0., 162., 671., 420.),
            (right + 105., 10., 300., 300.),
            (right, 336., 490., 246.),
        ]
    };
    let unit = (area.width() / 1366.).min(area.height() / 768.);
    std::array::from_fn(|i| {
        let slot = Slot::RESULTS[i];
        let (x, y, w, h) = shapes[i];
        let placement = layout.placement(slot);
        let size = vec2(w, h) * s * placement.scale;
        let mut min = base + vec2(x, y) * s;
        if let Some(a) = layout.alignment(slot) {
            let grid = |n: u8| vec2((n % 3) as f32, (n / 3) as f32) * 0.5;
            min = area.min + area.size() * grid(a.anchor) - size * grid(a.origin);
        }
        (
            slot,
            Rect::from_min_size(min + egui::Vec2::from(placement.offset) * unit, size),
        )
    })
}
pub(crate) fn workshop_frames(screen: Rect, layout: &InterfaceSettings) -> [(Slot, Rect); 4] {
    let area = screen.with_max_y(screen.bottom() - 68. * (screen.height() / 768.));
    let s = (area.width() / WIDE.x).min(area.height() / WIDE.y);
    if s >= 0.75 {
        frames(area, s, layout, false)
    } else {
        let scale = (area.width() / NARROW.x).min(area.height() / NARROW.y);
        frames(
            Rect::from_center_size(area.center(), NARROW * scale),
            scale,
            layout,
            true,
        )
    }
}
fn draw_panels(
    p: &Painter,
    area: Rect,
    s: f32,
    panel: Panel<'_>,
    layout: &InterfaceSettings,
    narrow: bool,
) {
    for (slot, rect) in frames(area, s, layout, narrow) {
        let placement = layout.placement(slot);
        if !placement.visible {
            continue;
        }
        let mut c = Canvas {
            p,
            origin: rect.min,
            s: s * placement.scale,
        };
        match slot {
            Slot::ResultHeader => {
                if narrow {
                    header(&c, 550., 400., panel)
                } else {
                    header(&c, 780., 607., panel)
                }
            }
            Slot::ResultScore => {
                c.origin.y -= 162. * c.s;
                score(&c, if narrow { 350. } else { 541. }, panel)
            }
            Slot::ResultAccuracy => accuracy(p, rect.center(), c.s, panel),
            Slot::ResultPerformance => performance(&c, if narrow { 470. } else { 490. }, panel),
            _ => unreachable!(),
        }
    }
}
#[test]
fn result_layers_stay_independent_after_transfer() {
    use ritsu_contracts::interface::{Alignment, Placement};
    let mut layout = InterfaceSettings::default();
    let screen = Rect::from_min_size(egui::pos2(11., 9.), vec2(1366., 768.));
    let original = workshop_frames(screen, &layout);
    assert!(layout.create("Results"));
    layout.set_placement(
        Slot::ResultScore,
        Placement {
            scale: 0.75,
            ..Default::default()
        },
    );
    layout.set_alignment(
        Slot::ResultScore,
        Some(Alignment {
            anchor: 4,
            origin: 4,
        }),
    );
    let mut copy = InterfaceSettings::default();
    copy.import_set(&layout.export_set().unwrap()).unwrap();
    let changed = workshop_frames(screen, &copy);
    assert_eq!(changed[0], original[0]);
    assert_eq!(changed[2..], original[2..]);
    assert!((changed[1].1.width() / original[1].1.width() - 0.75).abs() < 0.001);
    assert!((changed[1].1.center().x - screen.center().x).abs() < 0.01);
}

/// Design coordinates relative to one group of panels.
#[derive(Clone, Copy)]
struct Canvas<'a> {
    p: &'a Painter,
    origin: Pos2,
    s: f32,
}

impl Canvas<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.s
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), vec2(w, h) * self.s)
    }
    /// Left-aligned text, reduced when a long value would leave its column.
    fn label(&self, x: f32, y: f32, value: &str, size: f32, width: f32, color: Color32) {
        fit(
            self.p,
            self.at(x, y),
            Align2::LEFT_CENTER,
            value,
            size * self.s,
            width * self.s,
            color,
        );
    }
    fn right(&self, x: f32, y: f32, value: &str, size: f32, width: f32, color: Color32) {
        fit(
            self.p,
            self.at(x, y),
            Align2::RIGHT_CENTER,
            value,
            size * self.s,
            width * self.s,
            color,
        );
    }
    /// Metadata of arbitrary length ends with an ellipsis.
    fn title(&self, x: f32, y: f32, value: &str, size: f32, width: f32, color: Color32) {
        let mut job = egui::text::LayoutJob::simple_singleline(
            value.to_owned(),
            FontId::proportional(size * self.s),
            color,
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(width * self.s);
        let galley = self.p.layout_job(job);
        let pos = Align2::LEFT_CENTER
            .anchor_size(self.at(x, y), galley.size())
            .min;
        self.p.galley(pos, galley, color);
    }
}

fn fit(
    p: &Painter,
    point: Pos2,
    align: Align2,
    value: &str,
    size: f32,
    width: f32,
    color: Color32,
) {
    let measured = p
        .layout_no_wrap(value.to_owned(), FontId::proportional(size), color)
        .size()
        .x;
    let ratio = (width / measured.max(1.)).clamp(0.1, 1.);
    text(p, point, align, value, size * ratio, color);
}

fn header(c: &Canvas<'_>, plate_width: f32, width: f32, panel: Panel<'_>) {
    plate(c.p, c.rect(-80., 0., plate_width, 158.), RAISED, SURFACE);
    let (failed, replay, practice, active, map) = match panel {
        Panel::Standard(view, _) => {
            let mut active = view.config.label();
            if view.mods != 0 || !view.config.parameters.is_empty() {
                active.push_str(&format!("   ×{:.2}", view.score_multiplier));
            }
            (
                view.failed,
                view.replay,
                view.config.practice_only(),
                format!("osu!standard   ·   {active}"),
                view.maps.get(view.selected),
            )
        }
        Panel::Native(row, map) => (
            row.failed,
            row.replay,
            false,
            format!("{}   ·   {}", row.judgements.mode(), row.mods),
            map,
        ),
    };
    let title = match (failed, replay, practice) {
        (true, true, _) => "Replay · Failed",
        (true, _, _) => "Failed",
        (_, true, _) => "Replay results",
        (_, _, true) => "Practice results",
        _ => "Results",
    };
    c.label(
        32.,
        24.,
        title,
        19.,
        width * 0.36,
        if failed { RED } else { PINK },
    );
    c.right(32. + width, 24., &active, 17., width * 0.6, TEXT);
    if let Some(map) = map {
        c.title(32., 61., &map.title, 34., width, TEXT);
        c.title(32., 95., &map.artist, 20., width, SECONDARY);
        let details = format!("{}   ·   mapped by {}", map.version, map.creator);
        c.title(32., 131., &details, 20., width, CYAN);
    } else if let Panel::Native(row, _) = panel {
        c.title(32., 89., row.title, 32., width, TEXT);
    }
}

/// `width` is the usable width at the bottom of the slanted panel.
fn score(c: &Canvas<'_>, width: f32, panel: Panel<'_>) {
    let s = c.s;
    plate(
        c.p,
        c.rect(-120., 162., width + 250., 420.),
        SURFACE,
        BACKGROUND,
    );
    c.label(32., 193., "TOTAL SCORE", 16., width, SECONDARY);
    let view = match panel {
        Panel::Native(row, _) => return native::score(c, width, row),
        Panel::Standard(view, _) => view,
    };
    let stats = view.stats;
    c.label(32., 242., &format!("{:08}", stats.score), 68., width, TEXT);

    let step = width / 4.;
    let column = step - 13.;
    let slider = |hits: u32, misses: u32| {
        (
            format!("{hits}/{}", hits + misses),
            if misses == 0 { TEXT } else { RED },
        )
    };
    c.label(32., 307., "MAX COMBO", 16., column, SECONDARY);
    c.label(
        32.,
        342.,
        &format!("{}×", stats.max_combo),
        32.,
        column,
        TEXT,
    );
    // Results without nested judgements cannot tell a clean slider from a break.
    if stats.possible > 0 {
        for (i, (name, (value, color))) in [
            ("TICKS", slider(stats.tick_hits, stats.tick_misses)),
            ("TAILS", slider(stats.tail_hits, stats.tail_misses)),
            ("BONUS", (format!("+{}", stats.bonus), TEXT)),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 32. + step * (i + 1) as f32;
            c.label(x, 307., name, 16., column, SECONDARY);
            c.label(x, 342., &value, 21., column, color);
        }
    }
    for (i, (name, count, tint)) in [
        ("300", stats.n300, CYAN),
        ("100", stats.n100, LIME),
        ("50", stats.n50, BLUE),
        ("Miss", stats.misses, RED),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 32. + step * i as f32;
        plate(c.p, c.rect(x, 375., column, 3.), tint, tint);
        if i > 0 {
            sheared(c.p, c.rect(x - 14., 389., 9., 54.), CONTROL, 6. * s);
        }
        c.label(x, 398., name, 18., column, tint);
        c.label(x, 431., &format!("{count}×"), 30., column, TEXT);
    }
    timing(c.p, c.rect(32., 470., width, 86.), s, view);
}

pub(super) fn grade(view: &View<'_>) -> &'static str {
    let accuracy = view.stats.accuracy().into();
    ritsu_contracts::profiles::grade(accuracy, view.stats.misses, view.failed)
}

// Same thresholds as the gameplay HUD: ScoreProcessor and OsuScoreProcessor (ppy, MIT).
fn accuracy(p: &Painter, center: Pos2, s: f32, panel: Panel<'_>) {
    let (value, rank) = match panel {
        Panel::Standard(view, _) => (view.stats.accuracy(), grade(view)),
        Panel::Native(row, _) => (row.accuracy as f32, row.grade),
    };
    let tint = match rank {
        "SS" | "X" => PINK,
        "S" => CYAN,
        "A" => LIME,
        "B" => BLUE,
        "C" => Color32::from_rgb(255, 176, 102),
        _ => RED,
    };
    let radius = 142. * s;
    p.circle_filled(center, radius, BACKGROUND.gamma_multiply(0.90));
    p.circle_stroke(center, radius, Stroke::new(12. * s, CONTROL));
    arc(p, center, radius, value / 100., Stroke::new(12. * s, tint));
    p.circle_stroke(center, radius - 14. * s, Stroke::new(s, CONTROL));
    for (y, line, size, color) in [
        (-36., rank, 112., tint),
        (45., &*format!("{value:.2}%"), 42., TEXT),
        (81., "ACCURACY", 16., SECONDARY),
    ] {
        text(
            p,
            center + vec2(0., y) * s,
            Align2::CENTER_CENTER,
            line,
            size * s,
            color,
        );
    }
}

/// 12345 → 12,345
pub fn grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut result = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            result.push(',');
        }
        result.push(digit);
    }
    result
}

fn performance(c: &Canvas<'_>, width: f32, panel: Panel<'_>) {
    plate(c.p, c.rect(0., 0., width, 246.), SURFACE, BACKGROUND);
    // Upright text must stay between both slanted edges.
    let x = 56.;
    let w = width - 2. * x;
    let end = x + w;
    let half = w * 0.5 - 8.;
    c.label(x, 24., "LOCAL PERFORMANCE", 16., half + 20., PINK);
    let (view, report) = match panel {
        Panel::Native(row, map) => return native::performance(c, width, row, map),
        Panel::Standard(view, report) => (view, report),
    };
    let Some(report) = report else {
        c.label(x, 108., "No local performance data", 22., w, TEXT);
        c.label(
            x,
            138.,
            "PP and ranking are unavailable for this result.",
            16.,
            w,
            SECONDARY,
        );
        return;
    };
    if report.best {
        c.right(end, 24., "NEW RECORD", 16., half - 20., LIME);
    }

    c.label(x, 56., "PP", 15., half, SECONDARY);
    match report.pp {
        Some(pp) => c.label(x, 90., &format!("{pp:.2} pp"), 40., half, TEXT),
        None => c.label(x, 90., "Unavailable", 24., half, SECONDARY),
    }
    c.right(end, 56., "PP CHANGE", 15., half, SECONDARY);
    let (change, color) = if report.pp_delta.abs() < 0.005 {
        ("No change".to_owned(), SECONDARY)
    } else {
        (
            format!("{:+.2} pp", report.pp_delta),
            if report.pp_delta > 0. { CYAN } else { RED },
        )
    };
    c.right(end, 90., &change, 25., half, color);

    c.label(x, 136., "DIFFICULTY RANK", 15., half, SECONDARY);
    let rank = if report.rank == 0 {
        "Unranked".to_owned()
    } else {
        format!("#{} of {}", report.rank, report.attempts)
    };
    c.label(x, 166., &rank, 25., half, TEXT);
    c.right(end, 136., "PREVIOUS BEST", 15., half, SECONDARY);
    let score = view.stats.score;
    let (previous, comparison) = if report.previous_best == 0 {
        ("None".to_owned(), "First local score".to_owned())
    } else {
        let sign = if score < report.previous_best {
            '−'
        } else {
            '+'
        };
        (
            grouped(report.previous_best),
            format!(
                "{sign}{} vs previous best",
                grouped(score.abs_diff(report.previous_best))
            ),
        )
    };
    c.right(end, 166., &previous, 25., half, TEXT);
    let color = if score >= report.previous_best {
        CYAN
    } else {
        SECONDARY
    };
    c.label(x, 213., &comparison, 17., w, color);
}

// Keep drawing cost bounded even for long, dense maps. The middle bin is on time.
const BINS: usize = 61;
fn histogram(events: &[(f64, f64)], window: f64) -> [usize; BINS] {
    let mut bins = [0; BINS];
    let mid = (BINS / 2) as f64;
    for &(_, delta) in events {
        let index = ((delta / window).clamp(-1., 1.) * mid + mid).round() as usize;
        bins[index] += 1;
    }
    bins
}

use ritsu_contracts::profiles::Timing;
fn timing(p: &Painter, area: Rect, s: f32, view: &View<'_>) {
    let [great, good, window] = view.windows;
    text(
        p,
        area.left_top(),
        Align2::LEFT_TOP,
        "HIT TIMING",
        16. * s,
        SECONDARY,
    );
    if view.timing.is_empty() || window <= 0. {
        text(
            p,
            area.center(),
            Align2::CENTER_CENTER,
            "No timed hits",
            18. * s,
            SECONDARY,
        );
        return;
    }
    let bins = histogram(view.timing, window);
    let Some(Timing { mean_ms: mean, ur }) = Timing::from_hits(view.timing, view.config.rate())
    else {
        return;
    };
    fit(
        p,
        area.right_top(),
        Align2::RIGHT_TOP,
        &format!("Mean  {mean:+.1} ms   ·   UR  {ur:.1}"),
        17. * s,
        area.width() - 104. * s,
        TEXT,
    );
    let step = area.width() / BINS as f32;
    let height = 37. * s / bins.iter().max().copied().unwrap_or(1) as f32;
    let axis = area.bottom() - 22. * s;
    for (i, n) in bins.into_iter().enumerate() {
        let delta = (i as f64 / (BINS / 2) as f64 - 1.).abs() * window;
        let tint = if delta <= great {
            CYAN
        } else if delta <= good {
            LIME
        } else {
            BLUE
        };
        let x = area.left() + i as f32 * step;
        let bar = Rect::from_min_max(
            egui::pos2(x, axis - height * n as f32),
            egui::pos2(x + step * 0.85, axis + 2. * s),
        );
        p.rect_filled(bar, 0., if n == 0 { CONTROL } else { tint });
    }
    let window = window / view.config.rate();
    for (pt, align, label) in [
        (
            area.left_bottom(),
            Align2::LEFT_BOTTOM,
            format!("Early  −{window:.0} ms"),
        ),
        (area.center_bottom(), Align2::CENTER_BOTTOM, "0".to_owned()),
        (
            area.right_bottom(),
            Align2::RIGHT_BOTTOM,
            format!("+{window:.0} ms  Late"),
        ),
    ] {
        text(p, pt, align, label, 15. * s, SECONDARY);
    }
}

fn actions(ui: &Ui, area: Rect, panel: Panel<'_>, action: &mut Action, collections: &mut bool) {
    ui.painter().rect_filled(area, 0., BACKGROUND);
    let s = controls::scale(ui);
    let (replay, watching, library) = match panel {
        Panel::Standard(view, _) => (view.can_replay, view.replay, true),
        Panel::Native(row, map) => (true, row.replay, map.is_some()),
    };
    let unit = (area.width() / if replay { 4.5 } else { 3.1 }).min(140. * s);
    let module = |x, width, kind, label, key, color| {
        let bounds = Rect::from_min_size(area.min + vec2(x, 0.), vec2(width, area.height()));
        FooterModule {
            kind,
            label,
            key,
            color,
            active: false,
            enabled: true,
        }
        .show(ui, bounds)
    };
    if module(0., unit, Icon::Back, "Back", "Esc", PINK) {
        *action = Action::Back;
    }
    if replay
        && module(
            unit,
            unit * 1.4,
            Icon::Eye(true),
            if watching {
                "Watch again"
            } else {
                "Watch replay"
            },
            "",
            BLUE,
        )
    {
        *action = Action::Replay;
    }
    if library
        && module(
            area.width() - unit * 2.1,
            unit * 1.1,
            Icon::List,
            "Library",
            "",
            CYAN,
        )
    {
        *collections = true;
    }
    if module(area.width() - unit, unit, Icon::Reset, "Retry", "", LIME) {
        *action = Action::Retry;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timing_covers_the_entire_attempt_and_both_window_edges() {
        let bins = histogram(
            &[(0., -100.), (10000., 0.), (20000., 100.), (22000., 20.)],
            100.,
        );
        assert_eq!((bins[0], bins[BINS / 2], bins[BINS - 1]), (1, 1, 1));
        assert_eq!(bins.iter().sum::<usize>(), 4);
    }
    #[test]
    fn unstable_rate_is_spread_around_the_mean_in_real_time() {
        let events = [(0., -5.), (1., 15.)];
        assert_eq!(Timing::from_hits(&events, 1.).unwrap().ur, 100.);
        assert_eq!(Timing::from_hits(&events, 2.).unwrap().ur, 50.);
        assert!(Timing::from_hits(&[], 1.).is_none());
        assert_eq!(Timing::from_hits(&events, 2.).unwrap().mean_ms, 2.5);
    }
    #[test]
    fn scores_are_grouped_by_thousands() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_234_567), "1,234,567");
    }
}

#[derive(Default)]
pub(super) struct Picker {
    pub open: bool,
    draft: String,
    error: Option<String>,
}
impl crate::Client {
    pub fn results_picker_open(&self) -> bool {
        self.result_collections.open
    }
    pub fn results_edit_error(&mut self, message: Option<String>) {
        self.result_collections.error = message;
    }
}
impl Picker {
    pub(super) fn show(
        &mut self,
        ctx: &Context,
        view: &View<'_>,
        rows: &[ritsu_contracts::collections::Row],
    ) -> Action {
        self.for_map(ctx, view.maps.get(view.selected), view.selected, rows)
    }

    fn for_map(
        &mut self,
        ctx: &Context,
        map: Option<&MapInfo>,
        selected: usize,
        rows: &[ritsu_contracts::collections::Row],
    ) -> Action {
        use ritsu_contracts::collections::Edit;
        let mut action = Action::None;
        let modal = egui::Modal::new("results-collections".into()).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() - 72.).clamp(190., 455.));
            ui.heading("Collections & queue");
            if let Some(m) = map {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!("{} · {}", m.title, m.version)).color(CYAN),
                    )
                    .truncate(),
                );
                ui.horizontal_wrapped(|ui| {
                    for (label, cmd) in [
                        ("Add to queue", ritsu_contracts::QueueAction::Add),
                        ("Queue next", ritsu_contracts::QueueAction::Next),
                    ] {
                        if ui.button(label).clicked() {
                            action = Action::Queue(cmd);
                            self.open = false;
                        }
                    }
                });
                ui.separator();
            }
            if let Some(error) = &self.error {
                ui.colored_label(RED, error);
            }
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.draft)
                        .hint_text("New collection")
                        .desired_width((ui.available_width() - 75.).max(60.)),
                );
                if ui
                    .add_enabled(!self.draft.trim().is_empty(), egui::Button::new("Create"))
                    .clicked()
                {
                    action =
                        Action::Collection(Edit::Create(None, std::mem::take(&mut self.draft)));
                }
            });
            ui.weak("Unchecking a folder removes this difficulty from its entire collection.");
            ScrollArea::vertical()
                .max_height((ctx.screen_rect().height() - 330.).max(60.))
                .show(ui, |ui| {
                    for row in rows.iter().filter(|row| row.query.is_none()) {
                        let mut included = row.maps.contains(&selected);
                        if ui
                            .push_id(row.id, |ui| {
                                ritsu_framework::ui::controls::checkbox(
                                    ui,
                                    &mut included,
                                    &row.path,
                                )
                            })
                            .inner
                            .changed()
                        {
                            action = Action::Collection(if included {
                                Edit::Put(row.id, vec![selected])
                            } else {
                                Edit::Remove(row.id, vec![selected])
                            });
                        }
                    }
                });
            if ui.button("Done").clicked() {
                self.open = false;
            }
        });
        if modal.should_close() {
            self.open = false;
        }
        action
    }
}
