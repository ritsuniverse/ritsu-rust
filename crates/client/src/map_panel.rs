//! Map panels of the 4.0 screens, in both shapes. Song Select, the queue and
//! the library share them. They paint one entry and report the pointer: order,
//! scrolling and selection belong to the list that owns them.
use crate::carousel::{STARS, star_color};
use crate::presentation::lazer::star_ink;
use crate::status;
use egui::{Align2, Color32, Id, Painter, Pos2, Rect, Sense, TextureId, Ui, Vec2};
use egui::{pos2, vec2};
use ritsu_contracts::profiles::Ruleset;
use ritsu_framework::ui::{
    Gradient, Label, Panel, Picture, Press, Region, SLANT,
    colors::*,
    controls::{Icon, icon_scaled},
    motion::{animate, out_quint},
    press_with,
};

/// Heights in grid units.
pub const SET: f32 = 8.;
pub const DIFFICULTY: f32 = 5.;
pub const GROUP: f32 = 4.4;
/// More difficulties than this end with their number.
const DOTS: usize = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    Slanted,
    /// Straight panels, with a white edge on the open set.
    Classic,
}

#[derive(Clone, Copy, Debug)]
pub struct Set<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub status: Option<i32>,
    pub stars: &'a [f64],
    pub cover: Option<(TextureId, Vec2)>,
    /// Only this difficulty, when the list does not go by sets.
    pub alone: Option<Difficulty<'a>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Difficulty<'a> {
    pub name: &'a str,
    pub mapper: &'a str,
    pub mode: Ruleset,
    /// Absent until it has been calculated.
    pub stars: Option<f64>,
    pub grade: Option<&'a str>,
}

/// A sorted group and the number of sets it holds.
#[derive(Clone, Copy, Debug)]
pub struct Group<'a> {
    pub name: &'a str,
    pub sets: usize,
}

/// Colours of a filter from zero to ten stars.
pub fn star_spectrum() -> Vec<(f32, Color32)> {
    STARS
        .iter()
        .map(|(stars, _)| (*stars as f32 / 10., star_color(*stars)))
        .collect()
}

/// Readable on a dark panel, whatever the difficulty.
fn accent(stars: Option<f64>) -> Color32 {
    match stars {
        Some(stars) if stars >= 6.5 => star_ink(stars),
        Some(stars) => star_color(stars),
        None => SECONDARY,
    }
}

fn eased(ui: &Ui, id: Id, name: &str, on: bool, duration: f32) -> f32 {
    let to = f32::from(on);
    animate(ui.ctx(), id.with(name), to, 0., duration, out_quint)
}

impl Shape {
    fn panel(self, fill: Color32, u: f32) -> Panel {
        match self {
            Self::Slanted => Panel::new(fill).rounded(u).slanted(),
            Self::Classic => Panel::new(fill).rounded(1.1 * u),
        }
    }

    /// Text follows the slanted side: each line starts a little further left.
    fn left(self, rect: Rect, y: f32, u: f32, pad: f32) -> f32 {
        match self {
            Self::Slanted => rect.left() + pad * u + SLANT * (rect.bottom() - y),
            Self::Classic => rect.left() + pad * u,
        }
    }

    pub fn set(self, ui: &Ui, id: Id, rect: Rect, u: f32, open: bool, set: &Set<'_>) -> Press {
        let hit = press_with(ui, id, &self.panel(BACKGROUND, u), rect, Sense::CLICK);
        let p = ui.painter();
        let on = eased(ui, id, "open", open, 0.4);
        let mut face = rect;
        let mut art = self.panel(BACKGROUND, u);
        let veil = |from: u8, to: u8| {
            Gradient::horizontal(Color32::WHITE, Color32::WHITE).stops(&[
                (0., Color32::from_white_alpha(from)),
                (0.75, Color32::from_white_alpha(to)),
            ])
        };
        let light = (18. * hit.hover) as u8;
        let tint = match self {
            Self::Slanted => {
                let glow = Color32::from_rgb(143, 192, 251).gamma_multiply(0.53 * on);
                if on > 0. {
                    art = art
                        .shadow(Vec2::ZERO, 2.4 * u, glow)
                        .outline(0.3 * u, Color32::WHITE.gamma_multiply(on));
                }
                veil(38 + light, 191 + light)
            }
            Self::Classic => {
                let mut base = self.panel(BACKGROUND.lerp_to_gamma(TEXT, on), u);
                base = if on > 0. {
                    base.shadow(Vec2::ZERO, u, Color32::from_white_alpha((100. * on) as u8))
                        .outline(0.2 * u, TEXT.gamma_multiply(on))
                } else {
                    base.shadow(vec2(0., 0.1 * u), 0.6 * u, Color32::from_black_alpha(110))
                };
                base.paint(p, Region::new(rect));
                if on > 0. {
                    // Only a sliver of the white panel shows, with the arrow.
                    face.min.x += 2. * u * on;
                    let at = pos2(rect.left() + u, rect.center().y);
                    let ink = BACKGROUND.gamma_multiply(on);
                    icon_scaled(p, at, Icon::Down, ink, 0.1 * u);
                }
                art = self.panel(RAISED.lerp_to_gamma(CONTROL, hit.hover), u);
                let (from, to) = (90 + 2 * light, 210 + 2 * light);
                Gradient::horizontal(Color32::from_gray(from), Color32::from_gray(to))
            }
        };
        if let Some((texture, size)) = set.cover {
            art = art.picture(Picture {
                texture,
                size,
                tint,
            });
        } else if self == Self::Slanted {
            let fill = SURFACE.lerp_to_gamma(CONTROL, hit.hover);
            art = art.gradient(Gradient::horizontal(BACKGROUND, fill));
        }
        art.paint(p, Region::new(face));

        let pad = if self == Self::Slanted { 2.6 } else { 1.8 };
        let shade = Color32::from_black_alpha(200);
        let line = |y: f32, size: f32, bold: bool, text: &str| {
            let middle = rect.top() + y * u;
            let left = self.left(face, middle, u, pad);
            let cell = Rect::from_min_max(
                pos2(left, middle - size * u),
                pos2(face.right() - 2.6 * u, middle + size * u),
            );
            let label = Label::new(size * u, TEXT).shadow(vec2(0., 0.1 * u), shade);
            let label = if bold { label.bold() } else { label };
            label.paint(p, Region::new(cell), Align2::LEFT_CENTER, text);
        };
        line(2., 2., true, set.title);
        line(4.1, 1.5, false, set.artist);
        let middle = rect.top() + 6.2 * u;
        let mut x = self.left(face, middle, u, pad);
        let edge = face.right() - 2.6 * u;
        if let Some(name) = status::label(set.status) {
            let (fill, ink) = status::colors(set.status);
            x = pill(p, pos2(x, middle), u, name, 1.1, fill, ink) + u;
        }
        if let Some(map) = &set.alone {
            single(p, pos2(x, middle), edge, u, map);
            return hit;
        }
        for (i, stars) in set.stars.iter().enumerate() {
            if i == DOTS || x + 0.7 * u > edge {
                let more = format!("+{}", set.stars.len() - i);
                Label::new(1.2 * u, TEXT)
                    .bold()
                    .at(p, pos2(x, middle), Align2::LEFT_CENTER, &more);
                break;
            }
            let dot = Rect::from_center_size(pos2(x + 0.35 * u, middle), vec2(0.7, 1.5) * u);
            Panel::new(star_color(*stars))
                .rounded(0.35 * u)
                .paint(p, Region::new(dot));
            x += u;
        }
        hit
    }

    pub fn difficulty(
        self,
        ui: &Ui,
        id: Id,
        rect: Rect,
        u: f32,
        selected: bool,
        map: &Difficulty<'_>,
    ) -> Press {
        let hit = press_with(ui, id, &self.panel(SURFACE, u), rect, Sense::CLICK);
        let p = ui.painter();
        let region = Region::new(rect);
        let on = eased(ui, id, "on", selected, 0.2);
        let hue = map.stars.map_or(SECONDARY, star_color);
        let ink = accent(map.stars);
        let pad = match self {
            Self::Slanted => {
                let run = rect.width() - rect.height() * SLANT;
                let edge = 0.8 * u / run;
                let idle = SURFACE.lerp_to_gamma(CONTROL, 0.6 * hit.hover);
                let from = idle.lerp_to_gamma(Color32::from_rgb(70, 65, 122), on);
                let to = idle.lerp_to_gamma(Color32::from_rgb(43, 41, 71), on);
                let bands = [(0., hue), (edge, hue), (edge, from), (1., to)];
                let mut shape = self
                    .panel(SURFACE, u)
                    .gradient(Gradient::horizontal(hue, to).stops(&bands));
                if on > 0. {
                    shape = shape.outline(0.3 * u, PINK.gamma_multiply(on));
                }
                shape.paint(p, region);
                let x = self.left(rect, rect.center().y, u, 2.8);
                crate::topbar::mode_icon(p, pos2(x, rect.center().y), 2.4 * u, map.mode, ink);
                5.2
            }
            Self::Classic => {
                // The hardest maps are black: outline them in their text colour.
                let line = if map.stars.is_some_and(|s| s >= 6.5) {
                    ink
                } else {
                    hue
                };
                if on > 0. {
                    self.panel(BACKGROUND, u)
                        .shadow(Vec2::ZERO, 0.9 * u, line.gamma_multiply(0.5 * on))
                        .outline(0.2 * u, line.gamma_multiply(on))
                        .paint(p, region);
                }
                // Stop the strip under the face, or its colour shows around the far edge.
                Panel::new(hue)
                    .corners([1.1 * u, 0., 0., 1.1 * u])
                    .paint(p, Region::new(rect.with_max_x(rect.left() + 2.6 * u)));
                let from = CONTROL.lerp_to_gamma(hue, 0.27 + 0.1 * hit.hover);
                let to = RAISED.lerp_to_gamma(CONTROL, 0.5 * hit.hover);
                Panel::new(RAISED)
                    .gradient(Gradient::horizontal(from, to).stops(&[(0., from), (0.85, to)]))
                    .rounded(1.1 * u)
                    .paint(p, Region::new(rect.with_min_x(rect.left() + 1.5 * u)));
                let dark = map.stars.is_some_and(|s| s >= 6.5);
                let mark = if dark { ink } else { BACKGROUND };
                let at = pos2(rect.left() + 0.75 * u, rect.center().y);
                crate::topbar::mode_icon(p, at, 1.1 * u, map.mode, mark);
                if let Some(grade) = map.grade {
                    grade_pill(p, pos2(rect.left() + 2.2 * u, rect.center().y), u, grade);
                    6.6
                } else {
                    2.4
                }
            }
        };
        let edge = rect.right() - 2. * u;
        let middle = rect.top() + 1.6 * u;
        let cell = |left: f32| {
            Region::new(Rect::from_min_max(
                pos2(left, middle - 1.2 * u),
                pos2(edge, middle + 1.2 * u),
            ))
        };
        let left = self.left(rect, middle, u, pad);
        let named = Label::new(1.6 * u, TEXT).bold();
        let drawn = named.paint(p, cell(left), Align2::LEFT_CENTER, map.name);
        // A few letters of a mapper's name say nothing: all of it or a real part.
        if !map.mapper.is_empty() && drawn.right() + 9. * u < edge {
            let mapper = mapped_by(map.mapper);
            Label::new(1.35 * u, SECONDARY).paint(
                p,
                cell(drawn.right() + 0.6 * u),
                Align2::LEFT_CENTER,
                &mapper,
            );
        }

        let middle = rect.top() + 3.5 * u;
        let left = self.left(rect, middle, u, pad);
        let value = map.stars.map_or("★ —".into(), |s| format!("★ {s:.2}"));
        let text = map.stars.map_or(BACKGROUND, star_ink);
        let mut x = pill(p, pos2(left, middle), u, &value, 1.25, hue, text) + 0.9 * u;
        let count = map.stars.map_or(0., |s| s.round().clamp(0., 10.)) as usize;
        let row = if self == Self::Slanted { GOLD } else { ink };
        let star = Label::new(1.2 * u, row);
        let stars = "★".repeat(count);
        let grade = self == Self::Slanted && map.grade.is_some();
        let room = edge - x - if grade { 4.6 * u } else { 0. };
        if star.measure(ui.ctx(), &stars).x <= room {
            x = star
                .at(p, pos2(x, middle), Align2::LEFT_CENTER, &stars)
                .right()
                + u;
        }
        if let Some(grade) = map.grade.filter(|_| grade) {
            grade_pill(p, pos2(x, middle), u, grade);
        }
        hit
    }

    pub fn group(
        self,
        ui: &Ui,
        id: Id,
        rect: Rect,
        u: f32,
        open: bool,
        group: &Group<'_>,
    ) -> Press {
        let hit = press_with(ui, id, &self.panel(CONTROL, u), rect, Sense::CLICK);
        let p = ui.painter();
        let on = eased(ui, id, "open", open, 0.2);
        let middle = rect.center().y;
        let left = match self {
            Self::Slanted => {
                let fill = CONTROL.lerp_to_gamma(HOVER, hit.hover.max(on));
                self.panel(fill, u).paint(p, Region::new(rect));
                self.left(rect, middle, u, 2.2)
            }
            Self::Classic => {
                self.panel(LILAC, u).paint(p, Region::new(rect));
                let from = SURFACE.lerp_to_gamma(LILAC, 0.25 + 0.1 * hit.hover);
                Panel::new(SURFACE)
                    .gradient(Gradient::horizontal(from, SURFACE))
                    .rounded(1.1 * u)
                    .paint(p, Region::new(rect.with_min_x(rect.left() + 2.2 * u)));
                let at = pos2(rect.left() + 1.1 * u, middle);
                icon_scaled(p, at, Icon::Down, SURFACE, 0.09 * u);
                rect.left() + 3.6 * u
            }
        };
        let label = Label::new(1.4 * u, TEXT).bold().tabular();
        let count = group.sets.to_string();
        let width = (label.measure(ui.ctx(), &count).x + 1.8 * u).max(5. * u);
        let badge = Rect::from_center_size(
            pos2(
                rect.right().min(ui.clip_rect().right()) - 1.8 * u - width * 0.5,
                middle,
            ),
            vec2(width, 2. * u),
        );
        Panel::new(Color32::from_black_alpha(140))
            .rounded(u)
            .paint(p, Region::new(badge));
        label.paint(p, Region::new(badge), Align2::CENTER_CENTER, &count);
        let cell = rect.with_min_x(left).with_max_x(badge.left() - 0.8 * u);
        Label::new(1.7 * u, TEXT).bold().paint(
            p,
            Region::new(cell),
            Align2::LEFT_CENTER,
            group.name,
        );
        hit
    }
}

/// Last line of a set that holds one difficulty.
fn single(p: &Painter, at: Pos2, mut edge: f32, u: f32, map: &Difficulty<'_>) {
    let value = map.stars.map_or("★ —".into(), |s| format!("★ {s:.2}"));
    let hue = map.stars.map_or(SECONDARY, star_color);
    let ink = map.stars.map_or(BACKGROUND, star_ink);
    let x = pill(p, at, u, &value, 1.25, hue, ink) + 0.8 * u;
    if let Some(grade) = map.grade {
        edge -= 4.4 * u;
        grade_pill(p, pos2(edge + 0.8 * u, at.y), u, grade);
    }
    let line = |left: f32| {
        Region::new(Rect::from_min_max(
            pos2(left, at.y - 1.2 * u),
            pos2(edge.max(left), at.y + 1.2 * u),
        ))
    };
    let shade = Color32::from_black_alpha(200);
    let label = Label::new(1.6 * u, TEXT).shadow(vec2(0., 0.1 * u), shade);
    let name = label.bold();
    let drawn = name.paint(p, line(x), Align2::LEFT_CENTER, map.name);
    if !map.mapper.is_empty() && drawn.right() + 9. * u < edge {
        let mapper = mapped_by(map.mapper);
        let label = Label::new(1.35 * u, TEXT).shadow(vec2(0., 0.1 * u), shade);
        label.paint(
            p,
            line(drawn.right() + 0.7 * u),
            Align2::LEFT_CENTER,
            &mapper,
        );
    }
}

fn mapped_by(name: &str) -> String {
    ritsu_lang::fill("select.mapped", &[("name", &name)])
}

pub(crate) fn pill_width(ctx: &egui::Context, u: f32, text: &str, size: f32) -> f32 {
    let label = Label::new(size * u, TEXT).weight(800).tabular();
    label.measure(ctx, text).x + 1.7 * u
}

/// Rounded label starting at a point. Returns its right side.
pub(crate) fn pill(
    p: &Painter,
    at: Pos2,
    u: f32,
    text: &str,
    size: f32,
    fill: Color32,
    ink: Color32,
) -> f32 {
    let label = Label::new(size * u, ink).weight(800).tabular();
    let width = pill_width(p.ctx(), u, text, size);
    let height = (size + 0.45) * u;
    let rect = Rect::from_min_size(at - vec2(0., height * 0.5), vec2(width, height));
    Panel::new(fill)
        .rounded(height * 0.5)
        .paint(p, Region::new(rect));
    label.at(p, rect.center(), Align2::CENTER_CENTER, text);
    rect.right()
}

pub(crate) fn grade_pill(p: &Painter, at: Pos2, u: f32, grade: &str) {
    let rect = Rect::from_min_size(at - vec2(0., 0.9 * u), vec2(3.6, 1.8) * u);
    let mut ink = Color32::WHITE;
    let fill = |r, g, b| {
        let color = Color32::from_rgb(r, g, b);
        Gradient::horizontal(color, color)
    };
    // With Hidden: the same grade, in gold letters.
    let hidden = grade.len() > 1 && grade.ends_with('H');
    let grade = grade.trim_end_matches('H');
    let gradient = match grade {
        "X" => {
            ink = Color32::from_rgb(28, 16, 48);
            Gradient::horizontal(Color32::WHITE, Color32::WHITE).stops(&[
                (0., Color32::from_rgb(138, 112, 255)),
                (0.22, Color32::from_rgb(102, 204, 255)),
                (0.4, Color32::WHITE),
                (0.58, Color32::from_rgb(255, 122, 184)),
                (0.74, Color32::from_rgb(201, 184, 255)),
                (1., Color32::from_rgb(102, 204, 255)),
            ])
        }
        "SSS" => {
            ink = Color32::from_rgb(58, 38, 0);
            Gradient::horizontal(Color32::WHITE, Color32::WHITE).stops(&[
                (0., Color32::from_rgb(200, 140, 10)),
                (0.24, Color32::from_rgb(255, 215, 94)),
                (0.42, Color32::from_rgb(255, 243, 176)),
                (0.62, Color32::from_rgb(255, 184, 31)),
                (0.8, Color32::from_rgb(255, 240, 160)),
                (1., Color32::from_rgb(201, 133, 0)),
            ])
        }
        "SS" => fill(208, 48, 152),
        "S" => fill(12, 151, 168),
        "A" => fill(79, 174, 43),
        "B" => fill(47, 134, 232),
        "C" => fill(217, 138, 18),
        "E" => fill(128, 96, 120),
        "F" => {
            ink = Color32::from_rgb(255, 138, 138);
            fill(66, 53, 60)
        }
        _ => fill(210, 63, 85),
    };
    let mut pill = Panel::new(CONTROL).gradient(gradient).rounded(0.9 * u);
    if hidden {
        ink = Color32::from_rgb(255, 226, 122);
        pill = pill.border(0.14 * u, Color32::from_rgb(255, 212, 90));
    }
    pill.paint(p, Region::new(rect));
    Label::new(1.25 * u, ink)
        .weight(800)
        .at(p, rect.center(), Align2::CENTER_CENTER, grade);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, RawInput};

    const SHAPES: [Shape; 2] = [Shape::Slanted, Shape::Classic];

    fn draw(mut run: impl FnMut(&Ui)) -> Vec<egui::epaint::ClippedShape> {
        let ctx = Context::default();
        let output = ctx.run(RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| run(ui));
        });
        output.shapes
    }

    const GROUPED: Group<'static> = Group {
        name: "4 stars",
        sets: 1280,
    };

    fn hardest() -> Difficulty<'static> {
        Difficulty {
            name: "Ultra",
            mapper: "someone",
            mode: Ruleset::Osu,
            stars: Some(10.4),
            grade: Some("SS"),
        }
    }

    #[test]
    fn text_on_the_hardest_maps_stays_readable() {
        let light = |c: Color32| c.r().max(c.g()).max(c.b());
        for stars in [0.5, 2., 4.6, 6.6, 8., 9.5, 10.4, 12., 15.] {
            assert!(light(accent(Some(stars))) > 190, "{stars}");
        }
    }

    #[test]
    fn names_never_leave_their_panel() {
        let long = "An unreasonably long difficulty name that keeps going".repeat(3);
        let rect = Rect::from_min_size(pos2(40., 40.), vec2(300., 50.));
        for shape in SHAPES {
            let shapes = draw(|ui| {
                let map = Difficulty {
                    name: &long,
                    ..hardest()
                };
                shape.difficulty(ui, Id::new("d"), rect, 10., false, &map);
                let set = Set {
                    title: &long,
                    artist: &long,
                    status: Some(1),
                    stars: &[3.; 80],
                    cover: None,
                    alone: Some(map),
                };
                shape.set(ui, Id::new("s"), rect, 10., false, &set);
            });
            for item in &shapes {
                if let egui::Shape::Mesh(mesh) = &item.shape
                    && mesh.texture_id != egui::TextureId::default()
                {
                    let right = mesh.calc_bounds().right();
                    assert!(right <= rect.right(), "{shape:?} {right}");
                }
            }
        }
    }

    #[test]
    fn missing_data_is_shown_as_missing() {
        for shape in SHAPES {
            draw(|ui| {
                let rect = Rect::from_min_size(pos2(40., 40.), vec2(460., 50.));
                let map = Difficulty {
                    stars: None,
                    grade: None,
                    mapper: "",
                    ..hardest()
                };
                shape.difficulty(ui, Id::new("d"), rect, 10., true, &map);
                shape.group(ui, Id::new("g"), rect, 10., true, &GROUPED);
            });
        }
    }
}
