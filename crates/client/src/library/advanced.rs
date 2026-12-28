//! Filters that stay put away until the player asks for them.
use super::*;
use ritsu_contracts::{profiles::Ruleset, song_select::PP_STEPS};
use ritsu_framework::ui::{
    cue::{self, Cue, Voice},
    kit::{Select, Switch},
};

/// Height of the panel without them, and where they start.
const CLOSED: f32 = 15.7;
const TOP: f32 = 15.4;
/// Of one line, then of the line with the space after it.
const LINE: f32 = 3.2;
const STEP: f32 = 4.1;
const GAP: f32 = 1.2;

/// Blue to lilac, as in the C# client.
const SPECTRUM: [(f32, Color32); 2] = [
    (0., Color32::from_rgb(135, 199, 244)),
    (1., Color32::from_rgb(181, 173, 240)),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    /// Size of the groups by pp.
    Steps,
    Calculate,
    Converted,
    /// The mods leave no choice.
    OnlyConverted,
    Keys,
}

/// Puts the widths on as few lines as they need, and fills these lines.
/// Returns the line, the start and the width of each.
fn flow(widths: &[f32], room: f32) -> Vec<(usize, f32, f32)> {
    let mut placed: Vec<(usize, f32, f32)> = Vec::with_capacity(widths.len());
    let (mut line, mut x, mut first) = (0, 0., 0);
    let fill = |placed: &mut [(usize, f32, f32)], end: f32| {
        let more = (room - end) / placed.len().max(1) as f32;
        for (i, (_, x, width)) in placed.iter_mut().enumerate() {
            *x += more * i as f32;
            *width += more;
        }
    };
    for (i, width) in widths.iter().map(|w| w.min(room)).enumerate() {
        if i > first && x + width > room {
            fill(&mut placed[first..], x - GAP);
            (line, x, first) = (line + 1, 0., i);
        }
        placed.push((line, x, width));
        x += width + GAP;
    }
    fill(&mut placed[first..], x - GAP);
    placed
}

impl SearchIndex {
    /// In tenths.
    pub(crate) fn star_range(&self) -> [u8; 2] {
        self.filters.stars
    }
    fn items(&self) -> Vec<Item> {
        let filter = &self.mode_filter;
        let converted = if filter.conversions_only {
            Item::OnlyConverted
        } else {
            Item::Converted
        };
        let mut items = vec![Item::Steps, converted];
        // The other modes read these values with the beatmaps.
        if filter.ruleset() == Ruleset::Osu {
            items.insert(1, Item::Calculate);
        }
        if filter.ruleset() == Ruleset::Mania && !filter.conversions_only {
            items.push(Item::Keys);
        }
        items
    }

    fn places(&self, ctx: &egui::Context, room: f32, u: f32) -> Vec<(Item, usize, f32, f32)> {
        let items = self.items();
        let text = |size: f32, text| Label::new(size * u, TEXT).measure(ctx, text).x / u;
        // A switch has 9.2 units around its name.
        let width = |item: &Item| match item {
            Item::Steps => text(1.5, tr("select.pp_groups")) + 1. + 11.,
            Item::Calculate => text(1.7, tr("select.pp_calc")) + 9.3,
            Item::Converted => text(1.7, tr("select.show_converted")) + 9.3,
            Item::OnlyConverted => text(1.5, tr("select.only_converted")) + 0.1,
            Item::Keys => text(1.5, tr("select.keys")) + 1. + 8.,
        };
        let widths: Vec<f32> = items.iter().map(width).collect();
        let placed = flow(&widths, room).into_iter();
        let both = items.into_iter().zip(placed);
        both.map(|(item, (line, x, width))| (item, line, x, width))
            .collect()
    }

    /// What they add to the panel, whose width is given.
    pub(crate) fn advanced_height(&self, ctx: &egui::Context, width: f32, u: f32) -> f32 {
        let places = self.places(ctx, width / u - 7., u);
        STEP * (2 + places.last().map_or(0, |p| p.1)) as f32
    }

    /// Something out of sight hides beatmaps.
    fn narrowed(&self, choices: &Choices) -> bool {
        let filter = &self.mode_filter;
        self.filters.pp != PP
            || filter.keys.is_some()
            || filter.converted.is_some() && choices.converted
    }

    /// The button that brings them out and puts them away.
    pub(super) fn opener(&self, ui: &Ui, rect: Rect, u: f32, short: bool, choices: &mut Choices) {
        let id = Id::new("song-advanced");
        let shape = Panel::new(RAISED).rounded(0.7 * u);
        let hit = press(ui, id, &shape, rect);
        cue::voice(ui.ctx(), id, Voice(Some(Cue::HoverButton), None));
        let open = &mut choices.look.advanced;
        if hit.clicked {
            *open = !*open;
            cue::play(ui.ctx(), if *open { Cue::Open } else { Cue::Close });
        }
        let open = *open;
        let p = ui.painter();
        let rest = if open { HOVER } else { RAISED };
        let shape = Panel::new(rest.lerp_to_gamma(HOVER, hit.hover)).rounded(0.7 * u);
        shape.paint(p, Region::new(rect));
        let ink = if open { LILAC } else { TEXT };
        let name = tr("select.advanced");
        let icon = if short {
            rect.center()
        } else {
            let left = rect.left_center() + vec2(2.4 * u, 0.);
            let cell = Region::new(rect.with_min_x(left.x + 1.8 * u));
            Label::new(1.6 * u, ink).paint(p, cell, Align2::LEFT_CENTER, name);
            left
        };
        drawing::SLIDERS.paint(p, icon, 1.9 * u, ink, 0.);
        hit.ring(p, shape, rect, u);
        let tip = if self.narrowed(choices) {
            p.circle_filled(rect.right_top() + vec2(-0.5, 0.5) * u, 0.6 * u, PINK);
            tr("select.advanced_active")
        } else {
            tr("select.advanced_tip")
        };
        kit::tip(ui, &hit, u, tip);
    }

    /// Under the usual ones. `start` is where the range of stars starts.
    pub(super) fn advanced(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        start: f32,
        u: f32,
        choices: &mut Choices,
    ) {
        // Nothing to draw, or to reach with Tab, when they are away.
        if area.height() < (CLOSED + 0.1) * u {
            return;
        }
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt("advanced").max_rect(area));
        child.set_clip_rect(
            area.with_min_y(area.top() + (TOP - 0.3) * u)
                .intersect(ui.clip_rect()),
        );
        let ui = &child;
        let (left, right) = (area.left() + 5. * u, area.right() - 2. * u);
        let cell = |line: usize, from: f32, to: f32| {
            let top = area.top() + (TOP + STEP * line as f32) * u;
            Rect::from_min_max(pos2(from, top), pos2(to, top + LINE * u))
        };
        let label = Label::new(1.5 * u, SECONDARY);

        let line = cell(0, left, right);
        if start > left {
            let at = line.left_center();
            label.at(ui.painter(), at, Align2::LEFT_CENTER, tr("select.max_pp"));
        }
        let mut pp = self.filters.pp.map(f64::from);
        let range = Range::new(PP[0].into(), PP[1].into(), 10., &SPECTRUM).endless();
        let line = line.with_min_x(start + 1.2 * u);
        if range.show(ui, Id::new("song-pp"), line, u, &mut pp) {
            self.filters.pp = pp.map(|v| v.round() as u16);
        }

        let mode = self.mode_filter.ruleset();
        for (item, line, x, width) in self.places(ui.ctx(), (right - left) / u, u) {
            let from = left + x * u;
            let cell = cell(line + 1, from, from + width * u);
            let named = |word| {
                let at = label.at(ui.painter(), cell.left_center(), Align2::LEFT_CENTER, word);
                cell.with_min_x(at.right() + u)
            };
            match item {
                Item::Steps => {
                    let names = PP_STEPS.map(|n| format!("{n} pp"));
                    let names = names.each_ref().map(String::as_str);
                    let step = &mut choices.look.pp_step;
                    let mut row = PP_STEPS.iter().position(|n| n == step).unwrap_or(3);
                    let list = Select::new(&names).fill(RAISED);
                    let cell = named(tr("select.pp_groups"));
                    if list.show(ui, Id::new("song-pp-step"), cell, u, &mut row) {
                        *step = PP_STEPS[row];
                    }
                }
                Item::Calculate => {
                    Switch::new(tr("select.pp_calc"))
                        .tip(tr("select.pp_calc_tip"))
                        .show(
                            ui,
                            Id::new("song-pp-calc"),
                            cell,
                            u,
                            &mut choices.look.pp_calc,
                        );
                }
                Item::Converted => {
                    let osu = mode == Ruleset::Osu;
                    let mut on = if osu {
                        choices.converted
                    } else {
                        self.mode_filter.converted != Some(false)
                    };
                    let switch = Switch::new(tr("select.show_converted"))
                        .tip(tr("select.show_converted_tip"));
                    if switch.show(ui, Id::new("song-converted"), cell, u, &mut on) {
                        choices.converted = on;
                        if !osu {
                            self.mode_filter.converted = (!on).then_some(false);
                        }
                    }
                }
                Item::OnlyConverted => {
                    let region = Region::new(cell);
                    let text = tr("select.only_converted");
                    label
                        .ink(GOLD)
                        .paint(ui.painter(), region, Align2::LEFT_CENTER, text);
                }
                Item::Keys => {
                    let mut names = vec![tr("select.origin_all").to_owned()];
                    names.extend((1..=18).map(|k| format!("{k}K")));
                    let names: Vec<_> = names.iter().map(String::as_str).collect();
                    let filter = &mut self.mode_filter;
                    let mut row = filter.keys.map_or(0, usize::from);
                    let list = Select::new(&names).fill(RAISED);
                    if list.show(
                        ui,
                        Id::new("song-keys"),
                        named(tr("select.keys")),
                        u,
                        &mut row,
                    ) {
                        filter.keys = (row > 0).then_some(row as u8);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_line_is_full_and_nothing_overlaps() {
        assert_eq!(
            flow(&[10., 10.], 41.2),
            [(0, 0., 20.), (0, 21.2, 20.)],
            "one line shared"
        );
        let placed = flow(&[19., 18., 20., 14.], 49.);
        assert_eq!(placed.iter().map(|p| p.0).collect::<Vec<_>>(), [0, 0, 1, 1]);
        for line in placed.chunks(2) {
            assert_eq!(line[0].1, 0.);
            assert!((line[0].1 + line[0].2 + GAP - line[1].1).abs() < 0.01);
            assert!((line[1].1 + line[1].2 - 49.).abs() < 0.01);
        }
        assert_eq!(flow(&[80., 5.], 30.), [(0, 0., 30.), (1, 0., 30.)]);
    }
}
