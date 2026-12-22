//! HUD layout is evaluated in the destination viewport. Measurements precede
//! painting so artwork may occlude a component without changing its position.
use super::*;
use crate::layout::{HudKind, HudKind::*, HudLayout, HudNode, HudZone, PieceSkins};
use ritsu_contracts::GameplaySnapshot;
use ritsu_framework::ui::{
    Panel, Region, Text,
    Track::{Fr, Px},
    space,
};

mod argon;
mod legacy;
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
}

impl LegacyAnimation {
    pub(super) fn advance(&mut self, view: &GameplaySnapshot<'_>) {
        self.shown = self
            .sample(view.time_ms, view.stats.score, view.health.clamp(0., 1.))
            .0;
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

const ARGON: &[HudKind] = &[
    Timing, Score, Health, Accuracy, Combo, Judgments, Progress, Replay,
];
const LEGACY: &[HudKind] = &[Score, Accuracy, Combo, Progress, Timing, Replay, Health];
const LEGACY_ABOVE: &[HudKind] = &[Score, Accuracy, Combo, Timing, Replay, Health, Progress];

fn defaults(legacy: bool, above: bool) -> &'static [HudKind] {
    if !legacy {
        ARGON
    } else if above {
        LEGACY_ABOVE
    } else {
        LEGACY
    }
}

fn inherited(kind: HudKind, layout: Option<&HudLayout>) -> bool {
    let zone = match kind {
        Timing | Combo | Judgments => HudZone::Osu,
        _ => HudZone::Shared,
    };
    layout.is_none_or(|layout| layout.inherits(zone))
}

struct Frame<'a> {
    painter: &'a Painter,
    skin: &'a Skin,
    screen: Rect,
    field: Rect,
    view: &'a GameplaySnapshot<'a>,
    animation: &'a LegacyAnimation,
    opacity: f32,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn hud(
    painter: &Painter,
    skin: &Skin,
    screen: Rect,
    field: Rect,
    view: &GameplaySnapshot<'_>,
    animation: &LegacyAnimation,
    layout: Option<&HudLayout>,
    pieces: &PieceSkins,
) {
    if !screen.is_positive() {
        return;
    }
    let frame = Frame {
        painter,
        skin,
        screen,
        field,
        view,
        animation,
        opacity: 1.,
    };
    // HUDOverlay draws shared components, ruleset components, then the
    // playfield layer. A partial v1 document can override only the first.
    let nodes = layout.map_or(&[][..], |layout| layout.nodes.as_slice());
    let (back, front) = nodes.split_at(nodes.partition_point(|node| node.zone == HudZone::Shared));
    frame.nodes(back, pieces);
    let order = defaults(skin.active, view.settings.progress_above_skin);
    let mut inherited = order
        .iter()
        .copied()
        .filter(|&kind| inherited(kind, layout))
        .peekable();
    if inherited.peek().is_some() {
        if skin.active {
            let translation = layout.map_or([0, 0], |l| l.progress_offset);
            frame.legacy_defaults(inherited, translation);
        } else {
            let argon = argon::Layout::new(screen, field);
            for kind in inherited {
                argon::draw(
                    painter,
                    view,
                    kind,
                    Region::new(argon.region(kind, screen)),
                    argon.scale,
                    1.,
                );
            }
        }
    }
    frame.nodes(front, pieces);
}

impl Frame<'_> {
    fn nodes(&self, nodes: &[HudNode], pieces: &PieceSkins) {
        // A saved layer has an explicit paint order. Never sort it by kind or
        // promote its progress circles because of the family's default setting.
        for node in nodes {
            if !node.visible || node.kind == Unknown || node.opacity <= 0. || node.scale[0] == 0. {
                continue;
            }
            let skin = pieces.for_piece(node.piece).unwrap_or(self.skin);
            let opacity = node.opacity.clamp(0., 1.);
            if opacity == 1. {
                Frame { skin, ..*self }.custom(node);
            } else {
                // egui handles text/panels. Native geometry and sprites take the
                // same opacity separately, including the clipped health fill.
                let mut layer = egui::Painter::clone(self.painter);
                layer.multiply_opacity(opacity);
                let faded = Painter::new(layer);
                faded.set_layer(ritsu_framework::render::Layer::Hud);
                Frame {
                    painter: &faded,
                    skin,
                    opacity,
                    ..*self
                }
                .custom(node);
            }
        }
    }

    fn legacy_defaults(&self, order: impl Iterator<Item = HudKind>, translation: [i32; 2]) {
        let s = legacy_scale(self.screen);
        let numbers = [(Score, 0.96), (Accuracy, 0.576), (Combo, 1.28)]
            .map(|(kind, scale)| legacy::Number::measure(self, kind, s * scale));
        let [score, accuracy, combo] = numbers.each_ref().map(legacy::Number::size);
        let bounds = legacy::bounds(self.screen, s, score, accuracy, combo);
        for kind in order {
            let index = match kind {
                Score => 0,
                Accuracy => 1,
                Combo => 2,
                _ => {
                    let rect = match kind {
                        Progress => bounds[3]
                            .translate(vec2(translation[0] as f32, translation[1] as f32) * s),
                        Replay => Region::new(self.screen).pad(28. * s).rect,
                        _ => self.screen,
                    };
                    legacy::draw(self, kind, rect, s);
                    continue;
                }
            };
            numbers[index].draw(self, bounds[index].min);
        }
    }

    fn custom(&self, node: &HudNode) {
        let (reference, unit) = if node.zone == HudZone::Playfield {
            (self.field, self.field.width() / 512.)
        } else {
            (self.screen, legacy_scale(self.screen))
        };
        let zoom = node.scale[0].abs();
        let kind = node.kind;
        let s = unit * zoom;
        let place = |size| {
            place(
                reference,
                unit,
                node.anchor,
                node.origin,
                node.position,
                size,
            )
        };
        match kind {
            Rank => {
                let area = Region::new(place(Vec2::splat(52. * s)));
                let rank = grade(
                    self.view.stats.accuracy(),
                    self.view.stats.misses,
                    self.view.failed,
                );
                if self.skin.active {
                    let name = match rank {
                        "SS" => "ranking-x-small",
                        "S" => "ranking-s-small",
                        "A" => "ranking-a-small",
                        "B" => "ranking-b-small",
                        "C" => "ranking-c-small",
                        "D" => "ranking-d-small",
                        _ => "ranking-f-small",
                    };
                    if let Some(size) = self.skin.sprite_size(name)
                        && self.skin.draw(
                            self.painter,
                            name,
                            place(size * s).center(),
                            s,
                            alpha(WHITE, self.opacity),
                        )
                    {
                        return;
                    }
                }
                Panel::new(alpha(BACKGROUND, 0.9))
                    .sheared(6. * s)
                    .paint(self.painter, area);
                Text::new(27. * s, if rank == "F" { RED } else { CYAN })
                    .shadow()
                    .paint(self.painter, area, Align2::CENTER_CENTER, rank);
            }
            Keys if self.skin.active => {
                legacy::keys(self, place(vec2(46., 7.35 + 4. * 46. + 3. * 1.2) * s), s)
            }
            Keys => keys(self.painter, place(vec2(152., 36.) * s), self.view.keys, s),
            _ if !self.skin.active || kind == Judgments => {
                let layout = argon::Layout::new(self.screen, self.field);
                let mut size = layout.region(kind, self.screen).size();
                if kind == Replay {
                    size = vec2(152., 28.) * layout.scale;
                }
                argon::draw(
                    self.painter,
                    self.view,
                    kind,
                    Region::new(place(size * zoom)),
                    layout.scale * zoom,
                    self.opacity,
                );
            }
            Score | Accuracy | Combo => {
                let number = legacy::Number::measure(self, kind, s);
                // Saved scales replace constructor defaults. Include the
                // drawable's margins when positioning its origin.
                let margin = match kind {
                    Score => vec2(10., 0.),
                    Accuracy => vec2(17., 9.),
                    _ => Vec2::splat(10.),
                } * s;
                number.draw(self, place(number.size() + 2. * margin).min + margin);
            }
            _ => {
                let size = match kind {
                    Health => self
                        .skin
                        .sprite_size("scorebar-bg")
                        .unwrap_or(vec2(332., 20.)),
                    Progress => Vec2::splat(33.),
                    Timing => vec2(self.view.windows[2] as f32 * 1.6, 24.),
                    Replay => vec2(152., 28.),
                    _ => return,
                };
                legacy::draw(self, kind, place(size * s), s);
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
    if failed {
        "F"
    } else if accuracy == 100. && misses == 0 {
        "SS"
    } else if accuracy >= 95. && misses == 0 {
        "S"
    } else if accuracy >= 90. {
        "A"
    } else if accuracy >= 80. {
        "B"
    } else if accuracy >= 70. {
        "C"
    } else {
        "D"
    }
}

fn keys(p: &Painter, rect: Rect, pressed: u8, s: f32) {
    let cells = Region::new(rect).row(3. * s, [Fr(1.); 4]);
    for (i, (cell, label)) in cells.into_iter().zip(["K1", "K2", "M1", "M2"]).enumerate() {
        let active = pressed & (1 << i) != 0;
        Panel::new(if active { PINK } else { CONTROL })
            .rounded(4. * s)
            .paint(p, cell);
        Text::new(16. * s, if active { BACKGROUND } else { WHITE })
            .mono()
            .paint(p, cell, Align2::CENTER_CENTER, label);
    }
}
#[cfg(test)]
mod tests {
    use super::argon::Layout;
    use super::legacy::{legacy_fill_origin, song_fraction};
    use super::*;

    #[test]
    fn progress_order_respects_artwork_preference() {
        for above in [true, false] {
            let order = defaults(true, above);
            let index = |kind| order.iter().position(|&k| k == kind).unwrap();
            assert_eq!(index(Progress) > index(Health), above);
            assert_eq!(order.iter().filter(|&&kind| kind == Progress).count(), 1);
            assert_eq!(defaults(false, above), ARGON);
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
            for area in [
                hud.score,
                hud.replay,
                hud.accuracy,
                hud.combo,
                hud.progress,
                hud.judgments,
            ] {
                assert!(screen.expand(0.01).contains_rect(area.rect));
                assert!(!field.intersects(area.rect));
            }
            assert!(hud.progress.rect.width() > 150. * hud.scale);
            assert!(hud.combo.rect.right() < hud.progress.rect.left());
            assert!(hud.progress.rect.right() < hud.judgments.rect.left());
        }
    }
}
