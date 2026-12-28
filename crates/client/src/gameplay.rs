// Argon visual references: osu.Game.Rulesets.Osu/Skinning/Argon and
// osu.Game/Skinning/ArgonSkin.cs (ppy Pty Ltd, MIT).
use crate::layout::{HudLayout, PieceSkins};
use crate::{
    duration,
    skin::{
        Skin,
        look::{Gradient, Hue, Piece, Size},
    },
    theme::*,
};
use egui::{Align2, Color32, Context, Pos2, Rect, Stroke, Vec2, vec2};
use ritsu_contracts::{GameplaySnapshot, HitEffect, Judged, Kind, Object, mods};
use ritsu_framework::render::Painter;
use std::collections::VecDeque;
use std::f32::consts::TAU;

#[cfg(test)]
mod preview;
mod slider;
pub use extras::Skip;

/// Seconds between a failure and its menu: shorter than the 2.5 of osu!.
pub const FALL: f32 = 1.;
/// The most the background leaves its place on each side, of the screen.
const SWAY: f32 = 0.025;
pub use slider::{SliderMetrics, SliderReserve};

const WHITE: Color32 = Color32::WHITE;
pub(crate) const CURSOR: Color32 = Color32::from_rgb(252, 97, 143);
const CURSOR_DARK: Color32 = Color32::from_rgb(187, 26, 65);
pub(crate) const PALETTE: [Color32; 6] = [
    Color32::from_rgb(241, 116, 0),
    Color32::from_rgb(0, 241, 53),
    Color32::from_rgb(0, 82, 241),
    Color32::from_rgb(241, 0, 0),
    Color32::from_rgb(232, 235, 0),
    Color32::from_rgb(92, 0, 241),
];

#[derive(Default)]
pub struct Gameplay {
    pub(super) background: crate::background::Background,
    pub(super) skin: Skin,
    pub(crate) hud_layout: Option<HudLayout>,
    pub(crate) piece_skins: PieceSkins,
    /// Only for a real play or replay.
    pub(crate) extras: Option<extras::Extras>,
    player: GameplayState,
    /// Behind the skin of a workshop, without a background.
    pub backdrop: Option<Color32>,
}

impl Gameplay {
    pub fn sounds(&self) -> impl Iterator<Item = (&str, &[u8])> + '_ {
        self.skin.sounds()
    }
    pub(crate) fn skin(&self) -> &Skin {
        &self.skin
    }
    pub fn reset(&mut self) {
        self.player.reset();
    }
    pub(crate) fn change(&mut self, next: Self) {
        let old = std::mem::replace(self, next);
        self.background = old.background;
        self.extras = old.extras;
        self.player = old.player;
        self.backdrop = old.backdrop;
    }

    /// Sends some of the images to the graphics card. True once all are there.
    pub fn warm(&mut self, ctx: &Context) -> bool {
        let mut budget = crate::skin::UploadBudget::default();
        self.skin.warm(ctx, &mut budget)
            && self.piece_skins.warm(ctx, &mut budget)
            && self.background.warm(ctx, &mut budget)
    }

    pub fn prepare(&mut self, ctx: &Context) {
        self.skin.prepare(ctx);
        self.piece_skins.prepare(ctx);
        self.background.prepare(ctx);
    }

    pub fn draw(&mut self, ctx: &Context, view: &GameplaySnapshot<'_>) {
        self.draw_transition(ctx, view, None);
    }

    pub(super) fn draw_transition(
        &mut self,
        ctx: &Context,
        view: &GameplaySnapshot<'_>,
        failure: Option<f32>,
    ) {
        self.prepare(ctx);
        let mut player = std::mem::take(&mut self.player);
        player.failure = failure;
        self.draw_view(ctx, &mut player, ctx.screen_rect(), view);
        self.player = player;
    }

    /// For a seek, reset and replay earlier snapshots in order. Only the
    /// final snapshot goes to draw_view. Warmup never submits geometry.
    pub fn advance(&self, state: &mut GameplayState, screen: Rect, view: &GameplaySnapshot<'_>) {
        let still = self.extras.as_ref().is_some_and(|e| e.back.is_some());
        state.advance(&self.skin, screen, view, still);
    }

    /// Prepare shared textures once before drawing all views in the frame.
    pub fn draw_view(
        &self,
        ctx: &Context,
        state: &mut GameplayState,
        screen: Rect,
        view: &GameplaySnapshot<'_>,
    ) {
        state.hud_items.clear();
        if screen.is_positive() && screen.is_finite() {
            self.advance(state, screen, view);
            state.draw(self, ctx, screen, view);
        }
    }

    /// The objects over what is already there.
    pub(crate) fn draw_alone(
        &self,
        ctx: &Context,
        state: &mut GameplayState,
        screen: Rect,
        view: &GameplaySnapshot<'_>,
    ) {
        state.alone = true;
        self.draw_view(ctx, state, screen, view);
    }
}

#[derive(Default)]
pub struct GameplayState {
    failure: Option<f32>,
    /// From -1 to 1 on each axis, against the cursor.
    sway: Vec2,
    sliders: slider::Cache,
    held: after::Held,
    counters: hud::LegacyAnimation,
    hud_text: hud::HudText,
    editing: bool,
    /// Where it is drawn, when it is not the whole of the background.
    place: Option<(egui::LayerId, Rect)>,
    /// Without a background.
    alone: bool,
    hud_items: Vec<crate::hud_edit::Item>,
    trail: VecDeque<(f64, [f32; 2])>,
    last_time: Option<f64>,
    previous_first: Option<Object>,
    previous_note: Option<Object>,
    cursor_expansion: f32,
    flashlight: Option<visibility::Flashlight>,
    blinds: masks::Blinds,
    cursor_alpha: Option<f32>,
    ripple_keys: u8,
    ripples: VecDeque<(f64, [f32; 2])>,
}

mod after;
pub(crate) mod extras;
mod masks;
mod visibility;

impl crate::Client {
    pub fn slider_metrics(&self) -> SliderMetrics {
        self.game.player.slider_metrics()
    }
}

impl GameplayState {
    pub fn slider_metrics(&self) -> SliderMetrics {
        self.sliders.last
    }

    pub fn reset(&mut self) {
        self.hud_items.clear();
        *self = Self {
            editing: self.editing,
            place: self.place,
            alone: self.alone,
            hud_items: std::mem::take(&mut self.hud_items),
            ..Self::default()
        };
    }

    /// Retain the last painted HUD geometry only for interactive previews.
    pub fn set_editing(&mut self, editing: bool) {
        self.editing = editing;
        if !editing {
            self.hud_items.clear();
        }
    }

    /// Only this part of the screen is painted, in this layer.
    pub fn draw_in(&mut self, layer: egui::LayerId, clip: Rect) {
        self.place = Some((layer, clip));
    }

    pub fn hud_items(&self) -> &[crate::hud_edit::Item] {
        &self.hud_items
    }

    /// The background follows the cursor with a small delay.
    fn sway(&mut self, view: &GameplaySnapshot<'_>) {
        let [x, y] = view.cursor;
        let to = vec2(1. - x / 256., 1. - y / 192.).clamp(Vec2::splat(-1.), Vec2::splat(1.));
        let step = self.last_time.map_or(0., |last| view.time_ms - last) as f32;
        self.sway += (to - self.sway) * (1. - (-step.max(0.) / 180.).exp());
    }

    /// `still`: the play waits for the cursor, so no trail could fade.
    fn advance(&mut self, skin: &Skin, screen: Rect, view: &GameplaySnapshot<'_>, still: bool) {
        if self.last_time.is_some_and(|last| view.time_ms < last) {
            self.reset();
        }
        self.sway(view);
        if view.config.active("CN") {
            return;
        }
        if view.config.active("BL") {
            self.blinds.advance(view, self.last_time);
        }
        self.cursor_alpha = view
            .config
            .active("NS")
            .then(|| masks::no_scope(view, self.cursor_alpha, self.last_time));
        if let Some(first) = view.objects.first() {
            if let Some(previous) = &self.previous_first
                && previous.start < first.start
                && previous.end <= first.start
            {
                self.previous_note = Some(previous.clone());
            }
            if self
                .previous_first
                .as_ref()
                .is_none_or(|previous| previous.start != first.start)
            {
                self.previous_first = Some(first.clone());
            }
        }
        self.held.advance(view.tracking, view.time_ms);
        self.counters.advance(view);
        if view.show_cursor {
            let field_scale = game_field(screen, view.settings).width() / 512.;
            self.advance_cursor(skin, field_scale, view, still);
        }
        self.flashlight = if view.mods & mods::FL != 0 {
            Some(visibility::Flashlight::advance(
                self.flashlight,
                view,
                self.last_time,
            ))
        } else {
            None
        };
        self.last_time = Some(view.time_ms);
    }

    fn draw(
        &mut self,
        assets: &Gameplay,
        ctx: &Context,
        screen: Rect,
        view: &GameplaySnapshot<'_>,
    ) {
        let skin = &assets.skin;
        let (layer, clip) = self.place.unwrap_or((egui::LayerId::background(), screen));
        let painter = Painter::new(
            ctx.layer_painter(layer)
                .with_clip_rect(clip.intersect(screen)),
        );
        use ritsu_framework::render::Layer;
        painter.set_layer(Layer::Background);
        let field = game_field(screen, view.settings);
        let scale = field.width() / 512.0;
        let radius = view.radius * scale;
        let backdrop = if self.alone {
            Some(Color32::TRANSPARENT)
        } else {
            assets.backdrop
        };
        // The swapchain clears to black. Avoid a second full-screen layer under opaque maps.
        let cinema = view.config.active("CN");
        let dim = if cinema {
            0.
        } else if view.settings.lighten_breaks {
            view.settings.dim * (1. - view.break_progress * 0.5)
        } else {
            view.settings.dim
        };
        let brightness = ((1.0 - dim.clamp(0., 1.)) * 255.).round() as u8;
        if backdrop.is_some()
            || !assets.background.opaque
            || (brightness == 0 && screen != ctx.screen_rect())
        {
            painter.rect_filled(
                screen,
                0,
                if let Some(color) = backdrop {
                    color
                } else if skin.active || assets.background.opaque {
                    Color32::BLACK
                } else {
                    Color32::from_rgb(5, 5, 9)
                },
            );
        }
        if backdrop.is_none()
            && (brightness > 0 || !assets.background.opaque)
            && let Some(bg) =
                assets
                    .background
                    .blurred_texture(if cinema { 0. } else { view.settings.blur })
        {
            let size = bg.size_vec2();
            let mut factor = (screen.width() / size.x).max(screen.height() / size.y);
            let mut center = screen.center();
            let depth = if ritsu_framework::ui::motion::reduced(ctx) {
                0.
            } else {
                view.settings.play_parallax.clamp(0., 1.)
            };
            if depth > 0. {
                // Larger by as much as it moves: no side ever shows.
                factor *= 1. + 2. * SWAY * depth;
                center += self.sway * SWAY * depth * screen.size();
            }
            painter.image(
                bg.id(),
                Rect::from_center_size(center, size * factor),
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                Color32::from_gray(brightness),
            );
        }

        if cinema {
            return;
        }
        if let Some(t) = self.failure {
            painter.rect_filled(
                screen,
                0,
                Color32::from_black_alpha((178. * (t * FALL / 0.06).min(1.)) as u8),
            );
        }
        if view.settings.low_health_red && view.health < 0.3 {
            let opacity = ((0.3 - view.health) / 0.3).clamp(0., 1.);
            painter.rect_filled(
                screen,
                0,
                alpha(
                    Color32::from_rgb(149, 6, 33),
                    opacity * 0.55 * self.failure.map_or(1., |t| (1. - 2.5 * t).max(0.)),
                ),
            );
        }
        // Mirror FailAnimationContainer on presentation geometry only. Keep the HUD and clock stable.
        let falling = self.failure.filter(|&t| t < 1.).map(|t| {
            let eased = 1. - (1. - t).powi(4);
            let scale = 1. - 0.15 * eased;
            let x = Vec2::angled(eased.to_radians()) * scale;
            let y = vec2(-x.y, x.x);
            let center = field.center();
            painter.transformed_faded(
                center - x * center.x - y * center.y,
                x,
                y,
                (1. - 2. * t).max(0.),
            )
        });
        let base = &painter;
        let painter = falling.as_ref().unwrap_or(base);
        let barrel = ritsu_contracts::visual_mods::Roll::at(view.config, view.time_ms);
        let rolled = barrel.map(|roll| {
            let x = Vec2::angled(roll.angle) * ritsu_contracts::visual_mods::Roll::SCALE;
            let y = vec2(-x.y, x.x);
            let center = field.center();
            painter.transformed(center - x * center.x - y * center.y, x, y)
        });
        let painter = rolled.as_ref().unwrap_or(painter);
        painter.set_layer(Layer::Gameplay);
        if view.settings.playfield_border {
            painter.rect_stroke(
                field,
                0,
                Stroke::new(scale.max(1.), alpha(WHITE, 0.5)),
                egui::StrokeKind::Outside,
            );
        }
        // Follow points are behind objects (including the connection to the last
        // judged object, retained only for the lifetime of those points).
        if skin.look.shows(Piece::Follow)
            && !["MG", "RP", "DP"].iter().any(|m| view.config.active(m))
        {
            if let (Some(first), Some(previous)) = (view.objects.first(), &self.previous_note) {
                follow_points(
                    painter,
                    skin,
                    field,
                    previous,
                    first,
                    view.time_ms,
                    view.preempt_ms,
                );
            }
            for pair in view.objects.windows(2) {
                follow_points(
                    painter,
                    skin,
                    field,
                    &pair[0],
                    &pair[1],
                    view.time_ms,
                    view.preempt_ms,
                );
            }
        }
        if view.settings.hit_lighting && skin.look.shows(Piece::Lighting) {
            for object in view.leaving.iter().chain(view.objects) {
                let Some(head) = object.marks.head.filter(|head| head.result > 0) else {
                    continue;
                };
                let Some((size, strength)) = after::lighting(view.time_ms - head.at) else {
                    continue;
                };
                let center = point(field, object.pos[0], object.pos[1]);
                let judged = skin.look.flat(Hue::of(head.result));
                let colour = judged.unwrap_or_else(|| combo_colour(skin, object, view));
                let [r, g, b, _] = alpha(colour, strength).to_array();
                let light = Color32::from_rgb_additive(r, g, b);
                if !skin.draw(painter, "lighting", center, radius / 64. * size, light)
                    && skin.active
                {
                    let stops = [(0., light), (0.4, light.gamma_multiply(0.4))];
                    let stops = [stops[0], stops[1], (1., Color32::TRANSPARENT)];
                    radial_disk(painter, center, radius * 2. * size, &stops);
                }
            }
        }
        let drop_object = |object: &Object| {
            self.failure.filter(|&t| t < 1.).map(|t| {
                let pivot = point(field, object.pos[0], object.pos[1]);
                // A stable seed keeps the rotation identical across frames and replays.
                let seed = (object.start as u32).wrapping_mul(2654435761);
                let angle = (seed as f32 / u32::MAX as f32 - 0.5) * std::f32::consts::PI * t;
                let x = Vec2::angled(angle) * (1. - 0.5 * t);
                let y = vec2(-x.y, x.x);
                painter.transformed(
                    pivot - x * pivot.x - y * pivot.y + vec2(0., 400. * scale * t),
                    x,
                    y,
                )
            })
        };
        for object in view.objects.iter().rev() {
            if matches!(object.kind, Kind::Spinner) {
                let falling_object = drop_object(object);
                let painter = falling_object.as_ref().unwrap_or(painter);
                spinner(painter, skin, field, object, view);
            }
        }
        for object in view.objects.iter().rev() {
            if !matches!(object.kind, Kind::Spinner) {
                let falling_object = drop_object(object);
                let painter = falling_object.as_ref().unwrap_or(painter);
                let scaled = visibility::transform(painter, view, field, object);
                if let Some([x, y]) = object.decoy {
                    let center = point(field, x, y);
                    let elapsed = view.time_ms - visibility::appearance_reference(view, object)
                        + view.preempt_ms;
                    let opacity = if view.config.active("HD")
                        && view.config.value("HD", "only_fade_approach_circles") == 0.
                    {
                        hidden_circle(elapsed, view.preempt_ms)
                    } else {
                        (elapsed / fade_time(view.preempt_ms)).clamp(0., 1.) as f32
                    };
                    let color = if view.config.value("DCY", "style") == 1. {
                        Color32::GRAY
                    } else {
                        combo_colour(skin, object, view)
                    };
                    let number = view.config.value("DCY", "number");
                    hit_circle(
                        painter,
                        center,
                        radius,
                        color,
                        opacity,
                        (number >= 0.).then_some(number as usize),
                    );
                    if number < 0. {
                        for sign in [-1., 1.] {
                            let d = vec2(1., sign) * radius * 0.34;
                            painter.line_segment(
                                [center - d, center + d],
                                Stroke::new(radius * 0.1, alpha(WHITE, opacity)),
                            );
                        }
                    }
                }
                draw_object(
                    scaled.as_ref().unwrap_or(painter),
                    skin,
                    field,
                    object,
                    view,
                    radius,
                    self.held,
                    &mut self.sliders,
                );
            }
        }
        // What is left of those already judged, in front as they come first.
        // Bubbles take their place.
        let instant = view.settings.hit_effect == HitEffect::Instant;
        if !view.config.active("BU") && !instant {
            for object in view.leaving.iter().rev() {
                let falling_object = drop_object(object);
                let painter = falling_object.as_ref().unwrap_or(painter);
                // A circle stays where it was hit.
                let moved = matches!(object.kind, Kind::Slider { .. })
                    .then(|| visibility::transform(painter, view, field, object))
                    .flatten();
                let painter = moved.as_ref().unwrap_or(painter);
                draw_object(
                    painter,
                    skin,
                    field,
                    object,
                    view,
                    radius,
                    self.held,
                    &mut self.sliders,
                );
            }
        }
        self.sliders.finish_frame();
        // Approach circles are proxied above all hit objects in the C# client.
        for object in view.objects.iter().rev() {
            if !matches!(object.kind, Kind::Spinner)
                && object.marks.head.is_none()
                && object.start + after::APPROACH > view.time_ms
                && (!view.config.active("DP")
                    || view.config.value("DP", "show_approach_circles") > 0.)
                && (object.start == view.first_hit_ms
                    || (view.mods & mods::HD == 0
                        && !view.config.active("TP")
                        && !view.config.active("SI")
                        && !view.config.active("GR")
                        && !view.config.active("DF")))
            {
                let falling_object = drop_object(object);
                let painter = falling_object.as_ref().unwrap_or(painter);
                let projected = visibility::transform(painter, view, field, object);
                let painter = projected.as_ref().unwrap_or(painter);
                let elapsed =
                    view.time_ms - visibility::appearance_reference(view, object) + view.preempt_ms;
                let opacity = (elapsed
                    / (2.0 * fade_time(view.preempt_ms))
                        .min(view.preempt_ms)
                        .max(1.0))
                .clamp(0.0, 1.0) as f32
                    * 0.9
                    * after::left(view.time_ms - object.start, after::APPROACH);
                let approach =
                    ((object.start - view.time_ms) / view.preempt_ms.max(1.0)).clamp(0., 1.) as f32;
                let shake = object.marks.shaken;
                let shake = shake.map_or(0., |at| after::shake(view.time_ms - at));
                let center =
                    point(field, object.pos[0], object.pos[1]) + vec2(shake * radius / 64., 0.);
                let approach = if view.config.active("FR") {
                    let duration = view.preempt_ms + object.start - object.combo_start;
                    1. + (4. * duration / view.preempt_ms.max(1.) - 1.) as f32
                        * ((object.start - view.time_ms) / duration.max(1.)).clamp(0., 1.) as f32
                } else {
                    visibility::approach_scale(view.config, approach)
                };
                if let Some([x, y]) = object.decoy {
                    painter.circle_stroke(
                        point(field, x, y),
                        radius * approach,
                        Stroke::new(radius * 0.055, alpha(WHITE, opacity)),
                    );
                }
                if !skin.look.shows(Piece::Approach) {
                    continue;
                }
                let own = skin.look.flat(Hue::Approach);
                let colour = own.unwrap_or_else(|| combo_colour(skin, object, view));
                let colour = alpha(colour, opacity);
                let graded = if own.is_some() {
                    skin.gradient(Hue::Approach, view.time_ms)
                } else {
                    combo_gradient(skin, object, view)
                };
                let radius = radius * skin.look.size(Size::Approach) * head_size(skin, object);
                let name = skin.variant("approachcircle", object.combo_index);
                let scale = radius / 64.0 * approach;
                if skin.draw_painted(painter, name, center, scale, colour, 0., true, graded) {
                    continue;
                }
                if let Some((gradient, turn)) = graded {
                    let half = radius * 0.0275;
                    painter.graded_ring(
                        center,
                        radius * approach - half,
                        radius * approach + half,
                        |at| gradient.color(at, turn).gamma_multiply(opacity),
                    );
                } else {
                    painter.circle_stroke(
                        center,
                        radius * approach,
                        Stroke::new(radius * 0.055, colour),
                    );
                }
            }
        }

        if view.config.active("BU") {
            visibility::bubbles(painter, view, field, radius);
        } else {
            for &(position, result, when) in view.hits {
                judgement(
                    painter,
                    skin,
                    point(field, position[0], position[1]),
                    radius,
                    result,
                    view.time_ms - when,
                );
            }
        }
        drop(rolled);
        drop(falling);
        let painter = base;
        if let Some(light) = self.flashlight {
            light.draw(painter, field, screen, view.tracking);
        }
        if view.config.active("BL") {
            self.blinds.draw(painter, field, screen);
        }
        painter.set_layer(Layer::Hud);
        let rests = view.settings.play.hud_rests;
        let peeks = ctx.input(|i| i.modifiers.ctrl) && !view.settings.keys.contains(&17);
        let extras = assets.extras.as_ref();
        let shown = crate::arrange::watched(ctx)
            || peeks
            || view.settings.show_hud
                && (!rests || view.replay || extras.is_none_or(|e| e.calm(view)));
        let shown = if rests || peeks {
            let id = egui::Id::new("play-hud-shown");
            ritsu_framework::ui::motion::toggle(ctx, id, shown, 0.3)
        } else {
            f32::from(shown)
        };
        if shown > 0. {
            let faded = (shown < 1.)
                .then(|| painter.transformed_faded(Pos2::ZERO, Vec2::X, Vec2::Y, shown));
            hud(
                faded.as_ref().unwrap_or(painter),
                skin,
                screen,
                field,
                view,
                &self.counters,
                &mut self.hud_text,
                assets.hud_layout.as_ref(),
                &assets.piece_skins,
                extras,
                self.editing.then_some(&mut self.hud_items),
            );
        }
        if let Some(extras) = extras.filter(|_| view.settings.show_hud || peeks) {
            extras.draw(ctx, painter, screen, view, skin.active);
        }
        if let Some(back) = assets.extras.as_ref().and_then(|e| e.back) {
            back.draw(painter, screen, view.settings, view.cursor);
        }

        let cursor_alpha = self.cursor_alpha.unwrap_or(1.);
        if view.show_cursor && cursor_alpha > 0.001 {
            painter.set_layer(Layer::Cursor);
            let faded = (cursor_alpha < 1.)
                .then(|| painter.transformed_faded(Pos2::ZERO, Vec2::X, Vec2::Y, cursor_alpha));
            self.draw_cursor(skin, faded.as_ref().unwrap_or(painter), field, view);
        }
    }

    fn advance_cursor(
        &mut self,
        skin: &Skin,
        field_scale: f32,
        view: &GameplaySnapshot<'_>,
        still: bool,
    ) {
        while self
            .ripples
            .front()
            .is_some_and(|(stamp, _)| view.time_ms - stamp >= 400.)
        {
            self.ripples.pop_front();
        }
        if view.settings.cursor_ripples && view.keys & !self.ripple_keys != 0 {
            self.ripples.push_back((view.time_ms, view.cursor));
        }
        self.ripple_keys = view.keys;
        let scale = field_scale * cursor_size(view);
        let cursor_scale = scale / 1.6;
        // Sampling interpolated positions keeps the short trail continuous when the
        // frame rate is lower than the mouse report rate. Map time makes pause and
        // replay deterministic.
        if view.settings.trail && skin.look.shows(Piece::Trail) && !still {
            let (legacy_trail, disjoint, fade_duration) = trail_style(skin);
            let density = skin.look.size(Size::TrailDensity);
            while self
                .trail
                .front()
                .is_some_and(|(t, _)| view.time_ms - *t > fade_duration)
            {
                self.trail.pop_front();
            }
            if disjoint {
                if self.trail.back().is_none_or(|(last, _)| {
                    view.time_ms - *last >= 1000.0 / 60.0 / f64::from(density)
                }) {
                    self.trail.push_back((view.time_ms, view.cursor));
                }
            } else if let Some(&(last_time, last)) = self.trail.back() {
                // Local interpolation keeps the sample count invariant under translation.
                let delta = vec2(view.cursor[0] - last[0], view.cursor[1] - last[1]) * field_scale;
                let interval = if legacy_trail {
                    skin.sprite_size("cursortrail").map_or(2.4 * scale, |size| {
                        size.x * cursor_scale / 2.5 / view.settings.cursor_scale.max(1.0)
                    })
                } else {
                    2.4 * scale
                };
                let interval = (interval / density).max(0.5);
                let steps = (delta.length() / interval)
                    .ceil()
                    .clamp(0.0, 64.0 * density.clamp(1., 8.)) as usize;
                if steps > 0 {
                    for step in 1..steps {
                        let a = step as f32 / steps as f32;
                        let stamp = last_time + (view.time_ms - last_time) * a as f64;
                        self.trail.push_back((
                            stamp,
                            [
                                last[0] + (view.cursor[0] - last[0]) * a,
                                last[1] + (view.cursor[1] - last[1]) * a,
                            ],
                        ));
                    }
                    // Store the exact endpoint. A rounded lerp can otherwise
                    // add a spurious sample when redrawing a paused replay.
                    self.trail.push_back((view.time_ms, view.cursor));
                } else if !legacy_trail && view.time_ms - last_time > 8.0 {
                    self.trail.push_back((view.time_ms, view.cursor));
                }
            } else {
                self.trail.push_back((view.time_ms, view.cursor));
            }

            let most = 200. * (density * skin.look.size(Size::TrailLength)).clamp(1., 10.);
            while self.trail.len() > most as usize {
                self.trail.pop_front();
            }
        } else {
            self.trail.clear();
        }
        let pressed = skin.look.sizes.get(&Size::Pressed).copied();
        let pressed = pressed.or(skin.cursor_expand.then_some(1.3));
        let target = pressed.filter(|_| view.pressed).unwrap_or(1.0);
        let elapsed = self
            .last_time
            .map_or(100.0, |previous| (view.time_ms - previous).max(0.0));
        let target = if view.config.active("BM") && view.break_progress == 0. {
            let max = view.config.value("BM", "max_cursor_size");
            target
                * (max * f64::from(view.stats.combo)
                    / view.config.value("BM", "max_size_combo_count"))
                .clamp(1., max) as f32
        } else {
            target
        };
        if self.cursor_expansion == 0.0 {
            self.cursor_expansion = 1.0;
        }
        let step = (elapsed / 100.0).clamp(0.0, 1.0) as f32;
        self.cursor_expansion += (target - self.cursor_expansion) * (1.0 - (1.0 - step).powi(2));
    }

    fn draw_cursor(
        &self,
        skin: &Skin,
        painter: &Painter,
        field: Rect,
        view: &GameplaySnapshot<'_>,
    ) {
        let look = &skin.look;
        let scale = field.width() / 512.0 * cursor_size(view) * look.size(Size::Cursor);
        if view.settings.cursor_ripples {
            for &(stamp, [x, y]) in &self.ripples {
                let t = ((view.time_ms - stamp) / 400.).clamp(0., 1.) as f32;
                painter.circle_stroke(
                    point(field, x, y),
                    scale * (10. + 36. * t),
                    Stroke::new(scale * 1.8, alpha(WHITE, (1. - t).powi(2))),
                );
            }
        }
        let cursor_scale = scale / 1.6;
        let rotation = if skin.cursor_rotate {
            (view.time_ms as f32 / 10_000.0) * TAU
        } else {
            0.0
        };
        let center = point(field, view.cursor[0], view.cursor[1]);
        if view.settings.trail && look.shows(Piece::Trail) {
            let (legacy_trail, disjoint, fade_duration) = trail_style(skin);
            for &(stamp, xy) in &self.trail {
                let opacity = (1.0 - ((view.time_ms - stamp) / fade_duration) as f32).clamp(0., 1.);
                // From the cursor to the end.
                let own = look.paint(Hue::Trail).map(|paint| {
                    let gradient = paint.gradient().map(|g| g.at(1. - opacity));
                    gradient.unwrap_or_else(|| paint.flat())
                });
                let wide = look.size(Size::TrailWidth);
                let opacity = if legacy_trail {
                    opacity
                } else {
                    opacity.powi(4)
                };
                let xy = point(field, xy[0], xy[1]);
                if legacy_trail && !disjoint && xy.distance(center) < cursor_scale {
                    continue;
                }
                if skin.draw_rotated(
                    painter,
                    "cursortrail",
                    xy,
                    cursor_scale * wide,
                    alpha(
                        own.unwrap_or(WHITE),
                        if disjoint { opacity } else { opacity * 0.8 },
                    ),
                    if skin.cursor_trail_rotate {
                        rotation
                    } else {
                        0.0
                    },
                    !disjoint || skin.cursor_centre,
                ) {
                    continue;
                }
                radial_disk(
                    painter,
                    xy,
                    7.5 * scale * wide,
                    &[
                        (0.0, alpha(own.unwrap_or(CURSOR), opacity * 0.35)),
                        (0.35, alpha(own.unwrap_or(CURSOR), opacity * 0.20)),
                        (1.0, Color32::TRANSPARENT),
                    ],
                );
            }
        }
        let hue = if view.pressed && look.paint(Hue::Pressed).is_some() {
            Hue::Pressed
        } else {
            Hue::Cursor
        };
        let own = look.flat(hue);
        if skin.draw_painted(
            painter,
            "cursor",
            center,
            cursor_scale * self.cursor_expansion,
            own.unwrap_or(WHITE),
            rotation,
            skin.cursor_centre,
            skin.gradient(hue, view.time_ms),
        ) {
            skin.draw_rotated(
                painter,
                "cursormiddle",
                center,
                cursor_scale,
                WHITE,
                0.0,
                skin.cursor_centre,
            );
            return;
        }
        let radius = 12.0
            * scale
            * if view.config.active("BM") || look.sizes.contains_key(&Size::Pressed) {
                self.cursor_expansion
            } else if view.pressed {
                1.14
            } else {
                1.0
            };
        let dark = own.map_or(CURSOR_DARK, |own| shade(own, 0.55));
        radial_disk(
            painter,
            center,
            radius,
            &[
                (0., alpha(dark, 0.30)),
                (0.74, alpha(dark, 0.34)),
                (0.76, dark),
                (0.96, own.unwrap_or(CURSOR)),
                (1.0, WHITE),
            ],
        );
        painter.circle_stroke(
            center,
            radius * 0.98,
            Stroke::new(scale * 0.8, alpha(WHITE, 0.8)),
        );
        if let Some((gradient, turn)) = skin.gradient(hue, view.time_ms) {
            painter.graded_ring(center, radius * 0.76, radius * 0.96, |at| {
                gradient.color(at, turn)
            });
        }
        radial_disk(
            painter,
            center,
            radius * 0.60,
            &[
                (0., WHITE),
                (0.16, WHITE),
                (0.23, alpha(CYAN, 0.35)),
                (1., Color32::TRANSPARENT),
            ],
        );
    }
}

// OsuCursor.GetScaleForCircleSize, expressed using the effective hit radius
// so practice mods and the skin editor share the same scale.
fn cursor_size(view: &GameplaySnapshot<'_>) -> f32 {
    if !view.settings.auto_cursor_size {
        return view.settings.cursor_scale;
    }
    let cs = ((54.4 - view.radius / 1.00041) / 4.48).clamp(0., 10.);
    view.settings.cursor_scale * (1. - 0.7 * (1. + cs - 5.) / 5.)
}

fn trail_style(skin: &Skin) -> (bool, bool, f64) {
    let legacy = skin.has("cursortrail");
    let disjoint = legacy && !skin.has("cursormiddle");
    let fade = if disjoint {
        150.
    } else if legacy {
        500.
    } else {
        130.
    };
    let fade = fade * f64::from(skin.look.size(Size::TrailLength));
    (legacy, disjoint, fade)
}

/// A slider and its ends have a size of their own.
fn head_size(skin: &Skin, object: &Object) -> f32 {
    skin.look.size(match object.kind {
        Kind::Slider { .. } => Size::Slider,
        _ => Size::Circle,
    })
}

fn combo_gradient<'a>(
    skin: &'a Skin,
    object: &Object,
    view: &GameplaySnapshot<'_>,
) -> Option<(&'a Gradient, f32)> {
    let settings = view.settings;
    let of_the_map =
        object.map_colour.is_some() && (settings.beatmap_colours || view.config.active("SY"));
    skin.combo_gradient(of_the_map, object.combo_index, view.time_ms)
}

fn combo_colour(skin: &Skin, object: &Object, view: &GameplaySnapshot<'_>) -> Color32 {
    if view.config.active("SY")
        && let Some([r, g, b]) = object.map_colour
    {
        return Color32::from_rgb(r, g, b);
    }
    let settings = view.settings;
    let colour = skin
        .combo_colour(
            object.map_colour,
            settings.beatmap_colours,
            object.combo_index,
        )
        .0
        .unwrap_or(PALETTE[object.combo_index % PALETTE.len()]);
    normalise_combo(colour, settings.combo_normalisation)
}

// DrawableHitObject.normaliseComboColour and HSPAColour (ppy, MIT).
// Keeping hue and saturation fixed scales the three sRGB channels equally.
// Mix in linear light before clipping high-intensity saturated colours.
fn normalise_combo(colour: Color32, amount: f32) -> Color32 {
    use egui::ecolor::{gamma_from_linear, linear_from_gamma};
    if amount == 0. {
        return colour;
    }
    let [r, g, b] = [colour.r(), colour.g(), colour.b()].map(|v| f32::from(v) / 255.);
    let brightness = (0.299 * r * r + 0.587 * g * g + 0.114 * b * b).sqrt();
    let [r, g, b] = [r, g, b].map(|v| {
        let target = if brightness == 0. {
            0.6
        } else {
            v * 0.6 / brightness
        };
        let start = linear_from_gamma(v);
        let mixed = start + amount.abs().min(1.) * (linear_from_gamma(target) - start);
        (gamma_from_linear(mixed) * 255.).round() as u8
    });
    Color32::from_rgb(r, g, b)
}

#[test]
fn normalisation_preserves_original_or_targets_hsp_brightness() {
    assert_eq!(normalise_combo(PALETTE[0], 0.), PALETTE[0]);
    assert_eq!(normalise_combo(Color32::BLACK, 1.), Color32::from_gray(153));
    assert_eq!(normalise_combo(WHITE, 1.), Color32::from_gray(153));
    assert_eq!(
        normalise_combo(Color32::GREEN, 1.),
        Color32::from_rgb(0, 200, 0)
    );
    assert_eq!(
        normalise_combo(Color32::BLACK, 0.5),
        Color32::from_gray(111)
    );
}

// OsuModHidden (ppy Pty Ltd, MIT). The head and tail fade together.
// The track instead fades from its usual fade-in until its final traversal.
fn hidden_circle(elapsed: f64, preempt: f64) -> f32 {
    let fraction = elapsed / preempt.max(1.);
    (fraction / 0.4).min((0.7 - fraction) / 0.3).clamp(0., 1.) as f32
}

#[test]
fn hidden_fades_before_judgement_at_any_ar() {
    for preempt in [450., 1200., 1800.] {
        assert_eq!(hidden_circle(0., preempt), 0.);
        assert!((hidden_circle(preempt * 0.4, preempt) - 1.).abs() < 0.001);
        assert_eq!(hidden_circle(preempt * 0.8, preempt), 0.);
    }
}

fn fade_time(preempt: f64) -> f64 {
    400.0 * (preempt / 450.0).clamp(0.01, 1.0)
}

fn alpha(colour: Color32, amount: f32) -> Color32 {
    colour.gamma_multiply(amount.clamp(0., 1.))
}

fn shade(colour: Color32, amount: f32) -> Color32 {
    Color32::from_rgb(
        (colour.r() as f32 * amount) as u8,
        (colour.g() as f32 * amount) as u8,
        (colour.b() as f32 * amount) as u8,
    )
}

// A concentric mesh makes the skin's gradient annuli continuous without painting
// a pile of translucent disks over each other.
fn radial_disk(painter: &Painter, center: Pos2, radius: f32, stops: &[(f32, Color32)]) {
    if radius <= 0.0 {
        return;
    }
    painter.geometry().rings(center, stops, radius, radius);
}

fn hit_circle(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    colour: Color32,
    opacity: f32,
    number: Option<usize>,
) {
    // Relative radii reproduce the ArgonMainCirclePiece border and gradient widths.
    let dark = alpha(shade(colour, 0.2), opacity);
    painter.circle_filled(center, radius * 0.517, dark);
    for (inner, outer, top, bottom) in [
        (0.517, 0.690, 1. / 1.5, 1. / 1.6),
        (0.690, 0.862, 1., 1. / 1.1),
    ] {
        painter.graded_ring(center, radius * inner, radius * outer, |at| {
            let strength = egui::lerp(top..=bottom, (at.y + 1.) * 0.5);
            alpha(shade(colour, strength), opacity)
        });
    }
    radial_disk(
        painter,
        center,
        radius,
        &[
            (0.862, Color32::TRANSPARENT),
            (0.863, dark),
            (0.931, dark),
            (0.932, alpha(WHITE, opacity)),
            (1., alpha(WHITE, opacity)),
        ],
    );
    if let Some(number) = number {
        circle_number(painter, center, radius, number, opacity);
    }
}

fn circle_number(painter: &Painter, center: Pos2, radius: f32, number: usize, opacity: f32) {
    ritsu_framework::ui::Label::new(radius * 0.84, alpha(WHITE, opacity))
        .bold()
        .tabular()
        .at(
            painter,
            center - vec2(0., radius * 0.035),
            Align2::CENTER_CENTER,
            &number.to_string(),
        );
}

fn chevron(painter: &Painter, center: Pos2, direction: Vec2, width: f32, color: Color32) {
    let side = vec2(-direction.y, direction.x);
    painter.add(egui::Shape::line(
        vec![
            center - direction * width * 0.25 + side * width * 0.40,
            center + direction * width * 0.30,
            center - direction * width * 0.25 - side * width * 0.40,
        ],
        Stroke::new(width * 0.17, color),
    ));
}

#[allow(clippy::too_many_arguments)]
fn draw_object(
    painter: &Painter,
    skin: &Skin,
    field: Rect,
    object: &Object,
    view: &GameplaySnapshot<'_>,
    radius: f32,
    held: after::Held,
    sliders: &mut slider::Cache,
) {
    let time = view.time_ms;
    let elapsed = time - visibility::appearance_reference(view, object) + view.preempt_ms;
    let hidden =
        view.mods & mods::HD != 0 && view.config.value("HD", "only_fade_approach_circles") == 0.;
    let traceable = object.start != view.first_hit_ms && view.config.active("TC");
    let fade = fade_time(view.preempt_ms);
    let opacity = (elapsed / fade).clamp(0., 1.) as f32;
    let head = if hidden {
        hidden_circle(elapsed, view.preempt_ms)
    } else {
        opacity
    };
    if opacity == 0.0 {
        return;
    }
    let color = combo_colour(skin, object, view);
    let center = point(field, object.pos[0], object.pos[1]);
    let radius = radius * head_size(skin, object);
    let kiai = after::kiai(view.beat, skin.active);
    let circle = |marked: Option<Judged>| after::Circle {
        judged: marked,
        time,
        effect: view.settings.hit_effect,
        lit: view.settings.hit_lighting,
        kiai,
    };
    let grey = after::grey(object.start - time);
    let shake = object.marks.shaken.map_or(0., |at| after::shake(time - at));
    let slides = matches!(object.kind, Kind::Slider { .. });
    // A slider shakes with its head, which shakes on its own too.
    let whole = if slides {
        shake * field.width() / 512.
    } else {
        0.
    };
    let center = center + vec2(shake * radius / 64., 0.);
    let moved = (grey < 1. || whole != 0.).then(|| {
        let tint = [(grey * 255.).round() as u8; 3];
        let origin = Pos2::new(whole, 0.);
        painter.transformed_tinted(origin, vec2(1., 0.), vec2(0., 1.), 1., tint)
    });
    let painter = moved.as_ref().unwrap_or(painter);
    let mut ball = None;
    // The whole of a slider fades out once it ends.
    let mut leaves = 1.;

    if let Kind::Slider {
        path,
        repeats,
        tick_positions,
    } = &object.kind
        && path.len() >= 2
    {
        let ended = time - object.end;
        leaves = after::left(ended, after::SLIDER);
        if leaves == 0. {
            return;
        }
        let head_hit = object.marks.head.is_some_and(|head| head.result > 0);
        let slider = sliders.project(field, object.start, path);
        let points = slider.points();
        let last = points.len() - 1;
        let traversal = if time >= object.start && object.end > object.start {
            ((time - object.start) / (object.end - object.start) * *repeats as f64)
                .clamp(0.0, *repeats as f64)
        } else {
            0.0
        };
        // At the exact tail stay on the final span so a retracted track never flashes back.
        let span = (traversal.floor() as u32).min(repeats.saturating_sub(1));
        let forward = span.is_multiple_of(2);
        let phase = traversal - f64::from(span);
        let phase = if forward { phase } else { 1.0 - phase };
        let index = phase * last as f64;
        let left = index.floor() as usize;
        let right = (left + 1).min(last);
        let ball_at = points[left].lerp(points[right], index.fract() as f32);
        let direction = (points[right.max(1)] - points[left.min(last - 1)]).normalized()
            * if forward { 1.0 } else { -1.0 };

        let reveal = if view.settings.snake_in {
            (3. * elapsed / view.preempt_ms.max(1.)).clamp(0., 1.)
        } else {
            1.
        };
        let retract = view.settings.snake_out && span + 1 >= *repeats && time >= object.start;
        let cut = if reveal < 1. || (retract && !forward) {
            let at = if reveal < 1. {
                reveal * last as f64
            } else {
                index
            };
            let i = at.floor() as usize;
            let tip = points[i].lerp(points[(i + 1).min(last)], at.fract() as f32);
            slider::Cut::Through(i, tip)
        } else if retract {
            slider::Cut::From(left, ball_at)
        } else {
            slider::Cut::Full
        };
        let opacity = opacity * leaves;
        let full = [points[0], points[1], points[last - 1], points[last]];
        let body = if hidden {
            let duration = object.end - object.start + view.preempt_ms - fade;
            opacity * (1. - ((elapsed - fade) / duration.max(1.)).clamp(0., 1.) as f32).powi(2)
        } else {
            opacity
        };
        let body = if head_hit && view.settings.snake_out {
            body * after::left(ended, after::BODY)
        } else {
            body
        };
        let style = if traceable {
            slider::Style::outline(radius, color)
        } else {
            slider::Style::new(skin, radius, color)
        };

        slider.draw(painter, style, cut, body);
        let duration = (object.end - object.start) / f64::from(*repeats);
        let since = time - object.start - f64::from(span) * duration;
        let mut minimum = (since / duration).clamp(0., 1.);
        for &tick in tick_positions {
            let progress = tick_progress(path, tick, forward, minimum);
            minimum = progress;
            let offset = progress * duration;
            let Some((size, light)) =
                tick_look(offset - since, offset, view.preempt_ms, span, hidden)
            else {
                continue;
            };
            let pos = point(field, tick[0], tick[1]);
            slider_tick(
                painter,
                skin,
                object,
                time,
                pos,
                radius * size,
                alpha(WHITE, light),
            );
        }

        let combo = object.combo_index;
        let custom = skin.has(skin.variant("sliderendcircle", combo));
        let (base, overlay) = end_images(custom);
        let base = skin.variant(base, combo);
        let draw_end = |pos, mark: Option<Judged>, amount: f32| {
            if traceable || !skin.has(base) {
                return;
            }
            let look = circle(mark).look(skin.number_grows);
            let amount = amount * look.opacity * leaves;
            if amount <= 0. {
                return;
            }
            let tint = judged_colour(skin, mark).unwrap_or(color);
            let size = radius * look.size;
            skin.draw(painter, base, pos, size / 64., alpha(tint, amount));
            skin.draw(
                painter,
                skin.variant(overlay, combo),
                pos,
                size / 64.,
                alpha(WHITE, amount),
            );
            skin_flash(
                painter,
                skin,
                base,
                pos,
                size,
                after::flash_colour(tint),
                amount * kiai,
            );
        };

        // Each end comes back when the previous circle on that side is hit.
        for index in (span..(span + 2).min(*repeats)).rev() {
            let (endpoint, direction) = if index.is_multiple_of(2) {
                (full[3], full[2] - full[3])
            } else {
                (full[0], full[1] - full[0])
            };
            let age = end_age(
                elapsed,
                view.preempt_ms,
                view.settings.snake_in,
                index,
                duration,
            );
            if age < 0. {
                continue;
            }
            let end_alpha = if hidden {
                head
            } else if index == 0 {
                (age / fade).min(1.) as f32
            } else {
                1.
            };
            if index + 1 == *repeats {
                draw_end(endpoint, object.marks.tail, end_alpha);
            } else {
                draw_end(endpoint, None, end_alpha);
                let light = arrow_alpha(age, index, duration);
                let size = if skin.has("reversearrow") {
                    radius * after::pulse(age)
                } else {
                    radius
                };
                reverse_arrow(painter, skin, endpoint, direction, size, color, light);
            }
        }

        if let Some(passed) = object
            .marks
            .passed
            .filter(|_| view.settings.hit_effect != HitEffect::Instant)
        {
            let hit = passed.judged.result > 0;
            let ms = time - passed.judged.at;
            let pos = point(field, passed.pos[0], passed.pos[1]);
            if passed.reversal {
                // The whole end goes away, on top of the fade of its circle.
                let left = after::arrow(ms, duration, hit).map_or(0., |(_, left)| left);
                draw_end(pos, Some(passed.judged), head * left);
                if let Some((size, left)) = passed_arrow(ms, duration, hit, hidden) {
                    let [first, second, before, end] = full;
                    let back = if pos.distance_sq(end) < pos.distance_sq(first) {
                        before - end
                    } else {
                        second - first
                    };
                    reverse_arrow(
                        painter,
                        skin,
                        pos,
                        back,
                        radius * size,
                        color,
                        opacity * left,
                    );
                }
            } else if !hidden && let Some((size, left)) = after::tick(ms, hit) {
                slider_tick(
                    painter,
                    skin,
                    object,
                    time,
                    pos,
                    radius * size,
                    alpha(WHITE, left * leaves),
                );
            }
        }
        if time >= object.start {
            ball = Some((ball_at, direction, ended));
        }
    }
    if leaves > 0. {
        draw_head(
            painter,
            skin,
            object,
            view,
            center,
            radius,
            head * leaves,
            circle(object.marks.head),
        );
    }
    if let Some((at, direction, ended)) = ball {
        slider_ball(
            painter, skin, object, view, radius, at, direction, ended, held,
        );
    }
}

fn end_images(custom: bool) -> (&'static str, &'static str) {
    if custom {
        ("sliderendcircle", "sliderendcircleoverlay")
    } else {
        ("hitcircle", "hitcircleoverlay")
    }
}

// The snapshot has positions in traversal order on an evenly sampled path.
fn tick_progress(path: &[[f32; 2]], tick: [f32; 2], forward: bool, minimum: f64) -> f64 {
    let last = path.len() - 1;
    let mut best = f32::INFINITY;
    let mut progress = minimum;
    let at = |i: usize| Pos2::from(path[if forward { i } else { last - i }]);
    for i in (minimum * last as f64) as usize..last {
        let start = at(i);
        let line = at(i + 1) - start;
        let delta = Pos2::from(tick) - start;
        let fraction = (delta.dot(line) / line.length_sq().max(f32::EPSILON)).clamp(0., 1.);
        let candidate = (i as f64 + f64::from(fraction)) / last as f64;
        let distance = (delta - line * fraction).length_sq();
        if candidate >= minimum && distance < best {
            best = distance;
            progress = candidate;
            if best < 0.0001 {
                break;
            }
        }
    }
    progress
}

fn tick_look(until: f64, offset: f64, preempt: f64, span: u32, hidden: bool) -> Option<(f32, f32)> {
    let lead = offset * 0.5 + if span == 0 { preempt * 0.66 } else { 200. };
    let age = lead - until;
    if age <= 0. || until <= 0. {
        return None;
    }
    let mut opacity = (age / 150.).min(1.);
    if hidden {
        opacity = opacity.min(until / (lead - 150.).clamp(0.001, 1000.));
    }
    let size = 0.5 + 0.5 * after::out_elastic_half((age / 600.).min(1.) as f32);
    Some((size, opacity as f32))
}

fn end_age(elapsed: f64, preempt: f64, snake: bool, index: u32, span: f64) -> f64 {
    if index == 0 {
        elapsed - if snake { preempt / 3. } else { 0. }
    } else {
        elapsed - preempt - f64::from(index - 1) * span
    }
}
fn arrow_alpha(age: f64, index: u32, span: f64) -> f32 {
    let duration = if index == 0 { 150. } else { span.min(150.) };
    (age / duration.max(0.001)).clamp(0., 1.) as f32
}
fn passed_arrow(ms: f64, span: f64, hit: bool, hidden: bool) -> Option<(f32, f32)> {
    if hidden {
        None
    } else {
        after::arrow(ms, span, hit)
    }
}

fn argon_result(result: u32) -> (&'static str, usize) {
    match result {
        300 => ("GREAT", 8),
        100 => ("OK", 4),
        50 => ("MEH", 3),
        _ => ("MISS", 0),
    }
}

fn judged_colour(skin: &Skin, judged: Option<Judged>) -> Option<Color32> {
    skin.look.flat(Hue::of(judged?.result))
}

fn slider_tick(
    painter: &Painter,
    skin: &Skin,
    object: &Object,
    time: f64,
    pos: Pos2,
    radius: f32,
    tint: Color32,
) {
    let name = skin.frame("sliderscorepoint", time - object.start, "-");
    if !skin.draw(painter, &name, pos, radius / 64.0, tint) {
        painter.circle_stroke(pos, radius * 0.075, Stroke::new(radius * 0.047, tint));
    }
}

fn reverse_arrow(
    painter: &Painter,
    skin: &Skin,
    at: Pos2,
    direction: Vec2,
    radius: f32,
    color: Color32,
    opacity: f32,
) {
    let direction = direction.normalized();
    let light = alpha(WHITE, opacity);
    let turn = direction.angle();
    if !skin.draw_rotated(
        painter,
        "reversearrow",
        at,
        radius / 64.0,
        light,
        turn,
        true,
    ) {
        painter.circle_filled(at, radius * 0.48, alpha(shade(color, 0.25), opacity));
        chevron(painter, at, direction, radius * 0.84, light);
    }
}

/// The ball of a slider and the circle that follows it.
#[allow(clippy::too_many_arguments)]
fn slider_ball(
    painter: &Painter,
    skin: &Skin,
    object: &Object,
    view: &GameplaySnapshot<'_>,
    radius: f32,
    ball: Pos2,
    direction: Vec2,
    ended: f64,
    held: after::Held,
) {
    let time = view.time_ms;
    let color = combo_colour(skin, object, view);
    let graded = combo_gradient(skin, object, view);
    let follow_name = skin.frame("sliderfollowcircle", time - object.start, "-");
    let skinned = skin.has(&follow_name);
    if let Some((size, left)) = held.follow(object, time, skinned) {
        let left = left * after::left(ended, after::SLIDER);
        let light = alpha(WHITE, left);
        if !skin.draw(painter, &follow_name, ball, radius / 64.0 * size, light) {
            radial_disk(
                painter,
                ball,
                radius * 2.4 * size,
                &[
                    (0., alpha(color, 0.1 * left)),
                    (0.94, alpha(color, 0.19 * left)),
                    (0.95, alpha(color, 0.81 * left)),
                    (1., alpha(color, 0.81 * left)),
                ],
            );
        }
    }
    let name = skin.frame("sliderb", (time - object.start).max(0.), "");
    if skin.has(&name) {
        // LegacySliderBall leaves at once.
        if ended > 0. {
            return;
        }
        let ball_scale = radius / 64.0;
        skin.draw(
            painter,
            "sliderb-nd",
            ball,
            ball_scale,
            Color32::from_gray(5),
        );
        let own = skin.look.flat(Hue::Ball);
        let tint = own.unwrap_or(if skin.slider_ball_tint {
            color
        } else {
            skin.slider_ball_colour.unwrap_or(WHITE)
        });
        let paint = if own.is_some() {
            skin.gradient(Hue::Ball, time)
        } else {
            graded.filter(|_| skin.slider_ball_tint)
        };
        skin.draw_painted(
            painter,
            &name,
            ball,
            ball_scale,
            tint,
            direction.angle(),
            true,
            paint,
        );
        skin.draw(painter, "sliderb-spec", ball, ball_scale, WHITE);
        return;
    }
    let left = after::left(ended, after::BALL);
    if left == 0. {
        return;
    }
    radial_disk(
        painter,
        ball,
        radius * 0.862,
        &[
            (0., alpha(shade(color, 0.68), left)),
            (0.80, alpha(color, left)),
            (0.81, alpha(WHITE, left)),
            (1., alpha(WHITE, left)),
        ],
    );
    chevron(painter, ball, direction, radius * 0.75, alpha(WHITE, left));
}

/// A circle or the head of a slider, also once it is judged.
#[allow(clippy::too_many_arguments)]
fn draw_head(
    painter: &Painter,
    skin: &Skin,
    object: &Object,
    view: &GameplaySnapshot<'_>,
    center: Pos2,
    radius: f32,
    head: f32,
    circle: after::Circle,
) {
    let time = view.time_ms;
    let hidden =
        view.mods & mods::HD != 0 && view.config.value("HD", "only_fade_approach_circles") == 0.;
    let traceable = object.start != view.first_hit_ms && view.config.active("TC");
    let judged = judged_colour(skin, object.marks.head);
    let color = judged.unwrap_or_else(|| combo_colour(skin, object, view));
    let graded = match object.marks.head.filter(|_| judged.is_some()) {
        Some(head) => skin.gradient(Hue::of(head.result), 0.),
        None => combo_gradient(skin, object, view),
    };
    // The overlay and the number are white until then.
    let light = judged.unwrap_or(WHITE);
    let arrow_painter = painter;
    let upright = ritsu_contracts::visual_mods::Roll::at(view.config, time).map(|roll| {
        let x = Vec2::angled(-roll.angle);
        let y = vec2(-x.y, x.x);
        painter.transformed(center - x * center.x - y * center.y, x, y)
    });
    let painter = upright.as_ref().unwrap_or(painter);
    // What the judgement stopped.
    let until = object.marks.head.map_or(time, |head| head.at);
    let opacity = if !hidden
        && until > object.start
        && view.config.active("CL")
        && view.config.value("CL", "fade_hit_circle_early") > 0.
    {
        head * masks::classic_fade(until - object.start, view.windows)
    } else {
        head
    };
    if traceable && let Some(flick) = object.flick {
        flick_arrow(arrow_painter, center, flick, radius, opacity, time);
    }
    if traceable || opacity == 0. {
        return;
    }
    let look = circle.look(skin.number_grows);
    let base = if matches!(object.kind, Kind::Slider { .. })
        && skin.has(skin.variant("sliderstartcircle", object.combo_index))
    {
        "sliderstartcircle"
    } else {
        "hitcircle"
    };
    let primary = skin.variant(base, object.combo_index);
    if skin.has(primary) {
        let number = opacity * look.number_opacity;
        let number_radius = radius * look.number_size;
        let (radius, opacity) = (radius * look.size, opacity * look.opacity);
        let tint = alpha(color, opacity);
        if opacity > 0. {
            skin.draw_painted(
                painter,
                primary,
                center,
                radius / 64.0,
                tint,
                0.,
                true,
                graded,
            );
        }
        let overlay = skin.variant(
            if base == "hitcircle" {
                "hitcircleoverlay"
            } else {
                "sliderstartcircleoverlay"
            },
            object.combo_index,
        );
        let draw_overlay = || {
            if opacity > 0. {
                skin.draw(
                    painter,
                    overlay,
                    center,
                    radius / 64.0,
                    alpha(light, opacity),
                );
            }
        };
        if !skin.overlay_above_number {
            draw_overlay();
        }
        if object.flick.is_none()
            && view.settings.numbers
            && number > 0.
            && !skin.digits(
                painter,
                object.number,
                center,
                number_radius / 64.0 * 0.8,
                number,
            )
        {
            text(
                painter,
                center,
                Align2::CENTER_CENTER,
                object.number,
                number_radius * 0.84,
                alpha(light, number),
            );
        }
        if skin.overlay_above_number {
            draw_overlay();
        }
        let light = after::flash_colour(color);
        skin_flash(
            painter,
            skin,
            primary,
            center,
            radius,
            light,
            opacity * circle.kiai,
        );
    } else {
        let numbered =
            object.flick.is_none() && view.settings.numbers && skin.look.shows(Piece::Numbers);
        let number = numbered.then_some(object.number);
        if circle.judged.is_some_and(|judged| judged.result > 0) {
            circle.burst(painter, center, radius, color, opacity, number);
            return;
        }
        let opacity = opacity * look.opacity;
        if opacity == 0. {
            return;
        }
        hit_circle(painter, center, radius, color, opacity, None);
        if let Some((gradient, turn)) = graded {
            painter.graded_ring(center, radius * 0.56, radius * 0.862, |at| {
                gradient.color(at / 0.862, turn).gamma_multiply(opacity)
            });
        }
        after::flash_disk(painter, center, radius, color, opacity * circle.kiai);
        if let Some(number) = number {
            circle_number(painter, center, radius, number, opacity);
        }
    }
    if let Some(flick) = object.flick {
        flick_arrow(arrow_painter, center, flick, radius, opacity, time);
    }
}

/// The image of a circle again, as a light over it.
fn skin_flash(
    painter: &Painter,
    skin: &Skin,
    name: &str,
    center: Pos2,
    radius: f32,
    color: Color32,
    amount: f32,
) {
    if amount > 0. {
        let [r, g, b, _] = alpha(color, amount).to_array();
        let light = Color32::from_rgb_additive(r, g, b);
        skin.draw(painter, name, center, radius / 64., light);
    }
}

fn flick_arrow(
    painter: &Painter,
    center: Pos2,
    flick: ritsu_contracts::visual_mods::Flick,
    radius: f32,
    opacity: f32,
    time: f64,
) {
    let direction = vec2(flick.direction[0], flick.direction[1]);
    let side = vec2(-direction.y, direction.x);
    let shake = flick.rejected_at.map_or(0., |stamp| {
        let t = ((time - stamp) / 180.).clamp(0., 1.) as f32;
        (TAU * 3. * t).sin() * (1. - t) * radius * 0.18
    });
    let center = center + side * shake;
    let tip = center + direction * radius * 0.48;
    let shoulder = center + direction * radius * 0.08;
    for (width, colour) in [
        (0.245, Color32::BLACK),
        (0.14, Color32::from_rgb(0, 255, 255)),
    ] {
        let stroke = Stroke::new(width * radius, alpha(colour, opacity));
        painter.line_segment([center - direction * radius * 0.49, tip], stroke);
        painter.add(egui::Shape::line(
            vec![
                shoulder + side * radius * 0.36,
                tip,
                shoulder - side * radius * 0.36,
            ],
            stroke,
        ));
    }
}

fn end_pos(object: &Object) -> [f32; 2] {
    if let Kind::Slider { path, repeats, .. } = &object.kind
        && !repeats.is_multiple_of(2)
        && let Some(&end) = path.last()
    {
        return end;
    }
    object.pos
}

fn follow_points(
    painter: &Painter,
    skin: &Skin,
    field: Rect,
    start: &Object,
    end: &Object,
    time: f64,
    preempt: f64,
) {
    if start.combo_index != end.combo_index
        || end.number != start.number + 1
        || matches!(start.kind, Kind::Spinner)
        || matches!(end.kind, Kind::Spinner)
    {
        return;
    }
    let scale = field.width() / 512.0;
    let from = end_pos(start);
    let from = point(field, from[0], from[1]);
    let to = point(field, end.pos[0], end.pos[1]);
    let vector = to - from;
    let distance = vector.length() / scale;
    if distance <= 80.0 {
        return;
    }
    let direction = vector.normalized();
    let mut step = 48.0;
    while step < distance - 32.0 {
        let fraction = step / distance;
        let fade_end = start.end + fraction as f64 * (end.start - start.end);
        let fade_start = fade_end - 800.0 * (preempt / 450.0).min(1.0);
        let intro = ((time - fade_start) / 400.0).clamp(0., 1.) as f32;
        let outro = (1.0 - ((time - fade_end) / 400.0).clamp(0., 1.)) as f32;
        let opacity = intro * outro;
        if opacity > 0.0 {
            let center = from + vector * (fraction - (1.0 - intro) * 0.1);
            let name = skin.frame("followpoint", time - fade_start, "-");
            if skin.draw_rotated(
                painter,
                &name,
                center,
                scale * 0.40,
                alpha(WHITE, opacity),
                direction.angle(),
                true,
            ) {
                step += 32.0;
                continue;
            }
            chevron(
                painter,
                center - direction * 3.0 * scale,
                direction,
                7.0 * scale,
                alpha(CURSOR_DARK, opacity),
            );
            chevron(
                painter,
                center,
                direction,
                7.0 * scale,
                alpha(CURSOR, opacity),
            );
        }
        step += 32.0;
    }
}

fn arc_between(painter: &Painter, center: Pos2, radius: f32, start: f32, end: f32, stroke: Stroke) {
    let count = ((end - start).abs() * 22.0).ceil().max(2.0) as usize;
    let points = (0..=count)
        .map(|i| center + Vec2::angled(start + (end - start) * i as f32 / count as f32) * radius)
        .collect();
    painter.add(egui::Shape::line(points, stroke));
}

fn spinner(
    painter: &Painter,
    skin: &Skin,
    field: Rect,
    object: &Object,
    view: &GameplaySnapshot<'_>,
) {
    let elapsed = view.time_ms - visibility::appearance_reference(view, object) + view.preempt_ms;
    let opacity = (elapsed / fade_time(view.preempt_ms)).clamp(0., 1.) as f32;
    if opacity == 0.0 {
        return;
    }
    let center = field.center();
    let scale = field.width() / 512.0;
    let radius = field.height() * 0.49 * skin.look.size(Size::Spinner);
    let progress = if view.time_ms >= object.start {
        view.spinner_progress.clamp(0., 1.)
    } else {
        0.0
    };
    let complete = progress >= 1.;
    let theme = if complete { CYAN } else { CURSOR };
    if [
        "spinner-circle",
        "spinner-top",
        "spinner-background",
        "spinner-bottom",
        "spinner-middle",
        "spinner-middle2",
    ]
    .iter()
    .any(|name| skin.has(name))
    {
        let unit = scale * 0.625 * skin.look.size(Size::Spinner);
        let tint = alpha(WHITE, opacity);
        let rotation = if view.time_ms >= object.start {
            view.spinner_angle
        } else {
            0.
        };
        if skin.has("spinner-top") && !skin.has("spinner-background") {
            let unit = unit * (1. - 0.2 * (1. - progress).powi(2));
            let top = if skin.has("spinner-middle2") {
                rotation * 0.5
            } else {
                rotation
            };
            skin.draw(
                painter,
                "spinner-glow",
                center,
                unit,
                alpha(WHITE, opacity * progress),
            );
            for (name, angle) in [
                ("spinner-bottom", top / 3.),
                ("spinner-top", top),
                ("spinner-middle2", rotation),
                ("spinner-middle", 0.),
            ] {
                skin.draw_rotated(painter, name, center, unit, tint, angle, true);
            }
        } else {
            let own = skin.look.flat(Hue::Spinner);
            skin.draw_painted(
                painter,
                "spinner-background",
                center,
                unit,
                own.map_or(tint, |own| alpha(own, opacity)),
                0.,
                true,
                skin.gradient(Hue::Spinner, view.time_ms)
                    .filter(|_| opacity > 0.),
            );
            skin.draw_rotated(
                painter,
                "spinner-circle",
                center,
                unit,
                tint,
                rotation,
                true,
            );
            let origin = center - vec2(320., 248.) * scale;
            let clip = Rect::from_min_max(
                origin + vec2(0., (1. - progress) * 692. * unit),
                origin + vec2(640., 480.) * scale,
            );
            skin.draw_rotated(
                &painter.with_clip_rect(clip),
                "spinner-metre",
                origin,
                unit,
                tint,
                0.,
                false,
            );
        }
        let timer = ((object.end - view.time_ms) / (object.end - object.start).max(1.))
            .clamp(0., 1.) as f32;
        if view.mods & mods::HD == 0 {
            skin.draw(
                painter,
                "spinner-approachcircle",
                center,
                unit * (0.1 + 1.76 * timer),
                tint,
            );
        }
        if complete {
            skin.draw(
                painter,
                "spinner-clear",
                center - vec2(0., 104.) * scale,
                unit,
                tint,
            );
        } else if progress < 0.25 {
            skin.draw(
                painter,
                "spinner-spin",
                center + vec2(0., 116.) * scale,
                unit,
                tint,
            );
        }
        if view.time_ms >= object.start
            && skin.draw_rotated(
                painter,
                "spinner-rpm",
                center + vec2(-87., 197.) * scale,
                unit,
                tint,
                0.,
                false,
            )
        {
            skin.draw_number(
                painter,
                &format!("{:.0}", view.spinner_rpm),
                &skin.score_prefix,
                skin.score_overlap,
                center + vec2(80., 200.) * scale,
                unit * 0.9,
                opacity,
                Align2::RIGHT_TOP,
            );
        }
        return;
    }
    radial_disk(
        painter,
        center,
        radius * 1.07,
        &[
            (0., Color32::TRANSPARENT),
            (0.68, Color32::TRANSPARENT),
            (0.88, alpha(theme, 0.1 * opacity)),
            (0.94, alpha(theme, 0.23 * opacity)),
            (1., Color32::TRANSPARENT),
        ],
    );
    for offset in [0., TAU * 0.5] {
        arc_between(
            painter,
            center,
            radius,
            offset + 0.50,
            offset + TAU * 0.5 - 0.50,
            Stroke::new(1.8 * scale, alpha(theme, opacity * 0.8)),
        );
        arc_between(
            painter,
            center,
            radius * 0.96,
            offset - 0.46,
            offset + 0.46,
            Stroke::new(8.0 * scale, alpha(WHITE, opacity * 0.18)),
        );
        if progress > 0. {
            arc_between(
                painter,
                center,
                radius * 0.96,
                offset - 0.46 * progress,
                offset + 0.46 * progress,
                Stroke::new(8.0 * scale, alpha(CYAN, opacity)),
            );
        }
    }
    for i in 0..60 {
        let angle = TAU * i as f32 / 60.0;
        let vector = Vec2::angled(angle);
        let len = if i % 5 == 0 { 12.0 } else { 5.0 };
        painter.line_segment(
            [
                center + vector * (radius * 0.88 - len * scale),
                center + vector * radius * 0.88,
            ],
            Stroke::new(scale, alpha(theme, opacity * 0.48)),
        );
    }
    let time_left =
        ((object.end - view.time_ms) / (object.end - object.start).max(1.)).clamp(0., 1.) as f32;
    arc(
        painter,
        center,
        radius * 0.82,
        time_left,
        Stroke::new(scale * 1.4, alpha(WHITE, opacity * 0.34)),
    );
    let center_size = if view.pressed { 20.0 } else { 40.0 } * scale;
    painter.circle_stroke(
        center,
        center_size,
        Stroke::new(2.0 * scale, alpha(theme, opacity)),
    );
    painter.circle_filled(center, center_size * 0.75, alpha(theme, opacity * 0.12));
    text(
        painter,
        center,
        Align2::CENTER_CENTER,
        if complete { "CLEAR" } else { "SPIN" },
        14.0 * scale,
        alpha(WHITE, opacity),
    );
}

fn judgement(painter: &Painter, skin: &Skin, center: Pos2, radius: f32, result: u32, elapsed: f64) {
    let base = match result {
        300 => "hit300",
        100 => "hit100",
        50 => "hit50",
        _ => "hit0",
    };
    let name = skin.frame(base, elapsed, "-");
    if skin.has(&name) {
        let still = skin.animated(base);
        let seed = center.x + center.y;
        if let Some(look) = after::judgement(elapsed, result > 0, still, !skin.number_grows, seed) {
            let unit = radius / 64.;
            skin.draw_rotated(
                painter,
                &name,
                center + vec2(0., look.drop * unit),
                unit * look.size,
                alpha(WHITE, look.opacity),
                look.turn,
                true,
            );
        }
        return;
    }
    if !(0.0..800.0).contains(&elapsed) {
        return;
    }
    let t = (elapsed / 800.0) as f32;
    let color = match result {
        300 => Color32::from_rgb(102, 204, 255),
        100 => Color32::from_rgb(136, 179, 0),
        50 => Color32::from_rgb(255, 204, 34),
        _ => Color32::from_rgb(237, 17, 33),
    };
    let color = skin.look.flat(Hue::of(result)).unwrap_or(color);
    let (word, count) = argon_result(result);
    let fade = 1. - t;
    let out = |duration: f32| 1. - (1. - (elapsed as f32 / duration).min(1.)).powi(5);
    let unit = radius / 64.;
    let additive = |strength: f32| {
        let [r, g, b, _] = alpha(color, strength).to_array();
        Color32::from_rgb_additive(r, g, b)
    };
    let travel = match result {
        300 => 52.,
        100 => 31.2,
        _ => 15.6,
    } * unit;
    // Keep the scatter stable across frames and replay seeks.
    let mut seed = center.x.to_bits() ^ center.y.to_bits().rotate_left(11);
    let mut sample = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed as f32 / u32::MAX as f32
    };
    for i in 0..count {
        let angle = TAU * sample();
        let distance = travel * (0.5 + 0.5 * sample()) * (0.3 + 0.7 * out(600.));
        painter.circle_stroke(
            center + Vec2::angled(angle) * distance,
            if i < 4 { 2.5 * unit } else { 5. * unit },
            Stroke::new(4. * unit, additive(fade * (1. - out(1000.)))),
        );
    }
    let (at, turn, size, opacity) = if result == 0 {
        let fall = t.powi(5);
        (
            center + vec2(0., 100. * unit * fall),
            40_f32.to_radians() * fall,
            1.6 - 0.6 * (elapsed as f32 / 100.).min(1.).powi(2),
            fade,
        )
    } else {
        (center, 0., 1. + 0.2 * out(1800.), fade * out(300.))
    };
    let label = ritsu_framework::ui::Label::new(20. * unit * size, additive(opacity)).bold();
    ritsu_framework::ui::turned(painter, at, turn, |p| {
        let columns = label.columns(p.ctx(), word);
        let gap = 5. * unit * size;
        let left = at.x - (columns[word.len()] + gap * (word.len() - 1) as f32) * 0.5;
        for (i, x) in columns.into_iter().take(word.len()).enumerate() {
            label.at(
                p,
                Pos2::new(left + x + i as f32 * gap, at.y),
                Align2::LEFT_CENTER,
                &word[i..i + 1],
            );
        }
    });
}

mod hud;
use hud::hud;
pub(crate) use hud::legacy_scale;

#[test]
fn click_argon_combo_order() {
    assert_eq!(
        PALETTE[1..5],
        [
            Color32::from_rgb(0, 241, 53),
            Color32::from_rgb(0, 82, 241),
            Color32::from_rgb(241, 0, 0),
            Color32::from_rgb(232, 235, 0)
        ]
    );
}

#[test]
fn click_slider_end_uses_a_matched_pair() {
    assert_eq!(end_images(false), ("hitcircle", "hitcircleoverlay"));
    assert_eq!(
        end_images(true),
        ("sliderendcircle", "sliderendcircleoverlay")
    );
}

#[test]
fn click_tick_has_its_own_clock() {
    assert!(tick_look(950., 500., 1000., 0, false).is_none());
    let (size, opacity) = tick_look(835., 500., 1000., 0, false).unwrap();
    assert!((opacity - 0.5).abs() < 0.001 && size > 0.5);
    assert!(tick_look(451., 500., 1000., 1, false).is_none());
    assert_eq!(tick_look(150., 500., 1000., 1, true).unwrap().1, 0.5);
    assert_eq!(tick_look(500., 2000., 1000., 0, true).unwrap().1, 0.5);
}

#[test]
fn click_arrow_waits_for_snaking_and_stops_on_hidden() {
    assert_eq!(arrow_alpha(end_age(299., 900., true, 0, 500.), 0, 500.), 0.);
    assert_eq!(
        arrow_alpha(end_age(375., 900., true, 0, 500.), 0, 500.),
        0.5
    );
    assert_eq!(
        arrow_alpha(end_age(950., 900., true, 1, 100.), 1, 100.),
        0.5
    );
    assert!(passed_arrow(10., 500., true, true).is_none());
    assert!(passed_arrow(10., 500., true, false).is_some());
}

#[test]
fn click_tick_progress_follows_path_order() {
    let path = [[0., 0.], [50., 0.], [50., 50.], [50., 0.], [100., 0.]];
    assert_eq!(tick_progress(&path, [50., 0.], true, 0.5), 0.75);
    assert_eq!(tick_progress(&path, [75., 0.], false, 0.), 0.125);
}

#[test]
fn click_argon_words_and_particle_counts() {
    assert_eq!(argon_result(300), ("GREAT", 8));
    assert_eq!(argon_result(100), ("OK", 4));
    assert_eq!(argon_result(50), ("MEH", 3));
    assert_eq!(argon_result(0), ("MISS", 0));
}
