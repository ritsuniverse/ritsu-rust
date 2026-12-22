// Argon visual references: osu.Game.Rulesets.Osu/Skinning/Argon and
// osu.Game/Skinning/ArgonSkin.cs (ppy Pty Ltd, MIT).
use crate::{duration, skin::Skin, theme::*};
use egui::{Align2, Color32, Context, FontId, Mesh, Painter, Pos2, Rect, Stroke, Vec2, vec2};
use ritsu_contracts::{Kind, Object, Screen, View};
use std::collections::VecDeque;
use std::f32::consts::TAU;

const WHITE: Color32 = Color32::WHITE;
const CURSOR: Color32 = Color32::from_rgb(252, 97, 143);
const CURSOR_DARK: Color32 = Color32::from_rgb(187, 26, 65);
const PALETTE: [Color32; 6] = [
    Color32::from_rgb(0, 241, 53),
    Color32::from_rgb(0, 82, 241),
    Color32::from_rgb(241, 0, 0),
    Color32::from_rgb(232, 235, 0),
    Color32::from_rgb(92, 0, 241),
    Color32::from_rgb(241, 116, 0),
];

#[derive(Default)]
pub struct Gameplay {
    pub(super) background: crate::background::Background,
    pub(super) skin: Skin,
    trail: VecDeque<(f64, [f32; 2])>,
    last_time: Option<f64>,
    previous_first: Option<Object>,
    previous_note: Option<Object>,
    cursor_expansion: f32,
}

impl Gameplay {
    pub fn reset(&mut self) {
        self.trail.clear();
        self.last_time = None;
        self.previous_first = None;
        self.previous_note = None;
        self.cursor_expansion = 1.0;
    }

    pub fn draw(&mut self, ctx: &Context, view: &View<'_>) {
        if self.last_time.is_some_and(|last| view.time_ms < last) {
            self.reset();
        }

        self.skin.prepare(ctx);
        let screen = ctx.screen_rect();
        let painter = ctx.layer_painter(egui::LayerId::background());
        let field = field(screen);
        let scale = field.width() / 512.0;
        let radius = view.radius * scale;
        // The swapchain clears to black. Avoid a second full-screen layer under opaque maps.
        let brightness = ((1.0 - view.settings.dim.clamp(0., 1.)) * 255.).round() as u8;
        if !self.background.opaque {
            painter.rect_filled(screen, 0, Color32::from_rgb(5, 5, 9));
        }
        if (brightness > 0 || !self.background.opaque)
            && let Some(bg) = self.background.texture(ctx)
        {
            let size = bg.size_vec2();
            let factor = (screen.width() / size.x).max(screen.height() / size.y);
            painter.image(
                bg.id(),
                Rect::from_center_size(screen.center(), size * factor),
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                Color32::from_gray(brightness),
            );
        }

        // Follow points are behind objects (including the connection to the last
        // judged object, retained only for the lifetime of those points).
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
            if let Some(previous) = &self.previous_note {
                follow_points(
                    &painter,
                    &self.skin,
                    field,
                    previous,
                    first,
                    view.time_ms,
                    view.preempt_ms,
                );
            }
        }
        for pair in view.objects.windows(2) {
            follow_points(
                &painter,
                &self.skin,
                field,
                &pair[0],
                &pair[1],
                view.time_ms,
                view.preempt_ms,
            );
        }
        for object in view.objects.iter().rev() {
            if matches!(object.kind, Kind::Spinner) {
                spinner(&painter, &self.skin, field, object, view);
            }
        }
        for object in view.objects.iter().rev() {
            if !matches!(object.kind, Kind::Spinner) {
                draw_object(&painter, &self.skin, field, object, view, radius);
            }
        }
        // Approach circles are proxied above all hit objects in the C# client.
        for object in view.objects.iter().rev() {
            if !matches!(object.kind, Kind::Spinner) && object.start > view.time_ms {
                let elapsed = view.time_ms - object.start + view.preempt_ms;
                let opacity = (elapsed
                    / (2.0 * fade_time(view.preempt_ms))
                        .min(view.preempt_ms)
                        .max(1.0))
                .clamp(0.0, 1.0) as f32
                    * 0.9;
                let approach =
                    ((object.start - view.time_ms) / view.preempt_ms.max(1.0)).clamp(0., 1.) as f32;
                let center = point(field, object.pos[0], object.pos[1]);
                let colour = alpha(combo_colour(&self.skin, object), opacity);
                let name = self.skin.variant("approachcircle", object.combo_index);
                if !self.skin.draw(
                    &painter,
                    name,
                    center,
                    radius / 64.0 * (1.0 + 3.0 * approach),
                    colour,
                ) {
                    painter.circle_stroke(
                        center,
                        radius * (1.0 + 3.0 * approach),
                        Stroke::new(radius * 0.055, colour),
                    );
                }
            }
        }

        for &(position, result, when) in view.hits {
            judgement(
                &painter,
                &self.skin,
                point(field, position[0], position[1]),
                radius,
                scale,
                result,
                view.time_ms - when,
            );
        }
        hud(&painter, &self.skin, screen, field, view);

        if view.screen == Screen::Playing {
            ctx.set_cursor_icon(egui::CursorIcon::None);
            self.draw_cursor(&painter, field, view);
        }
        self.last_time = Some(view.time_ms);
    }

    fn draw_cursor(&mut self, painter: &Painter, field: Rect, view: &View<'_>) {
        let scale = field.width() / 512.0 * view.settings.cursor_scale;
        let cursor_scale = scale / 1.6;
        let rotation = if self.skin.cursor_rotate {
            (view.time_ms as f32 / 10_000.0) * TAU
        } else {
            0.0
        };
        let center = point(field, view.cursor[0], view.cursor[1]);
        // Sampling interpolated positions keeps the short trail continuous when the
        // frame rate is lower than the mouse report rate. Map time makes pause and
        // replay deterministic.
        if view.settings.trail {
            let legacy_trail = self.skin.has("cursortrail");
            let disjoint = legacy_trail && !self.skin.has("cursormiddle");
            let fade_duration = if disjoint {
                150.0
            } else if legacy_trail {
                500.0
            } else {
                130.0
            };
            while self
                .trail
                .front()
                .is_some_and(|(t, _)| view.time_ms - *t > fade_duration)
            {
                self.trail.pop_front();
            }
            if disjoint {
                if self
                    .trail
                    .back()
                    .is_none_or(|(last, _)| view.time_ms - *last >= 1000.0 / 60.0)
                {
                    self.trail.push_back((view.time_ms, view.cursor));
                }
            } else if let Some(&(last_time, last)) = self.trail.back() {
                let from = point(field, last[0], last[1]);
                let delta = center - from;
                let interval = if legacy_trail {
                    self.skin
                        .sprite_size("cursortrail")
                        .map_or(2.4 * scale, |size| {
                            size.x * cursor_scale / 2.5 / view.settings.cursor_scale.max(1.0)
                        })
                } else {
                    2.4 * scale
                };
                let steps = (delta.length() / interval.max(0.5)).ceil().clamp(0.0, 64.0) as usize;
                if steps > 0 {
                    for step in 1..=steps {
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
                } else if !legacy_trail && view.time_ms - last_time > 8.0 {
                    self.trail.push_back((view.time_ms, view.cursor));
                }
            } else {
                self.trail.push_back((view.time_ms, view.cursor));
            }

            while self.trail.len() > 200 {
                self.trail.pop_front();
            }
            for &(stamp, xy) in &self.trail {
                let opacity = (1.0 - ((view.time_ms - stamp) / fade_duration) as f32).clamp(0., 1.);
                let opacity = if legacy_trail {
                    opacity
                } else {
                    opacity.powi(4)
                };
                let xy = point(field, xy[0], xy[1]);
                if legacy_trail && !disjoint && xy.distance(center) < cursor_scale {
                    continue;
                }
                if self.skin.draw_rotated(
                    painter,
                    "cursortrail",
                    xy,
                    cursor_scale,
                    alpha(WHITE, if disjoint { opacity } else { opacity * 0.8 }),
                    if self.skin.cursor_trail_rotate {
                        rotation
                    } else {
                        0.0
                    },
                    !disjoint || self.skin.cursor_centre,
                ) {
                    continue;
                }
                radial_disk(
                    painter,
                    xy,
                    7.5 * scale,
                    &[
                        (0.0, alpha(CURSOR, opacity * 0.35)),
                        (0.35, alpha(CURSOR, opacity * 0.20)),
                        (1.0, Color32::TRANSPARENT),
                    ],
                );
            }
        } else {
            self.trail.clear();
        }
        let target = if view.pressed && self.skin.cursor_expand {
            1.3
        } else {
            1.0
        };
        let elapsed = self
            .last_time
            .map_or(100.0, |previous| (view.time_ms - previous).max(0.0));
        if self.cursor_expansion == 0.0 {
            self.cursor_expansion = 1.0;
        }
        let step = (elapsed / 100.0).clamp(0.0, 1.0) as f32;
        self.cursor_expansion += (target - self.cursor_expansion) * (1.0 - (1.0 - step).powi(2));
        if self.skin.draw_rotated(
            painter,
            "cursor",
            center,
            cursor_scale * self.cursor_expansion,
            WHITE,
            rotation,
            self.skin.cursor_centre,
        ) {
            self.skin.draw_rotated(
                painter,
                "cursormiddle",
                center,
                cursor_scale,
                WHITE,
                0.0,
                self.skin.cursor_centre,
            );
            return;
        }
        let radius = 12.0 * scale * if view.pressed { 1.14 } else { 1.0 };
        radial_disk(
            painter,
            center,
            radius,
            &[
                (0., alpha(CURSOR_DARK, 0.30)),
                (0.74, alpha(CURSOR_DARK, 0.34)),
                (0.76, CURSOR_DARK),
                (0.96, CURSOR),
                (1.0, WHITE),
            ],
        );
        painter.circle_stroke(
            center,
            radius * 0.98,
            Stroke::new(scale * 0.8, alpha(WHITE, 0.8)),
        );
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

fn combo_colour(skin: &Skin, object: &Object) -> Color32 {
    let palette = if skin.combos.is_empty() {
        &PALETTE[..]
    } else {
        skin.combos.as_slice()
    };
    palette[object.combo_index % palette.len()]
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
    let sides = (radius * 1.4) as usize;
    let sides = sides.clamp(24, 96) as u32;
    let mut mesh = Mesh::default();
    let antialias = [(1.0 + 0.7 / radius, Color32::TRANSPARENT)];
    let fringe = if stops.last().is_some_and(|(_, color)| color.a() > 0) {
        &antialias[..]
    } else {
        &[]
    };
    for &(fraction, colour) in stops.iter().chain(fringe) {
        for i in 0..sides {
            let angle = TAU * i as f32 / sides as f32;
            mesh.colored_vertex(center + Vec2::angled(angle) * radius * fraction, colour);
        }
    }
    for ring in 0..((stops.len() + fringe.len()).saturating_sub(1) as u32) {
        let base = ring * sides;
        for i in 0..sides {
            let next = (i + 1) % sides;
            mesh.add_triangle(base + i, base + next, base + sides + next);
            mesh.add_triangle(base + i, base + sides + next, base + sides + i);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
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
    let pale = shade(colour, 0.61);
    let dark = shade(colour, 0.20);
    radial_disk(
        painter,
        center,
        radius,
        &[
            (0.0, alpha(dark, opacity)),
            (0.38, alpha(dark, opacity)),
            (0.55, alpha(pale, opacity)),
            (0.56, alpha(shade(colour, 0.5), opacity)),
            (0.73, alpha(colour, opacity)),
            (0.862, alpha(colour, opacity)),
            (0.863, alpha(dark, opacity)),
            (0.931, alpha(dark, opacity)),
            (0.932, alpha(WHITE, opacity)),
            (1., alpha(WHITE, opacity)),
        ],
    );
    let Some(number) = number else { return };
    text(
        painter,
        center - vec2(0., radius * 0.035),
        Align2::CENTER_CENTER,
        number,
        radius * 0.84,
        alpha(WHITE, opacity),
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

fn slider_track(
    painter: &Painter,
    skin: &Skin,
    points: &[Pos2],
    radius: f32,
    colour: Color32,
    opacity: f32,
) {
    // On Argon the border is the combo colour and the interior a very dark shade
    // of that colour. Draw both round-cap layers before the score points.
    let end = points[points.len() - 1];
    let track_radius = if skin.active {
        radius * 59.0 / 64.0
    } else {
        radius * 0.862
    };
    let (border, body) = if skin.active {
        (
            skin.slider_border.unwrap_or(WHITE),
            skin.slider_track.unwrap_or(colour),
        )
    } else {
        (colour, shade(colour, 0.20))
    };
    let body_radius = if skin.active {
        radius * (1.0 - 0.1875)
    } else {
        track_radius - radius * 0.172
    };
    // Each cross section runs from the centre to both edges. A border underneath
    // the whole fill would shine through a dark skin while the slider fades in.
    let inner = if skin.active {
        shade(body, 0.9)
    } else {
        shade(body, 1.24)
    };
    let edge = if skin.active { shade(body, 0.7) } else { body };
    let aa = 0.65_f32.min((track_radius - body_radius) * 0.4);
    let stops = [
        (0., alpha(inner, opacity)),
        (body_radius * 0.81, alpha(inner, opacity)),
        (body_radius - aa, alpha(edge, opacity)),
        (body_radius + aa, alpha(border, opacity)),
        (track_radius - aa, alpha(border, opacity)),
        (track_radius + aa, alpha(Color32::BLACK, opacity * 0.25)),
        (radius, Color32::TRANSPARENT),
    ];
    let mut mesh = Mesh::default();
    let mut section = |point: Pos2, axis: Vec2, connect: bool| {
        let first = mesh.vertices.len() as u32;
        for (i, (r, c)) in stops.iter().enumerate() {
            mesh.colored_vertex(point + axis * *r, *c);
            if connect && i > 0 {
                let b = first + i as u32;
                let a = b - stops.len() as u32;
                mesh.add_triangle(a - 1, a, b);
                mesh.add_triangle(a - 1, b, b - 1);
            }
        }
    };
    let normal = |v: Vec2| vec2(-v.y, v.x).normalized();
    for sign in [-1., 1.] {
        for (i, &p) in points.iter().enumerate() {
            let a = normal(p - points[i.saturating_sub(1)]);
            let b = normal(points[(i + 1).min(points.len() - 1)] - p);
            let axis = (a + b).normalized();
            section(
                p,
                axis * sign / axis.dot(a).max(axis.dot(b)).max(0.75),
                i > 0,
            );
        }
    }
    let sides = (radius * 0.5).clamp(12., 48.) as usize;
    for (p, dir) in [
        (points[0], points[0] - points[1]),
        (end, end - points[points.len() - 2]),
    ] {
        for i in 0..=sides {
            let angle = dir.angle() + TAU * (i as f32 / sides as f32 - 0.5) * 0.5;
            section(p, Vec2::angled(angle), i != 0);
        }
    }
    painter.add(mesh);
}

fn draw_object(
    painter: &Painter,
    skin: &Skin,
    field: Rect,
    object: &Object,
    view: &View<'_>,
    radius: f32,
) {
    let time = view.time_ms;
    let elapsed = time - object.start + view.preempt_ms;
    let opacity = (elapsed / fade_time(view.preempt_ms)).clamp(0., 1.) as f32;
    if opacity == 0.0 {
        return;
    }
    let color = combo_colour(skin, object);
    let center = point(field, object.pos[0], object.pos[1]);

    if let Kind::Slider {
        path,
        repeats,
        tick_positions,
    } = &object.kind
    {
        let mut points: Vec<_> = path
            .iter()
            .map(|pos| point(field, pos[0], pos[1]))
            .collect();
        if points.len() >= 2 {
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
            let ball = points[left].lerp(points[right], index.fract() as f32);
            let direction = (points[right.max(1)] - points[left.min(last - 1)]).normalized()
                * if forward { 1.0 } else { -1.0 };

            let reveal = if view.settings.snake_in {
                (3. * elapsed / view.preempt_ms.max(1.)).clamp(0., 1.)
            } else {
                1.
            };
            let retract = view.settings.snake_out && span + 1 >= *repeats && time >= object.start;
            if reveal < 1. || (retract && !forward) {
                let at = if reveal < 1. {
                    reveal * last as f64
                } else {
                    index
                };
                let i = at.floor() as usize;
                let tip = points[i].lerp(points[(i + 1).min(last)], at.fract() as f32);
                points.truncate(i + 1);
                points.push(tip);
            } else if retract {
                points.drain(..left);
                points[0] = ball;
            }
            points.dedup();
            if points.len() > 1 {
                slider_track(painter, skin, &points, radius, color, opacity);
            }
            let last = points.len() - 1;
            for tick in tick_positions {
                if reveal < 1. || retract {
                    let pos = point(field, tick[0], tick[1]);
                    if !points.windows(2).any(|line| {
                        let d = line[1] - line[0];
                        let t = ((pos - line[0]).dot(d) / d.length_sq()).clamp(0., 1.);
                        (line[0] + d * t).distance_sq(pos) < 1.
                    }) {
                        continue;
                    }
                }
                let name = skin.frame("sliderscorepoint", time - object.start, "-");
                if skin.draw(
                    painter,
                    &name,
                    point(field, tick[0], tick[1]),
                    radius / 64.0,
                    alpha(color, opacity),
                ) {
                    continue;
                }
                painter.circle_stroke(
                    point(field, tick[0], tick[1]),
                    radius * 0.075,
                    Stroke::new(radius * 0.047, alpha(color, opacity)),
                );
            }

            // Only the endpoint at the upcoming reversal displays a reverse arrow.
            if reveal < 1. || last == 0 { /* The endpoint has not appeared yet. */
            } else if span + 1 < *repeats {
                let (endpoint, direction) = if forward {
                    (points[last], (points[last - 1] - points[last]).normalized())
                } else {
                    (points[0], (points[1] - points[0]).normalized())
                };
                if !skin.draw_rotated(
                    painter,
                    "reversearrow",
                    endpoint,
                    radius / 64.0,
                    alpha(WHITE, opacity),
                    direction.angle(),
                    true,
                ) {
                    painter.circle_filled(
                        endpoint,
                        radius * 0.48,
                        alpha(shade(color, 0.25), opacity),
                    );
                    chevron(
                        painter,
                        endpoint,
                        direction,
                        radius * 0.84,
                        alpha(WHITE, opacity),
                    );
                }
            } else {
                let endpoint = if forward { points[last] } else { points[0] };
                let base = skin.variant("sliderendcircle", object.combo_index);
                if skin.draw(
                    painter,
                    base,
                    endpoint,
                    radius / 64.0,
                    alpha(color, opacity),
                ) {
                    skin.draw(
                        painter,
                        skin.variant("sliderendcircleoverlay", object.combo_index),
                        endpoint,
                        radius / 64.0,
                        alpha(WHITE, opacity),
                    );
                } else {
                    painter.circle_stroke(
                        endpoint,
                        radius * 0.63,
                        Stroke::new(radius * 0.045, alpha(color, opacity * 0.8)),
                    );
                }
            }
            if time >= object.start {
                let follow_name = skin.frame("sliderfollowcircle", time - object.start, "-");
                if view.tracking && !skin.draw(painter, &follow_name, ball, radius / 64.0, WHITE) {
                    radial_disk(
                        painter,
                        ball,
                        radius * 2.4,
                        &[
                            (0., alpha(color, 0.1)),
                            (0.94, alpha(color, 0.19)),
                            (0.95, alpha(color, 0.81)),
                            (1., alpha(color, 0.81)),
                        ],
                    );
                }
                let name = skin.frame("sliderb", (time - object.start).max(0.), "");
                if skin.has(&name) {
                    let ball_scale = radius / 64.0;
                    skin.draw(
                        painter,
                        "sliderb-nd",
                        ball,
                        ball_scale,
                        Color32::from_gray(5),
                    );
                    let tint = if skin.slider_ball_tint {
                        color
                    } else {
                        skin.slider_ball_colour.unwrap_or(WHITE)
                    };
                    skin.draw_rotated(
                        painter,
                        &name,
                        ball,
                        ball_scale,
                        tint,
                        direction.angle(),
                        true,
                    );
                    skin.draw(painter, "sliderb-spec", ball, ball_scale, WHITE);
                    return;
                }
                radial_disk(
                    painter,
                    ball,
                    radius * 0.862,
                    &[
                        (0., shade(color, 0.68)),
                        (0.80, color),
                        (0.81, WHITE),
                        (1., WHITE),
                    ],
                );
                chevron(painter, ball, direction, radius * 0.75, WHITE);
                return;
            }
        }
    }
    let base = if matches!(object.kind, Kind::Slider { .. })
        && skin.has(skin.variant("sliderstartcircle", object.combo_index))
    {
        "sliderstartcircle"
    } else {
        "hitcircle"
    };
    let primary = skin.variant(base, object.combo_index);
    if skin.draw(
        painter,
        primary,
        center,
        radius / 64.0,
        alpha(color, opacity),
    ) {
        let overlay = skin.variant(
            if base == "hitcircle" {
                "hitcircleoverlay"
            } else {
                "sliderstartcircleoverlay"
            },
            object.combo_index,
        );
        if !skin.overlay_above_number {
            skin.draw(
                painter,
                overlay,
                center,
                radius / 64.0,
                alpha(WHITE, opacity),
            );
        }
        if view.settings.numbers
            && !skin.digits(painter, object.number, center, radius / 64.0 * 0.8, opacity)
        {
            text(
                painter,
                center,
                Align2::CENTER_CENTER,
                object.number,
                radius * 0.84,
                alpha(WHITE, opacity),
            );
        }
        if skin.overlay_above_number {
            skin.draw(
                painter,
                overlay,
                center,
                radius / 64.0,
                alpha(WHITE, opacity),
            );
        }
    } else {
        hit_circle(
            painter,
            center,
            radius,
            color,
            opacity,
            view.settings.numbers.then_some(object.number),
        );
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

fn spinner(painter: &Painter, skin: &Skin, field: Rect, object: &Object, view: &View<'_>) {
    let elapsed = view.time_ms - object.start + view.preempt_ms;
    let opacity = (elapsed / fade_time(view.preempt_ms)).clamp(0., 1.) as f32;
    if opacity == 0.0 {
        return;
    }
    let center = field.center();
    let scale = field.width() / 512.0;
    let radius = field.height() * 0.49;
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
        let unit = scale * 0.625;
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
            skin.draw(painter, "spinner-background", center, unit, tint);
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
        skin.draw(
            painter,
            "spinner-approachcircle",
            center,
            unit * (0.1 + 1.76 * timer),
            tint,
        );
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

fn judgement(
    painter: &Painter,
    skin: &Skin,
    center: Pos2,
    radius: f32,
    scale: f32,
    result: u32,
    elapsed: f64,
) {
    if !(0.0..800.0).contains(&elapsed) {
        return;
    }
    let t = (elapsed / 800.0) as f32;
    let name = skin.frame(&format!("hit{result}"), elapsed, "-");
    if skin.draw(
        painter,
        &name,
        center,
        scale * 0.75 * (1.0 + 0.12 * t),
        alpha(WHITE, 1.0 - t),
    ) {
        return;
    }
    let color = match result {
        300 => Color32::from_rgb(102, 204, 255),
        100 => Color32::from_rgb(136, 179, 0),
        50 => Color32::from_rgb(255, 204, 34),
        _ => Color32::from_rgb(237, 17, 33),
    };
    let fade = (1.0 - t).powi(2);
    if result == 0 {
        let size = (1.0 + 0.6 * (1.0 - (elapsed / 100.0).min(1.0) as f32)) * 13.0 * scale;
        let center = center + vec2(0., 50.0 * scale * t.powi(5));
        for sign in [-1., 1.] {
            painter.line_segment(
                [
                    center - vec2(size, size * sign),
                    center + vec2(size, size * sign),
                ],
                Stroke::new(3.0 * scale, alpha(color, fade)),
            );
        }
        return;
    }
    let flash = (1.0 - elapsed as f32 / 170.0).clamp(0., 1.);
    radial_disk(
        painter,
        center,
        radius * (1.15 + t * 0.65),
        &[
            (0., alpha(color, flash * 0.4)),
            (0.45, alpha(color, flash * 0.18)),
            (1., Color32::TRANSPARENT),
        ],
    );
    painter.circle_stroke(
        center,
        radius * (0.8 + 0.2 * (1.0 - t)),
        Stroke::new(2.5 * scale, alpha(color, fade * 0.65)),
    );
    let count = match result {
        300 => 8,
        100 => 4,
        _ => 3,
    };
    let travel = match result {
        300 => 52.0,
        100 => 31.0,
        _ => 16.0,
    } * scale;
    for i in 0..count {
        let angle = TAU * i as f32 / count as f32 + 0.18;
        let distance = travel * (0.3 + 0.7 * (1.0 - (1.0 - t).powi(3)));
        painter.circle_stroke(
            center + Vec2::angled(angle) * distance,
            (2.2 + (i % 2) as f32) * scale,
            Stroke::new(scale * 1.5, alpha(color, fade)),
        );
    }
    if result != 300 {
        text(
            painter,
            center,
            Align2::CENTER_CENTER,
            result,
            15.0 * scale,
            alpha(color, fade),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn counter(
    painter: &Painter,
    skin: &Skin,
    position: Pos2,
    align: Align2,
    label: &str,
    value: &str,
    size: f32,
    color: Color32,
) {
    text(
        painter,
        position + vec2(0., 2.),
        align,
        label,
        size * 0.32,
        alpha(WHITE, 0.69),
    );
    let (prefix, overlap) = if label == "COMBO" {
        (&skin.combo_prefix, skin.combo_overlap)
    } else {
        (&skin.score_prefix, skin.score_overlap)
    };
    if skin.draw_number(
        painter,
        value,
        prefix,
        overlap,
        position + vec2(0., size * 0.43),
        size / 36.0,
        1.0,
        align,
    ) {
        return;
    }
    painter.text(
        position + vec2(0., size * 0.43),
        align,
        value,
        FontId::monospace(size),
        color,
    );
}

// Legacy health assets use the skin's original proportions and a clipped fill.
fn legacy_health_bar(
    painter: &Painter,
    skin: &Skin,
    origin: Pos2,
    ui_scale: f32,
    health: f32,
    time: f64,
) -> Option<f32> {
    let fill_name = skin.frame("scorebar-colour", time, "-");
    let bg_size = skin.sprite_size("scorebar-bg")?;
    let fill_size = skin.sprite_size(&fill_name)?;
    let scale = (270.0 / bg_size.x).min(32.0 / bg_size.y).min(1.0) * ui_scale;
    let new_style = skin.has("scorebar-marker");
    let offset = if new_style {
        vec2(7.5, 7.8)
    } else {
        vec2(3.0, 10.0)
    } * scale;
    let fill_origin = origin + offset;
    skin.draw_rotated(painter, "scorebar-bg", origin, scale, WHITE, 0.0, false);
    let fill_rect = Rect::from_min_size(fill_origin, fill_size * scale);
    let clipped = Rect::from_min_max(
        fill_origin,
        fill_origin + vec2(fill_rect.width() * health, fill_rect.height()),
    );
    skin.draw_rotated(
        &painter.with_clip_rect(clipped.intersect(painter.clip_rect())),
        &fill_name,
        fill_origin,
        scale,
        WHITE,
        0.0,
        false,
    );
    let marker = if new_style {
        "scorebar-marker"
    } else if health < 0.2 && skin.has("scorebar-kidanger2") {
        "scorebar-kidanger2"
    } else if health < 0.5 && skin.has("scorebar-kidanger") {
        "scorebar-kidanger"
    } else {
        "scorebar-ki"
    };
    skin.draw(
        painter,
        marker,
        fill_origin + vec2(fill_rect.width() * health, fill_rect.height() * 0.5),
        scale,
        WHITE,
    );
    Some(bg_size.y * scale)
}

fn hud(painter: &Painter, skin: &Skin, screen: Rect, field: Rect, view: &View<'_>) {
    let stats = view.stats;
    let ui_scale = (screen.width() / 1024.0)
        .min(screen.height() / 768.0)
        .max(0.4);
    timing_bars(painter, screen, view, ui_scale);
    let margin = 20.0 * ui_scale;
    let health = view.health.clamp(0.0, 1.0);
    let hp_origin = screen.left_top() + vec2(margin, 5.0 * ui_scale);
    let hp_height = legacy_health_bar(painter, skin, hp_origin, ui_scale, health, view.time_ms)
        .unwrap_or_else(|| {
            let hp_rect = Rect::from_min_size(hp_origin, vec2(260.0, 5.0) * ui_scale);
            painter.rect_filled(hp_rect, 2, Color32::from_rgb(54, 48, 58));
            painter.rect_filled(
                Rect::from_min_size(
                    hp_rect.min,
                    vec2(hp_rect.width() * health, hp_rect.height()),
                ),
                2,
                if health < 0.2 { RED } else { CURSOR },
            );
            hp_rect.height()
        });
    let score_y = hp_origin.y - screen.top() + hp_height + 3.0 * ui_scale;
    let left = screen.left_top() + vec2(margin, score_y);
    let right = screen.right_top() + vec2(-margin, score_y);
    let lower = screen.left_bottom() + vec2(margin, -88.0 * ui_scale);
    let score_wedge = Rect::from_min_size(
        screen.left_top() + vec2(0., score_y - ui_scale),
        vec2(280.0, 63.0) * ui_scale,
    );
    sheared(
        painter,
        score_wedge.translate(vec2(5., 5.) * ui_scale),
        Color32::from_rgb(34, 30, 39),
        13.0 * ui_scale,
    );
    sheared(
        painter,
        score_wedge,
        Color32::from_rgb(22, 21, 28),
        13.0 * ui_scale,
    );
    counter(
        painter,
        skin,
        left,
        Align2::LEFT_TOP,
        "SCORE",
        &format!("{:08}", stats.score),
        34.0 * ui_scale,
        WHITE,
    );
    counter(
        painter,
        skin,
        right,
        Align2::RIGHT_TOP,
        "ACCURACY",
        &format!("{:.2}%", stats.accuracy()),
        31.0 * ui_scale,
        WHITE,
    );
    let combo_colour = if stats.combo == 0
        && view
            .hits
            .last()
            .is_some_and(|hit| hit.1 == 0 && view.time_ms - hit.2 < 500.0)
    {
        Color32::from_rgb(237, 17, 33)
    } else {
        WHITE
    };
    counter(
        painter,
        skin,
        lower,
        Align2::LEFT_TOP,
        "COMBO",
        &format!("{}x", stats.combo),
        39.0 * ui_scale,
        combo_colour,
    );
    if let Some(map) = view.maps.get(view.selected) {
        let progress = (view.time_ms / map.duration_ms.max(1.0)).clamp(0., 1.) as f32;
        let width = field.width() * 0.94;
        let bar = Rect::from_center_size(
            screen.center_bottom() - vec2(0., 13.0 * ui_scale),
            vec2(width, 5.0 * ui_scale),
        );
        painter.rect_filled(bar, 2, Color32::from_rgb(46, 44, 49));
        painter.rect_filled(
            Rect::from_min_size(bar.min, vec2(width * progress, bar.height())),
            2,
            WHITE,
        );
        text(
            painter,
            bar.left_top() - vec2(0., 4.0 * ui_scale),
            Align2::LEFT_BOTTOM,
            duration(view.time_ms),
            11.0 * ui_scale,
            alpha(WHITE, 0.75),
        );
        text(
            painter,
            bar.right_top() - vec2(0., 4.0 * ui_scale),
            Align2::RIGHT_BOTTOM,
            duration(map.duration_ms),
            11.0 * ui_scale,
            alpha(WHITE, 0.75),
        );
    }
    if view.replay {
        text(
            painter,
            screen.center_top() + vec2(0., margin),
            Align2::CENTER_TOP,
            "WATCHING REPLAY",
            13.0 * ui_scale,
            CURSOR,
        );
    }
}
fn timing_bars(p: &Painter, screen: Rect, view: &View<'_>, scale: f32) {
    let [great, good, limit] = view.windows;
    let half = 100. * scale;
    let units = half / limit as f32;
    for sign in [-1., 1.] {
        let mid = screen.center() + vec2(sign * (screen.width() * 0.5 - 12. * scale), 0.);
        for (ms, color) in [(limit, BLUE), (good, LIME), (great, CYAN)] {
            p.rect_filled(
                Rect::from_center_size(mid, vec2(2.5 * scale, 2. * units * ms as f32)),
                1.,
                alpha(color, 0.82),
            );
        }
        p.circle_filled(mid, 3.8 * scale, WHITE);
        let mut total = 0.;
        let mut weight = 0.;
        for &(time, delta) in view.timing.iter().rev().take(50) {
            let a = (1. - (view.time_ms - time) / 2000.).clamp(0., 1.) as f32;
            let color = if delta.abs() <= great {
                CYAN
            } else if delta.abs() <= good {
                LIME
            } else {
                BLUE
            };
            let y = delta as f32 * units;
            total += a * y;
            weight += a;
            p.rect_filled(
                Rect::from_center_size(mid + vec2(0., y), vec2(14., 4.) * scale),
                1.,
                alpha(color, a),
            );
        }
        if weight > 0. {
            let tip = mid + vec2(-10. * scale * sign, total / weight);
            chevron(p, tip, vec2(sign, 0.), 6. * scale, WHITE);
        }
    }
}
