//! HUD layout is evaluated in the destination viewport. Measurements precede
//! painting so artwork may occlude a component without changing its position.
use super::*;
use crate::arrange;
use crate::hud_edit::{Edit, Geometry, Item};
use crate::layout::{HudKind, HudKind::*, HudLayout, HudNode, HudZone, PieceSkins};
use ritsu_contracts::{
    GameplaySnapshot,
    interface::{InterfaceSettings, Slot},
    run::{Hud, Pace},
};
use ritsu_framework::ui::{Panel, Region, Text};
use ritsu_lang::tr;

mod argon;
mod legacy;
mod places;
mod stats;
use places::Places;
#[cfg(test)]
mod render_tests;

#[derive(Default, Debug, PartialEq)]
pub(super) struct LegacyAnimation {
    last: Option<f64>,
    hp: f32,
    shown: u64,
    start: f64,
    from: f64,
    target: u64,
    held: u8,
    /// Times each key was pressed.
    presses: [u32; 4],
}

impl LegacyAnimation {
    pub(super) fn advance(&mut self, view: &GameplaySnapshot<'_>) {
        self.shown = self
            .sample(view.time_ms, view.stats.score, view.health.clamp(0., 1.))
            .0;
        for (i, count) in self.presses.iter_mut().enumerate() {
            *count += u32::from(view.keys & !self.held & (1 << i) != 0);
        }
        self.held = view.keys;
    }

    fn sample(&mut self, now: f64, score: u64, hp: f32) -> (u64, f32) {
        let dt = self.last.replace(now).map_or(200., |prev| now - prev);
        // LegacyHealthDisplay uses OutQuint over a 200 ms window.
        self.hp += (hp - self.hp) * (1. - (1. - (dt as f32 / 200.).clamp(0., 1.)).powi(5));
        let t = ((now - self.start) / 1000.).clamp(0., 1.);
        let shown = self.from + (self.target as f64 - self.from) * (1. - (1. - t).powi(2));
        if score != self.target {
            self.start = now;
            self.from = shown;
            self.target = score;
        }
        (shown.round() as u64, self.hp)
    }
}

// Skin assets are already density-corrected at load time. Never fit a scorebar
// to the playfield or to the opaque portion of a full-screen overlay.
pub(crate) fn legacy_scale(screen: Rect) -> f32 {
    (screen.width() / 1024.).min(screen.height() / 768.)
}

const LEGACY: &[HudKind] = &[Score, Accuracy, Combo, Progress, Timing, Replay, Health];
const LEGACY_ABOVE: &[HudKind] = &[Score, Accuracy, Combo, Timing, Replay, Health, Progress];

/// What a skin draws, from the back to the front.
fn defaults(above: bool) -> &'static [HudKind] {
    if above { LEGACY_ABOVE } else { LEGACY }
}

fn inherited(kind: HudKind, layout: Option<&HudLayout>) -> bool {
    let zone = match kind {
        Timing | Combo | Judgments => HudZone::Osu,
        _ => HudZone::Shared,
    };
    layout.is_none_or(|layout| layout.inherits(zone))
}

// One entry per visible value, local to the gameplay or Workshop view.
// Keep only formatted strings: font atlases, clips and transforms belong to
// the current paint pass and must never leak across viewports.
#[derive(Default)]
struct Label {
    key: Option<u64>,
    value: String,
}

impl Label {
    fn update(&mut self, key: u64, format: impl FnOnce() -> String) {
        if self.key != Some(key) || *crate::disabled_cache() == crate::DisabledCache::Hud {
            self.value = format();
            self.key = Some(key);
        }
    }
}

#[derive(Default)]
pub(super) struct HudText {
    score: Label,
    legacy_score: Label,
    accuracy: Label,
    combo: Label,
    padded: Label,
    judgments: [Label; 4],
    elapsed: Label,
    percent: Label,
    left: Label,
}

impl HudText {
    fn update(&mut self, view: &GameplaySnapshot<'_>, shown: u64, legacy: bool, argon: bool) {
        let stats = view.stats;
        let accuracy = stats.accuracy();
        self.accuracy
            .update(accuracy.to_bits().into(), || format!("{accuracy:.2}%"));
        self.combo
            .update(stats.combo.into(), || format!("{}x", stats.combo));
        if legacy {
            self.legacy_score.update(shown, || shown.to_string());
        }
        if argon {
            self.score.update(stats.score, || stats.score.to_string());
            let digits = match view.settings.play.layout(false) {
                Hud::Stable => 8,
                _ => 7,
            };
            self.padded.update(stats.score * 10 + digits, || {
                format!("{:0digits$}", stats.score, digits = digits as usize)
            });
            for (label, count) in
                self.judgments
                    .iter_mut()
                    .zip([stats.n300, stats.n100, stats.n50, stats.misses])
            {
                label.update(count.into(), || count.to_string());
            }
            // On the clock of the player, at any speed.
            let rate = view.config.rate();
            let now = view.time_ms.clamp(0., view.duration_ms) / rate;
            let left = view.duration_ms / rate - now;
            self.elapsed.update((now / 1000.) as u64, || duration(now));
            self.left
                .update((left / 1000.) as u64, || format!("−{}", duration(left)));
            let part = (100. * view.time_ms / view.duration_ms.max(1.)).clamp(0., 100.) as u64;
            self.percent.update(part, || format!("{part}%"));
        }
    }
}

struct Frame<'a> {
    painter: &'a Painter,
    skin: &'a Skin,
    screen: Rect,
    field: Rect,
    view: &'a GameplaySnapshot<'a>,
    animation: &'a LegacyAnimation,
    text: &'a HudText,
    opacity: f32,
    layout: Hud,
    extras: Option<&'a extras::Extras>,
    /// Everything shows, to be arranged.
    editing: bool,
}

/// The place of a part once the player moved it, on top of what the skin
/// says. Also its hit area before it turns.
fn arranged(
    edit: Edit,
    geometry: Geometry,
    hit: Rect,
    screen: Rect,
    sets: &InterfaceSettings,
    slot: Slot,
) -> (Edit, arrange::Seen, [u8; 3]) {
    let still = |edit: Edit| {
        geometry.rect(
            Edit {
                rotation: 0.,
                ..edit
            },
            hit,
        )
    };
    let place = sets.placement(slot);
    let base = still(edit);
    let rect = crate::song_select::placed(screen, base, Align2::CENTER_CENTER, sets, slot);
    let mut next = edit;
    next.scale = next.scale.map(|v| v * place.scale);
    let moved = (rect.center() - still(next).center()) / geometry.unit;
    if rect != base {
        next.position = (Vec2::from(next.position) + moved).into();
    }
    next.rotation += place.rotation;
    next.opacity *= place.opacity;
    next.visible &= place.visible;
    let seen = arrange::Seen {
        slot,
        rect,
        shown: next.visible,
    };
    (next, seen, place.tint.unwrap_or([255; 3]))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn hud<'a>(
    painter: &'a Painter,
    skin: &'a Skin,
    screen: Rect,
    field: Rect,
    view: &'a GameplaySnapshot<'a>,
    animation: &'a LegacyAnimation,
    text: &'a mut HudText,
    layout: Option<&'a HudLayout>,
    pieces: &'a PieceSkins,
    extras: Option<&'a extras::Extras>,
    mut items: Option<&mut Vec<Item>>,
) {
    if !screen.is_positive() {
        return;
    }
    // Imported nodes may use either skin independently of the base skin.
    let mixed = layout.is_some_and(|layout| !layout.nodes.is_empty());
    let ctx = painter.ctx();
    let settings = view.settings;
    let arrangement = settings.play.layout(skin.active);
    let skinned = arrangement == Hud::Skin;
    let watched = arrange::watched(ctx);
    // The keys of a skin and its judgements are drawn by both.
    text.update(view, animation.shown, skinned || mixed, true);
    let frame = Frame {
        text,
        painter,
        skin,
        screen,
        field,
        view,
        animation,
        opacity: 1.,
        layout: arrangement,
        extras,
        editing: items.is_some() || watched,
    };
    let shown = |kind: HudKind| match kind {
        Replay => view.replay,
        Pace => settings.play.pace == Pace::Always && frame.knows(kind),
        _ => {
            let element = kind.element();
            element.is_some_and(|e| settings.hud_shows(arrangement, e)) && frame.knows(kind)
        }
    };
    let sets = &settings.interface;
    // Only a set of the player has an order of its own.
    let ranks = sets.editable().then(|| {
        let base = defaults(settings.progress_above_skin).iter().copied();
        let more = places::ALL.into_iter();
        let all: Vec<_> = if skinned {
            let more = more.filter(|k| !defaults(true).contains(k));
            base.chain(more).collect()
        } else {
            more.collect()
        };
        let slot = |kind: HudKind| kind.element().map(|e| Slot::Hud(arrangement, e));
        let usual: Vec<_> = all.into_iter().filter_map(slot).collect();
        let order = sets.order(&usual);
        (order != usual).then_some(order)
    });
    let ranks = ranks.flatten();
    // Default and imported layers already arrive in paint order. Only native
    // order overrides require buffering. A normal frame owns no editor strings.
    let edits = layout
        .map(|layout| &layout.edits)
        .filter(|edits| !edits.is_empty());
    let reorder = ranks.is_some() || edits.is_some_and(|e| e.overrides_order());
    let mut pending = Vec::new();
    let mut order = 0;
    let mut submit = |mut part: Part<'a>| {
        part.geometry.initial.order = order;
        order += 1;
        if part.kind == Replay && !view.replay {
            return;
        }
        let mut edit = edits.map_or(part.geometry.initial, |e| e.get(part.id, part.geometry));
        let mut tint = [255; 3];
        let own = part.id == part.kind.id();
        if let Some(element) = part.kind.element().filter(|_| own) {
            let slot = Slot::Hud(arrangement, element);
            let (hit, _) = part.hit_regions(&frame);
            let seen;
            (edit, seen, tint) = arranged(edit, part.geometry, hit, screen, sets, slot);
            if watched {
                arrange::note(ctx, seen);
            }
            let rank = ranks
                .as_ref()
                .and_then(|all| all.iter().position(|s| *s == slot));
            edit.order = rank.map_or(edit.order, |rank| rank as i32);
        }
        if reorder {
            pending.push((edit, tint, part));
        } else {
            part.paint(&frame, edit, tint, items.as_deref_mut());
        }
    };
    // HUDOverlay draws shared components, ruleset components, then the
    // playfield layer. A partial v1 document can override only the first.
    let nodes = layout.map_or(&[][..], |layout| layout.nodes.as_slice());
    let (back, front) = nodes.split_at(nodes.partition_point(|node| node.zone == HudZone::Shared));
    frame.nodes(back, pieces, &mut submit);
    let places = Places::new(arrangement, screen, field, shown);
    if skinned {
        let mut order = defaults(settings.progress_above_skin)
            .iter()
            .copied()
            .filter(|&kind| inherited(kind, layout))
            .peekable();
        if order.peek().is_some() {
            frame.legacy_defaults(order, layout, &mut |mut part| {
                part.geometry.initial.visible &= shown(part.kind);
                submit(part);
            });
        }
    }
    let imported = |kind| nodes.iter().any(|node| node.kind == kind);
    for kind in places::ALL {
        if skinned && defaults(true).contains(&kind) || imported(kind) {
            continue;
        }
        // The design of a skin may own the counters, not what is around them.
        if !skinned && defaults(true).contains(&kind) && !inherited(kind, layout) {
            continue;
        }
        let mut part = if skinned && kind == Keys {
            let s = legacy_scale(screen);
            let (size, unit, drawing) = frame.measure(Keys, s);
            let rect = Rect::from_center_size(
                screen.right_center() - vec2(size.x * 0.5 + 12. * s, 0.),
                size,
            );
            frame.inherited(Keys, rect, unit, drawing)
        } else {
            frame.inherited(kind, places.of(kind), places.u, Drawing::Ritsu)
        };
        part.geometry.initial.visible = shown(kind);
        submit(part);
    }
    frame.nodes(front, pieces, &mut submit);
    pending.sort_by_key(|(edit, ..)| edit.order);
    for (edit, tint, part) in pending {
        part.paint(&frame, edit, tint, items.as_deref_mut());
    }
}

enum Drawing {
    /// The counters of Ritsu, in the layout of the player.
    Ritsu,
    Legacy,
    Number(legacy::Number, Vec2),
    Rank(&'static str, &'static str),
    Keys,
}

struct Part<'a> {
    id: &'a str,
    kind: HudKind,
    geometry: Geometry,
    skin: &'a Skin,
    scale: f32,
    drawing: Drawing,
}

impl Part<'_> {
    fn paint(&self, frame: &Frame<'_>, edit: Edit, tint: [u8; 3], items: Option<&mut Vec<Item>>) {
        let geometry = self.geometry;
        let rect = geometry.base;
        if let Some(items) = items {
            let (hit, secondary_hit) = self.hit_regions(frame);
            items.push(Item {
                id: self.id.to_owned(),
                kind: self.kind,
                geometry,
                edit,
                hit,
                secondary_hit,
            });
        }
        if !edit.visible || edit.opacity <= 0. || edit.scale.contains(&0.) {
            return;
        }
        let opacity = edit.opacity.clamp(0., 1.);
        let faded;
        let painter = if opacity < 1. {
            // egui handles text/panels. Native geometry and sprites take
            // opacity separately, including the clipped health fill.
            let mut layer = egui::Painter::clone(frame.painter);
            layer.multiply_opacity(opacity);
            faded = Painter::new(layer);
            faded.set_layer(ritsu_framework::render::Layer::Hud);
            &faded
        } else {
            frame.painter
        };
        let transformed;
        let clipped;
        let initial = geometry.initial;
        let painter = if edit.position == initial.position
            && edit.origin == initial.origin
            && edit.anchor == initial.anchor
            && edit.scale == [1., 1.]
            && edit.rotation == 0.
            && tint == [255; 3]
        {
            painter
        } else {
            let (sin, cos) = edit.rotation.to_radians().sin_cos();
            transformed = painter.transformed_tinted(
                geometry.transform(edit, Pos2::ZERO),
                vec2(cos, sin) * edit.scale[0],
                vec2(-sin, cos) * edit.scale[1],
                1.,
                tint,
            );
            // The default Argon plates bleed beyond the screen. Once a
            // counter is moved, its original local box must still crop it.
            if matches!(self.drawing, Drawing::Ritsu)
                && frame.layout == Hud::Lazer
                && matches!(self.kind, Score | Accuracy | Combo)
            {
                clipped = transformed.with_clip_rect(rect);
                &clipped
            } else {
                &transformed
            }
        };
        let frame = Frame {
            painter,
            skin: self.skin,
            opacity,
            ..*frame
        };
        let s = self.scale;
        match &self.drawing {
            Drawing::Number(number, margin) => number.draw(&frame, rect.min + *margin),
            Drawing::Legacy => legacy::draw(&frame, self.kind, rect, s),
            Drawing::Ritsu => argon::draw(&frame, self.kind, Region::new(rect), s),
            Drawing::Keys if self.skin.active => legacy::keys(&frame, rect, s),
            Drawing::Keys => stats::keys(&frame, rect, rect.width() / 28., false),
            Drawing::Rank(rank, name) => {
                if self.skin.active
                    && self
                        .skin
                        .draw(painter, name, rect.center(), s, alpha(WHITE, opacity))
                {
                    return;
                }
                let area = Region::new(rect);
                Panel::new(alpha(BACKGROUND, 0.9))
                    .sheared(6. * s)
                    .paint(painter, area);
                Text::new(27. * s, if *rank == "F" { RED } else { CYAN })
                    .shadow()
                    .paint(painter, area, Align2::CENTER_CENTER, *rank);
            }
        }
    }

    fn hit_regions(&self, frame: &Frame<'_>) -> (Rect, Option<Rect>) {
        let rect = self.geometry.base;
        let s = self.scale;
        let hit = match (&self.drawing, self.kind) {
            (Drawing::Number(_, margin), _) => rect.shrink2(*margin),
            (Drawing::Legacy, Health) => {
                let fill = self.skin.frame("scorebar-colour", frame.view.time_ms, "-");
                if let Some(size) = self.skin.sprite_size(&fill) {
                    let origin =
                        legacy::legacy_fill_origin(rect.min, s, self.skin.has("scorebar-marker"));
                    Rect::from_min_size(origin, size * s)
                } else if !self.skin.has("scorebar-bg") {
                    Rect::from_min_size(rect.min + vec2(12., 12.) * s, vec2(320., 8.) * s)
                } else {
                    rect
                }
            }
            (Drawing::Ritsu, Timing) if rect.height() > rect.width() * 0.1 => {
                let size = vec2(3.6 * s, rect.height());
                return (
                    Rect::from_min_size(rect.min, size),
                    Some(Rect::from_min_size(
                        rect.right_top() - vec2(size.x, 0.),
                        size,
                    )),
                );
            }
            _ => rect,
        };
        (hit, None)
    }
}
impl<'a> Frame<'a> {
    /// Whether there is something to say.
    fn knows(&self, kind: HudKind) -> bool {
        if self.editing {
            return true;
        }
        let insight = self.extras.and_then(|e| e.run.song.insight.as_ref());
        match kind {
            Pp => self.extras.is_some_and(|e| e.live.pp.is_some()),
            Stars => self.extras.is_some_and(|e| e.live.stars.is_some()),
            Pace => self.extras.is_some_and(|e| e.live.ahead.is_some()),
            PpTable => insight.is_some_and(|i| i.pp.is_some()),
            Bpm => insight.is_some(),
            Board => self.extras.is_some() && !self.view.replay,
            Mods => !self.view.config.codes().is_empty(),
            _ => true,
        }
    }
    fn inherited(&self, kind: HudKind, base: Rect, scale: f32, drawing: Drawing) -> Part<'a> {
        let geometry = Geometry::new(base, self.screen, legacy_scale(self.screen));
        Part {
            id: kind.id(),
            kind,
            geometry,
            skin: self.skin,
            scale,
            drawing,
        }
    }

    fn legacy_defaults(
        &self,
        order: impl Iterator<Item = HudKind>,
        layout: Option<&HudLayout>,
        submit: &mut impl FnMut(Part<'a>),
    ) {
        let s = legacy_scale(self.screen);
        let mut numbers = [(Score, 0.96), (Accuracy, 0.576), (Combo, 1.28)]
            .map(|(kind, scale)| Some(legacy::Number::measure(self, kind, s * scale)));
        let [score, accuracy, combo] = numbers.each_ref().map(|n| n.as_ref().unwrap().size());
        let bounds = legacy::bounds(
            self.screen,
            s,
            score,
            accuracy,
            combo,
            legacy::Number::reference(self, s),
        );
        let health = Rect::from_min_size(self.screen.min, self.health_size() * s);
        for kind in order {
            let part = match kind {
                Score | Accuracy | Combo => {
                    let index = match kind {
                        Score => 0,
                        Accuracy => 1,
                        _ => 2,
                    };
                    let number = numbers[index].take().expect("unique default HUD counter");
                    self.inherited(kind, bounds[index], s, Drawing::Number(number, Vec2::ZERO))
                }
                Progress => {
                    let mut part = self.inherited(kind, bounds[3], s, Drawing::Legacy);
                    if let Some(layout) = layout {
                        // Link in artwork space before applying this item's own
                        // edits. Both the reference and base travel with the
                        // group so a later anchor change won't break the link.
                        let [x, y] = layout.progress_offset;
                        let mut offset = vec2(x as f32, y as f32) * s;
                        if layout.progress_linked {
                            let parent = Geometry::new(health, self.screen, s);
                            let edit = layout.edits.get(Health.id(), parent);
                            let center = bounds[3].center();
                            offset = parent.transform(edit, center + offset) - center;
                            part.geometry.initial.rotation = edit.rotation;
                            part.geometry.initial.scale = edit.scale;
                            part.geometry.follows_health = true;
                        }
                        part.geometry.base = part.geometry.base.translate(offset);
                        part.geometry.reference = part.geometry.reference.translate(offset);
                    }
                    part
                }
                Health => self.inherited(kind, health, s, Drawing::Legacy),
                Timing => self.inherited(
                    kind,
                    Align2::CENTER_BOTTOM.anchor_size(
                        self.screen.center_bottom(),
                        vec2(self.view.windows[2] as f32 * 1.6, 24.) * s,
                    ),
                    s,
                    Drawing::Legacy,
                ),
                Replay => {
                    let bottom = Region::new(self.screen).pad(28. * s).rect.center_bottom();
                    self.inherited(
                        kind,
                        Align2::CENTER_BOTTOM.anchor_size(bottom, vec2(152., 28.) * s),
                        s,
                        Drawing::Legacy,
                    )
                }
                _ => continue,
            };
            submit(part);
        }
    }

    fn health_size(&self) -> Vec2 {
        self.skin.sprite_size("scorebar-bg").unwrap_or_else(|| {
            let fill = self.skin.frame("scorebar-colour", self.view.time_ms, "-");
            self.skin
                .sprite_size(&fill)
                .map_or(vec2(332., 20.), |size| {
                    size + legacy::legacy_fill_origin(
                        Pos2::ZERO,
                        1.,
                        self.skin.has("scorebar-marker"),
                    )
                    .to_vec2()
                })
        })
    }

    fn nodes(
        &self,
        nodes: &'a [HudNode],
        pieces: &'a PieceSkins,
        submit: &mut impl FnMut(Part<'a>),
    ) {
        for node in nodes {
            if node.kind == Unknown || node.scale.contains(&0.) {
                continue;
            }
            let skin = pieces.for_piece(node.piece).unwrap_or(self.skin);
            let frame = Self { skin, ..*self };
            let (reference, unit) = if node.zone == HudZone::Playfield {
                (self.field, self.field.width() / 512.)
            } else {
                (self.screen, legacy_scale(self.screen))
            };
            // Store the *unscaled* drawable. C# scale (including reflection)
            // replaces the constructor default and rotates around its origin.
            let (size, scale, drawing) = frame.measure(node.kind, unit);
            let base = place(
                reference,
                unit,
                node.anchor,
                node.origin,
                node.position,
                size,
            );
            let initial = Edit {
                position: node.position,
                origin: node.origin,
                anchor: node.anchor,
                scale: node.scale,
                rotation: node.rotation,
                opacity: node.opacity,
                visible: node.visible,
                locked: node.locked,
                order: 0,
            };
            let geometry = Geometry {
                base,
                reference,
                unit,
                initial,
                follows_health: false,
            };
            submit(Part {
                id: &node.id,
                kind: node.kind,
                geometry,
                skin,
                scale,
                drawing,
            });
        }
    }

    fn measure(&self, kind: HudKind, s: f32) -> (Vec2, f32, Drawing) {
        match kind {
            Rank => {
                let rank = grade(
                    self.view.stats.accuracy(),
                    self.view.stats.misses,
                    self.view.failed,
                );
                let name = match rank {
                    "SS" => "ranking-x-small",
                    "S" => "ranking-s-small",
                    "A" => "ranking-a-small",
                    "B" => "ranking-b-small",
                    "C" => "ranking-c-small",
                    "D" => "ranking-d-small",
                    _ => "ranking-f-small",
                };
                let size = self.skin.sprite_size(name).unwrap_or(Vec2::splat(52.));
                (size * s, s, Drawing::Rank(rank, name))
            }
            Keys => {
                let size = if self.skin.active {
                    vec2(46., 7.35 + 4. * 46. + 3. * 1.2)
                } else {
                    vec2(152., 36.)
                };
                (size * s, s, Drawing::Keys)
            }
            _ if !self.skin.active || kind == Judgments => {
                let places = Places::new(Hud::Lazer, self.screen, self.field, |_| true);
                (places.of(kind).size(), places.u, Drawing::Ritsu)
            }
            Score | Accuracy | Combo => {
                let number = legacy::Number::measure(self, kind, s);
                let margin = match kind {
                    Score => vec2(10., 0.),
                    Accuracy => vec2(17., 9.),
                    _ => Vec2::splat(10.),
                } * s;
                (
                    number.size() + 2. * margin,
                    s,
                    Drawing::Number(number, margin),
                )
            }
            _ => {
                let size = match kind {
                    Health => self.health_size(),
                    Progress => Vec2::splat(33.),
                    Timing => vec2(self.view.windows[2] as f32 * 1.6, 24.),
                    Replay => vec2(152., 28.),
                    _ => unreachable!(),
                };
                (size * s, s, Drawing::Legacy)
            }
        }
    }
}

fn place(
    reference: Rect,
    unit: f32,
    anchor: [f32; 2],
    origin: [f32; 2],
    position: [f32; 2],
    size: Vec2,
) -> Rect {
    let pivot = reference.min + reference.size() * Vec2::from(anchor) + Vec2::from(position) * unit;
    Rect::from_min_size(pivot - size * Vec2::from(origin), size)
}

// ScoreProcessor and OsuScoreProcessor (ppy Pty Ltd, MIT), standard without mods.
fn grade(accuracy: f32, misses: u32, failed: bool) -> &'static str {
    ritsu_contracts::profiles::grade(accuracy.into(), misses, failed)
}

#[cfg(test)]
mod tests {
    use super::argon::Layout;
    use super::legacy::{legacy_fill_origin, song_fraction};
    use super::*;

    #[test]
    fn progress_order_respects_artwork_preference() {
        for above in [true, false] {
            let order = defaults(above);
            let index = |kind| order.iter().position(|&k| k == kind).unwrap();
            assert_eq!(index(Progress) > index(Health), above);
            assert_eq!(order.iter().filter(|&&kind| kind == Progress).count(), 1);
        }
    }

    #[test]
    fn legacy_geometry_tracks_the_viewport_and_glyph_metrics() {
        for size in [
            vec2(1024., 768.),
            vec2(1280., 720.),
            vec2(1920., 1080.),
            vec2(3440., 1440.),
        ] {
            let viewport = Rect::from_min_size(Pos2::new(137., 93.), size);
            let s = legacy_scale(viewport);
            let [score, accuracy, combo, progress] = legacy::bounds(
                viewport,
                s,
                vec2(200., 40.) * s,
                vec2(110., 24.) * s,
                vec2(120., 48.) * s,
                [vec2(200., 40.) * s, vec2(110., 24.) * s],
            );
            assert_eq!(score.top(), viewport.top());
            assert_eq!(combo.left(), viewport.left() + 12.8 * s);
            assert_eq!(progress.center().y, accuracy.center().y);
            assert!((viewport.right() - progress.right() - 128. * s).abs() < 0.001);
            let placed = place(viewport, s, [1., 0.], [1., 0.], [-9.6, 0.], score.size());
            assert!((placed.min - score.min).length() < 0.001);
        }
    }

    #[test]
    fn standard_rank_accounts_for_misses_and_failure() {
        assert_eq!(grade(100., 0, false), "SS");
        assert_eq!(grade(95., 0, false), "S");
        assert_eq!(grade(96., 1, false), "A");
        assert_eq!(grade(90., 0, true), "F");
    }
    #[test]
    fn counters_use_map_time_and_finish_at_target() {
        let mut state = LegacyAnimation::default();
        assert_eq!(state.sample(0., 0, 1.), (0, 1.));
        assert_eq!(state.sample(100., 500, 0.5).0, 0);
        let half = state.sample(600., 500, 0.5);
        assert_eq!(half, (375, 0.5));
        assert_eq!(state.sample(600., 500, 0.5), half);
        assert_eq!(state.sample(1100., 500, 0.5), (500, 0.5));
    }

    #[test]
    fn legacy_whitecat_uses_logical_resolution() {
        assert!(!ritsu_contracts::Settings::default().progress_above_skin);
        for s in [1., 1.5, 2.] {
            let screen = Rect::from_min_size(Pos2::new(12., 15.), vec2(1366., 768.) * s);
            let scale = legacy_scale(screen);
            assert_eq!(vec2(2730., 160.) / 2. * scale, vec2(1365., 80.) * s);
            let origin = legacy_fill_origin(screen.min, scale, false);
            assert_eq!(origin, screen.min + vec2(4.8, 16.) * s);
            let marker = legacy_fill_origin(screen.min, scale, true);
            assert!((marker - screen.min - vec2(12., 12.48) * s).length() < 0.001);
        }
    }

    #[test]
    fn legacy_progress_changes_direction_at_first_note() {
        assert_eq!(song_fraction(0., 3000., 7000.), -1.);
        assert_eq!(song_fraction(1500., 3000., 7000.), -0.5);
        assert_eq!(song_fraction(3000., 3000., 7000.), 0.);
        assert_eq!(song_fraction(5000., 3000., 7000.), 0.5);
        assert_eq!(song_fraction(8000., 3000., 7000.), 1.);
        assert_eq!(song_fraction(3000., 3000., 3000.), 0.);
    }

    #[test]
    fn hud_keeps_the_playfield_clear() {
        for size in [
            vec2(320., 568.),
            vec2(640., 480.),
            vec2(1280., 720.),
            vec2(3440., 1440.),
        ] {
            let screen = Rect::from_min_size(Pos2::new(17., 29.), size);
            let field = field(screen);
            let hud = Layout::new(screen, field);
            for area in [hud.score, hud.replay, hud.accuracy, hud.combo, hud.progress] {
                assert!(screen.expand(0.01).contains_rect(area.rect));
                assert!(!field.intersects(area.rect), "{size:?} {area:?} {field:?}");
            }
            let combo = hud.combo.rect;
            assert!(combo.is_positive() && !combo.intersects(hud.progress.rect));
        }
    }
}
