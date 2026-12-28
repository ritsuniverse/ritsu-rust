//! Where the parts of a screen sit once the player moved them. Every screen
//! asks here before it draws a part, and what edits a screen reads here what
//! was drawn.
use egui::{Align2, Color32, Context, Id, Pos2, Rect, Ui, UiBuilder, vec2};
use ritsu_contracts::interface::{InterfaceSettings, Placement, Slot};
use ritsu_framework::ui::motion;

/// A part as it was last drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Seen {
    pub slot: Slot,
    /// Its place before it turns.
    pub rect: Rect,
    pub shown: bool,
}

/// Nothing is noted while nobody asks.
#[derive(Clone, Default)]
struct Watch(Option<Vec<Seen>>);
fn list() -> Id {
    Id::new("arrange-parts")
}
/// Notes the parts that are drawn from now on, until `parts`.
pub(crate) fn watch(ctx: &Context) {
    ctx.data_mut(|d| d.insert_temp(list(), Watch(Some(vec![]))));
}
/// What was drawn since `watch`, from the back to the front.
pub(crate) fn parts(ctx: &Context) -> Vec<Seen> {
    ctx.data_mut(|d| d.remove_temp::<Watch>(list()))
        .and_then(|watch| watch.0)
        .unwrap_or_default()
}
pub(crate) fn watched(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<Watch>(list()))
        .is_some_and(|watch| watch.0.is_some())
}
/// Something is over the screen. It looks as usual while its parts are
/// arranged, and gets no input then either.
pub(crate) fn rest(ui: &mut Ui) {
    if !watched(ui.ctx()) {
        ui.disable();
    }
}
pub(crate) fn note(ctx: &Context, seen: Seen) {
    ctx.data_mut(|d| {
        if let Some(all) = &mut d.get_temp_mut_or_default::<Watch>(list()).0 {
            all.push(seen);
        }
    });
}

/// The same for several, already placed.
pub(crate) fn note_all(ctx: &Context, sets: &InterfaceSettings, all: &[(Slot, Rect)]) {
    if watched(ctx) {
        for &(slot, rect) in all {
            let shown = sets.placement(slot).visible;
            note(ctx, Seen { slot, rect, shown });
        }
    }
}

/// The shapes of a part, to change what is in front.
#[derive(Clone, Copy)]
struct Drawn {
    slot: Slot,
    layer: egui::LayerId,
    from: usize,
    to: usize,
}
fn drawn() -> Id {
    Id::new("arrange-drawn")
}
/// Once a screen is drawn: its parts in the order of the player.
pub(crate) fn restack(ctx: &Context, sets: &InterfaceSettings) {
    let all = ctx.data_mut(|d| d.remove_temp::<Vec<Drawn>>(drawn()));
    let Some(all) = all.filter(|all| all.len() > 1) else {
        return;
    };
    let layer = all[0].layer;
    let all: Vec<_> = all.into_iter().filter(|part| part.layer == layer).collect();
    let usual: Vec<_> = all.iter().map(|part| part.slot).collect();
    let order = sets.order(&usual);
    // A part inside another one goes with it.
    let apart = all.windows(2).all(|pair| pair[0].to <= pair[1].from);
    if order == usual || !apart {
        return;
    }
    ctx.graphics_mut(|g| {
        let list = g.entry(layer);
        let shapes: Vec<_> = list.all_entries().cloned().collect();
        let places = all.iter().flat_map(|part| part.from..part.to);
        let next = order
            .iter()
            .filter_map(|slot| all.iter().find(|part| part.slot == *slot))
            .flat_map(|part| shapes[part.from..part.to].iter());
        for (at, shape) in places.zip(next) {
            list.mutate_shape(egui::layers::ShapeIdx(at), |old| *old = shape.clone());
        }
    });
}

/// The place of a part: everything of it is drawn from there.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stand {
    pub rect: Rect,
    /// The unit inside it.
    pub u: f32,
    from: Pos2,
    slot: Slot,
    placement: Placement,
}
impl Stand {
    /// Where a point of the usual place goes.
    pub fn at(&self, point: Pos2) -> Pos2 {
        self.rect.min + (point - self.from) * self.placement.scale
    }
    pub fn area(&self, area: Rect) -> Rect {
        Rect::from_min_max(self.at(area.min), self.at(area.max))
    }
    /// Draws the part with its opacity and its tint.
    pub fn show<T>(&self, ui: &mut Ui, draw: impl FnOnce(&mut Ui) -> T) -> T {
        faded(ui, self.slot, &self.placement, draw)
    }
}

/// The same for a part that knows its place already.
pub(crate) fn part<T>(
    ui: &mut Ui,
    sets: &InterfaceSettings,
    slot: Slot,
    draw: impl FnOnce(&mut Ui) -> T,
) -> T {
    faded(ui, slot, &sets.placement(slot), draw)
}
/// How the parts of Song Select come in: SongSelect.ENTER_DURATION and the
/// wedges of osu!lazer, 150 of its pixels away.
fn arrival(ctx: &Context, slot: Slot) -> (motion::Come, egui::emath::TSTransform) {
    let u = ctx.screen_rect().height() / 108.;
    let (from, delay) = match slot {
        Slot::Info => (vec2(-21., 0.), 0.),
        Slot::Ranking => (vec2(-21., 0.), 0.05),
        Slot::Search => (vec2(21., 0.), 0.),
        Slot::List => (vec2(21., 0.), 0.05),
        _ => return (motion::Come::DONE, egui::emath::TSTransform::IDENTITY),
    };
    // Only the lively ones wait for each other.
    let delay = if motion::lively(ctx) { delay } else { 0. };
    let id = Id::new(("part-come", slot));
    let come = motion::come(ctx, id, 0, delay, 0.2, 0.6);
    (come, come.slide(from * u))
}
fn faded<T>(ui: &mut Ui, slot: Slot, placement: &Placement, draw: impl FnOnce(&mut Ui) -> T) -> T {
    let (come, by) = arrival(ui.ctx(), slot);
    if come == motion::Come::DONE {
        return dyed(ui, slot, placement, draw);
    }
    let (ctx, layer) = (ui.ctx().clone(), ui.layer_id());
    let from = motion::mark(&ctx, layer);
    let usual = ui.opacity();
    ui.multiply_opacity(come.shown);
    let value = dyed(ui, slot, placement, draw);
    ui.set_opacity(usual);
    motion::place(&ctx, layer, from, by);
    value
}
fn dyed<T>(ui: &mut Ui, slot: Slot, placement: &Placement, draw: impl FnOnce(&mut Ui) -> T) -> T {
    let layer = ui.layer_id();
    let next = |ui: &Ui| ui.ctx().graphics_mut(|g| g.entry(layer).next_idx());
    let first = next(ui);
    let keep = |ui: &Ui| {
        let to = next(ui).0;
        ui.ctx().data_mut(|d| {
            let all = d.get_temp_mut_or_default::<Vec<Drawn>>(drawn());
            let from = first.0;
            all.push(Drawn {
                slot,
                layer,
                from,
                to,
            });
        });
    };
    if placement.opacity >= 1. && placement.tint.is_none() {
        let value = draw(ui);
        keep(ui);
        return value;
    }
    let mut child = ui.new_child(UiBuilder::new().max_rect(ui.max_rect()));
    child.set_clip_rect(ui.clip_rect());
    child.multiply_opacity(placement.opacity);
    let value = draw(&mut child);
    if let Some(tint) = placement.tint {
        let last = next(ui);
        ui.ctx().graphics_mut(|g| {
            let shapes = g.entry(layer);
            for i in first.0..last.0 {
                shapes.mutate_shape(egui::layers::ShapeIdx(i), |shape| {
                    dye(&mut shape.shape, tint);
                });
            }
        });
    }
    keep(ui);
    value
}
pub(crate) fn dye(shape: &mut egui::Shape, tint: [u8; 3]) {
    let one = |value: u8, tint: u8| (u16::from(value) * u16::from(tint) / 255) as u8;
    egui::epaint::shape_transform::adjust_colors(shape, move |color| {
        *color = Color32::from_rgba_premultiplied(
            one(color.r(), tint[0]),
            one(color.g(), tint[1]),
            one(color.b(), tint[2]),
            color.a(),
        );
    });
}

/// A screen and the set that arranges it.
#[derive(Clone, Copy)]
pub(crate) struct Stage<'a> {
    pub ctx: &'a Context,
    pub screen: Rect,
    pub sets: &'a InterfaceSettings,
}
impl Stage<'_> {
    /// The part grows around `anchor`. Nothing when the player hides it.
    pub fn place(&self, slot: Slot, base: Rect, u: f32, anchor: Align2) -> Option<Stand> {
        let placement = self.sets.placement(slot);
        let rect = crate::song_select::placed(self.screen, base, anchor, self.sets, slot);
        let seen = Seen {
            slot,
            rect,
            shown: placement.visible,
        };
        note(self.ctx, seen);
        placement.visible.then_some(Stand {
            rect,
            u: u * placement.scale,
            from: base.min,
            slot,
            placement,
        })
    }
    /// Around its middle.
    pub fn stand(&self, slot: Slot, base: Rect, u: f32) -> Option<Stand> {
        self.place(slot, base, u, Align2::CENTER_CENTER)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Shape, pos2, vec2};

    fn screen() -> Rect {
        Rect::from_min_size(pos2(0., 0.), vec2(1366., 768.))
    }

    #[test]
    fn a_part_follows_its_place_and_is_noted_only_when_asked() {
        let ctx = Context::default();
        motion::set_reduced(&ctx, true);
        let mut sets = InterfaceSettings::default();
        sets.make_editable();
        let moved = Placement {
            offset: [10., -20.],
            scale: 2.,
            ..Default::default()
        };
        assert!(sets.set_placement(Slot::ResultScore, moved));
        let base = Rect::from_min_size(pos2(100., 100.), vec2(200., 50.));
        let _ = ctx.run(Default::default(), |ctx| {
            let stage = Stage {
                ctx,
                screen: screen(),
                sets: &sets,
            };
            let stand = stage.stand(Slot::ResultScore, base, 10.).unwrap();
            assert_eq!(stand.u, 20.);
            assert_eq!(stand.rect.center(), base.center() + vec2(10., -20.));
            assert_eq!(stand.at(base.max), stand.rect.max);
            assert!(parts(ctx).is_empty());
            watch(ctx);
            stage.stand(Slot::ResultScore, base, 10.);
            stage.stand(Slot::ResultHeader, base, 10.);
            let seen = parts(ctx);
            assert_eq!(seen.len(), 2);
            assert_eq!(seen[0].rect, stand.rect);
            assert!(!watched(ctx));
        });
    }

    #[test]
    fn a_hidden_part_is_noted_but_not_drawn() {
        let ctx = Context::default();
        motion::set_reduced(&ctx, true);
        let mut sets = InterfaceSettings::default();
        sets.make_editable();
        let hidden = Placement {
            visible: false,
            ..Default::default()
        };
        sets.set_placement(Slot::Info, hidden);
        watch(&ctx);
        let stage = Stage {
            ctx: &ctx,
            screen: screen(),
            sets: &sets,
        };
        assert!(stage.stand(Slot::Info, screen(), 1.).is_none());
        assert!(!parts(&ctx)[0].shown);
    }

    #[test]
    fn opacity_and_tint_touch_only_the_part() {
        let ctx = Context::default();
        motion::set_reduced(&ctx, true);
        let placement = Placement {
            opacity: 0.5,
            tint: Some([255, 0, 0]),
            ..Default::default()
        };
        let output = ctx.run(Default::default(), |ctx| {
            crate::page(ctx, |ui| {
                let area = Rect::from_min_size(pos2(5., 5.), vec2(20., 20.));
                ui.painter().rect_filled(area, 0., Color32::WHITE);
                faded(ui, Slot::Info, &placement, |ui| {
                    ui.painter().rect_filled(area, 0., Color32::WHITE);
                });
            });
        });
        let fills: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Rect(rect) => Some(rect.fill),
                _ => None,
            })
            .collect();
        assert_eq!(fills[0], Color32::WHITE);
        let dyed = fills[1];
        assert!(dyed.r() > 100 && dyed.g() == 0 && (120..136).contains(&dyed.a()));
    }

    #[test]
    fn the_parts_are_drawn_in_the_order_of_the_player() {
        let ctx = Context::default();
        motion::set_reduced(&ctx, true);
        let mut sets = InterfaceSettings::default();
        let colors = [Color32::RED, Color32::GREEN, Color32::BLUE];
        let slots = [Slot::Search, Slot::Info, Slot::Ranking];
        let draw = |sets: &InterfaceSettings| {
            let output = ctx.run(Default::default(), |ctx| {
                crate::page(ctx, |ui| {
                    for (slot, color) in slots.into_iter().zip(colors) {
                        part(ui, sets, slot, |ui| {
                            ui.painter().rect_filled(screen(), 0., color);
                        });
                    }
                });
                restack(ctx, sets);
            });
            let fills = output.shapes.iter().filter_map(|s| match &s.shape {
                Shape::Rect(rect) => Some(rect.fill),
                _ => None,
            });
            fills.collect::<Vec<_>>()
        };
        assert_eq!(draw(&sets), colors);
        sets.make_editable();
        sets.set_order(&[Slot::Ranking, Slot::Search, Slot::Info]);
        assert_eq!(draw(&sets), [Color32::BLUE, Color32::RED, Color32::GREEN]);
    }
}
