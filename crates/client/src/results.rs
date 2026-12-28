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
use ritsu_contracts::{Action, MapInfo, View};
mod analysis;
mod lazer;
mod modern;
mod native;
mod ring;
#[cfg(test)]
#[path = "results/tests.rs"]
mod screen_tests;
mod simulate;
mod stable;
mod timeline;
pub(crate) use modern::State;
pub use native::{Judgements, NativeResult};
use ritsu_contracts::interface::{InterfaceSettings, Slot};

/// The parts that the results of the other modes have.
const PARTS: [Slot; 4] = [
    Slot::ResultHeader,
    Slot::ResultScore,
    Slot::ResultAccuracy,
    Slot::ResultPerformance,
];

/// A play of another mode, with its beatmap.
type Panel<'a> = (&'a NativeResult<'a>, Option<&'a MapInfo>);

const WIDE: egui::Vec2 = vec2(1200., 636.);
const NARROW: egui::Vec2 = vec2(480., 1180.);

fn render(
    ctx: &Context,
    panel: Panel<'_>,
    layout: &InterfaceSettings,
    action: &mut Action,
    heading: &mut LibraryHeading,
    collections: &mut bool,
) {
    crate::page(ctx, |ui| {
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
        let slot = PARTS[i];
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
    let screen = Rect::from_min_size(egui::pos2(11., 9.), vec2(1366., 700.));
    let original = frames(screen, 1., &layout, false);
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
    let changed = frames(screen, 1., &copy, false);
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
    let (row, map) = panel;
    let active = format!("{}   ·   {}", row.judgements.mode(), row.mods);
    let failed = row.failed;
    let title = match (failed, row.replay) {
        (true, true) => ritsu_lang::tr("other.replay_failed"),
        (true, _) => ritsu_lang::tr("prof.failed"),
        (_, true) => ritsu_lang::tr("other.replay_results"),
        _ => ritsu_lang::tr("edit.screen.results"),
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
        let details = ritsu_lang::fill(
            "other.mapped",
            &[("version", &map.version), ("creator", &map.creator)],
        );
        c.title(32., 131., &details, 20., width, CYAN);
    } else {
        c.title(32., 89., row.title, 32., width, TEXT);
    }
}

/// `width` is the usable width at the bottom of the slanted panel.
fn score(c: &Canvas<'_>, width: f32, panel: Panel<'_>) {
    plate(
        c.p,
        c.rect(-120., 162., width + 250., 420.),
        SURFACE,
        BACKGROUND,
    );
    c.label(
        32.,
        193.,
        ritsu_lang::tr("other.total"),
        16.,
        width,
        SECONDARY,
    );
    native::score(c, width, panel.0);
}

pub(super) fn grade(view: &View<'_>) -> &'static str {
    let accuracy = view.stats.accuracy().into();
    ritsu_contracts::profiles::grade(accuracy, view.stats.misses, view.failed)
}

// Same thresholds as the gameplay HUD: ScoreProcessor and OsuScoreProcessor (ppy, MIT).
fn accuracy(p: &Painter, center: Pos2, s: f32, panel: Panel<'_>) {
    let (value, rank) = (panel.0.accuracy as f32, panel.0.grade);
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
        (81., ritsu_lang::tr("other.accuracy"), 16., SECONDARY),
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
    let half = w * 0.5 - 8.;
    c.label(x, 24., "LOCAL PERFORMANCE", 16., half + 20., PINK);
    native::performance(c, width, panel.0, panel.1);
}

fn actions(ui: &Ui, area: Rect, panel: Panel<'_>, action: &mut Action, collections: &mut bool) {
    ui.painter().rect_filled(area, 0., BACKGROUND);
    let s = controls::scale(ui);
    let (watching, library) = (panel.0.replay, panel.1.is_some());
    let unit = (area.width() / 4.5).min(140. * s);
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
    if module(
        0.,
        unit,
        Icon::Back,
        ritsu_lang::tr("select.back"),
        "Esc",
        PINK,
    ) {
        *action = Action::Back;
    }
    let again = if watching {
        ritsu_lang::tr("other.again")
    } else {
        ritsu_lang::tr("results.watch")
    };
    if module(unit, unit * 1.4, Icon::Eye(true), again, "", BLUE) {
        *action = Action::Replay;
    }
    if library
        && module(
            area.width() - unit * 2.1,
            unit * 1.1,
            Icon::List,
            ritsu_lang::tr("bar.library"),
            "",
            CYAN,
        )
    {
        *collections = true;
    }
    if module(
        area.width() - unit,
        unit,
        Icon::Reset,
        ritsu_lang::tr("results.retry"),
        "",
        LIME,
    ) {
        *action = Action::Retry;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_contracts::profiles::Timing;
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
        self.result_collections.error = message.as_deref().map(ritsu_lang::said);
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
            ui.heading(ritsu_lang::tr("other.collections"));
            if let Some(m) = map {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(format!("{} · {}", m.title, m.version)).color(CYAN),
                    )
                    .truncate(),
                );
                ui.horizontal_wrapped(|ui| {
                    for (label, cmd) in [
                        (
                            ritsu_lang::tr("queue.add"),
                            ritsu_contracts::QueueAction::Add,
                        ),
                        (
                            ritsu_lang::tr("other.next"),
                            ritsu_contracts::QueueAction::Next,
                        ),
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
                        .hint_text(ritsu_lang::tr("lib.new_collection"))
                        .desired_width((ui.available_width() - 75.).max(60.)),
                );
                if ui
                    .add_enabled(
                        !self.draft.trim().is_empty(),
                        egui::Button::new(ritsu_lang::tr("keys.Create")),
                    )
                    .clicked()
                {
                    action =
                        Action::Collection(Edit::Create(None, std::mem::take(&mut self.draft)));
                }
            });
            ui.weak(ritsu_lang::tr("other.uncheck"));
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
            if ui.button(ritsu_lang::tr("mods.done")).clicked() {
                self.open = false;
            }
        });
        if modal.should_close() {
            self.open = false;
        }
        action
    }
}
