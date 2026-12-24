use super::{DIFF, GROUP, SET, rating};
use crate::theme::{self, BACKGROUND, PINK, SURFACE, TEXT};
use egui::{Align2, Color32, FontId, Mesh, Painter, Pos2, Rect, Stroke, StrokeKind, Ui, vec2};
use ritsu_contracts::View;

// osu.Game/Graphics/OsuColour.cs, STAR_DIFFICULTY_SPECTRUM
pub(crate) fn star_color(stars: f64) -> Color32 {
    const COLORS: &[(f64, u32)] = &[
        (0.1, 0x4290fb),
        (1.25, 0x4fc0ff),
        (2., 0x4fffd5),
        (2.5, 0x7cff4f),
        (3.3, 0xf6f05c),
        (4.2, 0xff8068),
        (4.9, 0xff4e6f),
        (5.8, 0xc645b8),
        (6.7, 0x6563de),
        (7.7, 0x18158e),
        (9., 0),
    ];
    let stars = (stars * 100.).round() / 100.;
    if stars < 0.1 || !stars.is_finite() {
        return Color32::from_gray(170);
    }
    let color = |hex: u32| Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
    for pair in COLORS.windows(2) {
        let (a, c) = pair[0];
        let (b, d) = pair[1];
        if stars <= b {
            return mix(color(c), color(d), ((stars - a) / (b - a)) as f32);
        }
    }
    Color32::BLACK
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let channel = |x: u8, y: u8| (x as f32 * (1. - t) + y as f32 * t).round() as u8;
    Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}

fn shade(p: &Painter, r: Rect, c: Color32) {
    let mut m = Mesh::default();
    for (point, color) in [
        (r.left_top(), Color32::TRANSPARENT),
        (r.left_bottom(), Color32::TRANSPARENT),
        (r.right_bottom(), c),
        (r.right_top(), c),
    ] {
        m.colored_vertex(point, color);
    }
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(m);
}

fn line(p: &Painter, at: Pos2, text: &str, size: f32, color: Color32) -> f32 {
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.to_owned(),
        FontId::proportional(size),
        color,
    );
    job.wrap.max_width = (p.clip_rect().right() - at.x).max(0.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = p.layout_job(job);
    let w = galley.size().x;
    p.galley(at - vec2(0., galley.size().y * 0.5), galley, color);
    w
}

#[derive(Clone, Copy)]
pub(super) enum Row<'a> {
    Set(usize, &'a [usize]),
    Difficulty(usize),
    /// Name and number of maps.
    Group(&'a str, usize),
}
impl Row<'_> {
    pub fn map_id(self) -> Option<usize> {
        match self {
            Self::Set(id, _) | Self::Difficulty(id) => Some(id),
            _ => None,
        }
    }
    pub fn panel_id(self) -> Option<usize> {
        match self {
            Self::Set(_, ids) => ids.first().copied(),
            _ => self.map_id(),
        }
    }
    pub fn is_set(self) -> bool {
        matches!(self, Self::Set(..))
    }
    pub fn height(self) -> f32 {
        match self {
            Self::Set(..) => SET,
            Self::Group(..) => GROUP,
            Self::Difficulty(_) => DIFF,
        }
    }
    pub fn inset(self, selected: f32, rect: Rect, bounds: Rect, s: f32) -> f32 {
        let d = (rect.center().y - bounds.center().y) / bounds.height().max(1.);
        let offset = match self {
            Self::Set(..) => 125. - 89. * selected,
            Self::Group(..) => 74.,
            Self::Difficulty(_) => 113. - 64. * selected,
        };
        ((offset + 124. * d * d) * s).min(rect.width() * 0.27)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn paint_lazer(
        self,
        ui: &Ui,
        kind: &crate::presentation::lazer::Type,
        view: &View<'_>,
        r: Rect,
        s: f32,
        cover: Option<crate::presentation::lazer::Cover>,
        motion: crate::presentation::lazer::Motion,
        individual: bool,
    ) {
        use crate::presentation::lazer;
        let p = ui.painter();
        match self {
            Self::Set(id, ids) => {
                let stars = ids
                    .iter()
                    .map(|&i| view.maps[i].difficulty.map(|d| d.stars));
                lazer::set_panel(
                    p,
                    kind,
                    r,
                    s,
                    &view.maps[id],
                    stars,
                    cover,
                    motion,
                    individual,
                );
            }
            Self::Difficulty(id) => {
                lazer::difficulty_panel(p, kind, r, s, &view.maps[id], motion);
            }
            Self::Group(name, _) => lazer::group_panel(p, kind, r, s, name, false),
        }
    }
    /// `motion` is absent for headings, which have no state.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_stable(
        self,
        p: &Painter,
        kind: &crate::presentation::lazer::Type,
        view: &View<'_>,
        r: Rect,
        s: f32,
        cover: Option<crate::presentation::lazer::Cover>,
        background: Option<&crate::select_skin::Image>,
        motion: Option<crate::presentation::lazer::Motion>,
    ) {
        use crate::presentation::stable;
        match (self, motion) {
            (Self::Set(id, ids), Some(motion)) => {
                let played = ids.iter().any(|&i| view.maps[i].best > 0);
                let map = &view.maps[id];
                stable::set_panel(p, kind, r, s, map, played, cover, background, motion);
            }
            (Self::Difficulty(id), Some(motion)) => {
                stable::difficulty_panel(p, kind, r, s, &view.maps[id], background, motion, cover);
            }
            (Self::Group(name, maps), _) => {
                stable::group_panel(p, kind, r, s, name, maps, background);
            }
            _ => {}
        }
    }
    pub fn paint(
        self,
        ui: &Ui,
        view: &View<'_>,
        mut r: Rect,
        s: f32,
        hover: f32,
        background: Option<&crate::select_skin::Image>,
    ) {
        r.max.x += 14. * s;
        let p = ui.painter();
        let radius = (13. * s).round() as u8;
        let Some(id) = self.map_id() else {
            if let Self::Group(name, _) = self {
                theme::sheared(p, r, SURFACE, 6. * s);
                line(p, r.left_center() + vec2(15. * s, 0.), name, 15. * s, PINK);
            }
            return;
        };
        let current = id == view.selected;
        let map = &view.maps[id];
        let stars = rating(map);
        let tint = star_color(stars);
        if let Some(image) = background {
            // Keep the entire sprite proportional, including transparent padding.
            // A tall panel must not paint over the preceding difficulty's text.
            let size = image.size * s.min(r.height() / image.size.y);
            let rect = Rect::from_center_size(r.left_center() + vec2(size.x * 0.5, 0.), size);
            let tint = mix(tint, TEXT, if current { 0.7 } else { 0.25 + 0.25 * hover });
            p.image(
                image.texture.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)),
                tint,
            );
        }
        let bright = if stars >= 6.5 {
            Color32::from_rgb(255, 215, 112)
        } else {
            tint
        };
        let at = |x, y| r.min + vec2(x, y) * s;
        let mut clip = p.clip_rect();
        clip.max.x = clip
            .right()
            .min(r.right() - s * (if map.favorite { 56. } else { 33. }));
        let body = p.with_clip_rect(clip);
        match self {
            Self::Set(_, ids) => {
                if background.is_none() {
                    let bg = mix(Color32::from_rgb(18, 20, 30), tint, 0.07 + 0.07 * hover);
                    p.rect_filled(
                        r,
                        radius,
                        bg.gamma_multiply(if current { 0.72 } else { 0.91 }),
                    );
                    shade(
                        p,
                        r,
                        mix(tint, TEXT, 0.06).gamma_multiply(if current {
                            0.47
                        } else {
                            0.24 + hover * 0.2
                        }),
                    );
                }
                let x = if current { 29. } else { 14. };
                if current {
                    theme::text(p, at(12., 30.), Align2::CENTER_CENTER, "›", 19. * s, TEXT);
                }
                line(&body, at(x, 14.), &map.title, 17. * s, Color32::WHITE);
                line(&body, at(x, 31.), &map.artist, 12.5 * s, TEXT);
                let width = crate::status::badge(&body, at(x, 47.), map.catalogue.set_status, s);
                let x = x + width;
                let center = at(x + 6., 47.);
                body.circle_stroke(center, 5.6 * s, Stroke::new(s, TEXT));
                body.circle_filled(center, 3.8 * s, TEXT);
                for (i, &item) in ids.iter().take(24).enumerate() {
                    let pip =
                        Rect::from_min_size(at(x + 15. + i as f32 * 7., 42.), vec2(5.5, 10.) * s);
                    body.rect_filled(pip, 3., star_color(rating(&view.maps[item])));
                }
                if ids.len() > 24 {
                    theme::text(
                        &body,
                        at(x + 186., 47.),
                        Align2::LEFT_CENTER,
                        format!("+{}", ids.len() - 24),
                        11. * s,
                        TEXT,
                    );
                }
            }
            Self::Difficulty(_) => {
                if background.is_none() {
                    p.rect_filled(r, radius, tint);
                    let mut inside = r;
                    inside.min.x += 12. * s;
                    p.rect_filled(inside, radius, mix(BACKGROUND, tint, 0.19 + 0.09 * hover));
                    shade(
                        p,
                        inside,
                        if current {
                            tint.gamma_multiply(0.52)
                        } else {
                            BACKGROUND.gamma_multiply(0.5)
                        },
                    );
                }
                p.circle_stroke(at(6., 20.), 3.5 * s, Stroke::new(s, BACKGROUND));
                p.circle_filled(at(6., 20.), 2. * s, BACKGROUND);
                let w = line(&body, at(20., 11.), &map.version, 13. * s, TEXT);
                if 20. * s + w + 70. * s < clip.width() {
                    line(
                        &body,
                        at(24., 11.) + vec2(w, 0.),
                        &format!("mapped by {}", map.creator),
                        11. * s,
                        Color32::from_gray(203),
                    );
                }
                let badge = Rect::from_min_size(at(20., 22.), vec2(45., 14.) * s);
                body.rect_filled(badge, 7., tint);
                let ink = if stars >= 6.5 { bright } else { BACKGROUND };
                let value = if map.difficulty.is_some() {
                    format!("★ {stars:.2}")
                } else {
                    "★ —".into()
                };
                theme::text(
                    &body,
                    badge.center(),
                    Align2::CENTER_CENTER,
                    value,
                    10.5 * s,
                    ink,
                );
                for i in 0..10 {
                    let point = at(73. + i as f32 * 10., 29.);
                    let fraction = (stars - i as f64).clamp(0., 1.) as f32;
                    if fraction > 0. {
                        theme::text(
                            &body,
                            point,
                            Align2::CENTER_CENTER,
                            "★",
                            (5. + 6. * fraction) * s,
                            bright,
                        );
                    } else {
                        body.circle_filled(point, s, bright.gamma_multiply(0.4));
                    }
                }
            }
            Self::Group(..) => unreachable!(),
        }
        if map.favorite {
            theme::text(
                p,
                r.right_center() - vec2(44. * s, 0.),
                Align2::CENTER_CENTER,
                "♥",
                17. * s,
                PINK,
            );
        }
        if current || hover > 0. {
            p.rect_stroke(
                r,
                radius,
                Stroke::new(
                    1.5 * s,
                    Color32::WHITE.gamma_multiply(if current { 0.94 } else { hover * 0.5 }),
                ),
                StrokeKind::Inside,
            );
        }
    }
}
