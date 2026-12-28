//! Filled surfaces: straight or slanted, rounded, with a gradient, picture,
//! border and shadow. Everything becomes triangles with a one pixel coverage
//! ramp, so wgpu and Direct3D 11 draw the same edge without a dedicated shader.
use super::Region;
use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureId, Vec2, pos2, vec2};
use std::f32::consts::FRAC_PI_2;

/// Horizontal run per unit of height for Ritsu's slanted surfaces (11.31 degrees).
pub const SLANT: f32 = 0.2;

#[derive(Clone, Copy, Debug)]
enum Lean {
    Points(f32),
    Ratio(f32),
}

/// Enough for the star rating spectrum.
const STOPS: usize = 12;

/// Colour stops along one side of the panel. Slanted panels slant the bands too.
#[derive(Clone, Copy, Debug)]
pub struct Gradient {
    vertical: bool,
    stops: [(f32, Color32); STOPS],
    len: usize,
}

impl Gradient {
    pub const fn vertical(top: Color32, bottom: Color32) -> Self {
        Self::two(true, top, bottom)
    }

    pub const fn horizontal(left: Color32, right: Color32) -> Self {
        Self::two(false, left, right)
    }

    const fn two(vertical: bool, a: Color32, b: Color32) -> Self {
        Self {
            vertical,
            stops: {
                let mut stops = [(1., b); STOPS];
                stops[0] = (0., a);
                stops
            },
            len: 2,
        }
    }

    const fn solid(color: Color32) -> Self {
        Self {
            vertical: true,
            stops: [(0., color); STOPS],
            len: 1,
        }
    }

    /// One colour, then another over the last `line` points of `rect`. Painted in
    /// one piece: two panels one over the other would mix on the smooth edges.
    pub fn foot(color: Color32, line: Color32, rect: Rect, width: f32) -> Self {
        let at = (1. - width / rect.height()).clamp(0., 1.);
        Self::vertical(color, line).cut(at)
    }

    /// Like `foot`, `width` points from the left of a panel leaning by `slanted`.
    pub fn start(first: Color32, rest: Color32, rect: Rect, width: f32) -> Self {
        let run = rect.width() - rect.height() * SLANT;
        Self::horizontal(first, rest).cut((width / run).clamp(0., 1.))
    }

    fn cut(self, at: f32) -> Self {
        let (a, b) = (self.stops[0].1, self.stops[1].1);
        self.stops(&[(0., a), (at, a), (at, b), (1., b)])
    }

    /// Up to twelve stops in increasing order, from 0 to 1. Further ones are ignored.
    pub fn stops(mut self, stops: &[(f32, Color32)]) -> Self {
        if let Some(&last) = stops.last() {
            self.len = stops.len().min(STOPS);
            self.stops = std::array::from_fn(|i| *stops.get(i).unwrap_or(&last));
        }
        self
    }

    /// Spread stops closer than a pixel, so a slanted band has a smooth edge.
    fn soften(mut self, pixel: f32) -> Self {
        for i in 1..self.len {
            let (a, b) = (self.stops[i - 1].0, self.stops[i].0);
            if a > 0. && b < 1. && b - a < pixel {
                let middle = (a + b) * 0.5;
                let floor = if i > 1 { self.stops[i - 2].0 } else { 0. };
                let ceiling = if i + 1 < self.len {
                    self.stops[i + 1].0
                } else {
                    1.
                };
                self.stops[i - 1].0 = (middle - pixel * 0.5).max(floor);
                self.stops[i].0 = (middle + pixel * 0.5).min(ceiling);
            }
        }
        self
    }

    fn at(&self, t: f32) -> Color32 {
        let stops = &self.stops[..self.len];
        let next = stops.partition_point(|s| s.0 < t);
        match (next.checked_sub(1), stops.get(next)) {
            (Some(i), Some(&(end, color))) => {
                let (start, from) = stops[i];
                from.lerp_to_gamma(color, (t - start) / (end - start))
            }
            (None, _) => stops[0].1,
            _ => stops[self.len - 1].1,
        }
    }
}

/// Image cropped to cover the panel. It stays upright when the panel is slanted.
#[derive(Clone, Copy, Debug)]
pub struct Picture {
    pub texture: TextureId,
    pub size: Vec2,
    /// Multiplies the image. Transparent stops fade it into the fill.
    pub tint: Gradient,
}

#[derive(Clone, Copy, Debug)]
struct Shadow {
    offset: Vec2,
    blur: f32,
    color: Color32,
}

#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Panel {
    fill: Gradient,
    radius: [f32; 4],
    lean: Lean,
    border: Stroke,
    outside: bool,
    shadow: Option<Shadow>,
    picture: Option<Picture>,
}

impl Panel {
    pub const fn new(fill: Color32) -> Self {
        Self {
            fill: Gradient::solid(fill),
            radius: [0.; 4],
            lean: Lean::Points(0.),
            border: Stroke::NONE,
            outside: false,
            shadow: None,
            picture: None,
        }
    }

    pub const fn gradient(mut self, fill: Gradient) -> Self {
        self.fill = fill;
        self
    }

    pub const fn rounded(mut self, radius: f32) -> Self {
        self.radius = [radius; 4];
        self
    }

    /// Top left, top right, bottom right, bottom left.
    pub const fn corners(mut self, radius: [f32; 4]) -> Self {
        self.radius = radius;
        self
    }

    /// Inset the top left and bottom right corners by this many points, leaving
    /// the content upright. The rectangle includes the slant.
    pub const fn sheared(mut self, slant: f32) -> Self {
        self.lean = Lean::Points(slant);
        self
    }

    /// Ritsu's usual angle, whatever the height.
    pub const fn slanted(mut self) -> Self {
        self.lean = Lean::Ratio(SLANT);
        self
    }

    /// Drawn inside the edge.
    pub const fn border(mut self, width: f32, color: Color32) -> Self {
        self.border = Stroke { width, color };
        self.outside = false;
        self
    }

    /// Drawn around the edge, for a selection ring. Replaces the border.
    pub const fn outline(mut self, width: f32, color: Color32) -> Self {
        self.border = Stroke { width, color };
        self.outside = true;
        self
    }

    /// Only the outline of this shape, to show the keyboard focus over anything.
    pub const fn ring(mut self, width: f32, color: Color32) -> Self {
        self.fill = Gradient::solid(Color32::TRANSPARENT);
        self.shadow = None;
        self.picture = None;
        self.outline(width, color)
    }

    /// Also darkens what is behind the panel: use an opaque fill.
    pub const fn shadow(mut self, offset: Vec2, blur: f32, color: Color32) -> Self {
        self.shadow = Some(Shadow {
            offset,
            blur,
            color,
        });
        self
    }

    pub const fn picture(mut self, picture: Picture) -> Self {
        self.picture = Some(picture);
        self
    }

    fn slant(&self, rect: Rect) -> f32 {
        let slant = match self.lean {
            Lean::Points(points) => points,
            Lean::Ratio(ratio) => rect.height() * ratio,
        };
        slant.clamp(0., rect.width() * 0.5)
    }

    /// Hit test matching the painted outline, corners included.
    pub fn contains(&self, region: Region, point: Pos2) -> bool {
        let rect = region.rect;
        if !rect.is_positive() || point.y < rect.top() || point.y > rect.bottom() {
            return false;
        }
        let outline = Outline::new(rect, self.slant(rect), self.radius, 1.);
        let p = pos2(point.x - outline.shear * (rect.bottom() - point.y), point.y);
        let b = outline.bounds;
        if p.x < b.left() || p.x > b.right() {
            return false;
        }
        let (right, bottom) = (p.x > b.center().x, p.y > b.center().y);
        let r = outline.radius[match (right, bottom) {
            (false, false) => 0,
            (true, false) => 1,
            (true, true) => 2,
            (false, true) => 3,
        }];
        let x = if right {
            b.right() - p.x
        } else {
            p.x - b.left()
        };
        let y = if bottom {
            b.bottom() - p.y
        } else {
            p.y - b.top()
        };
        x >= r || y >= r || vec2(r - x, r - y).length() <= r
    }

    pub fn paint(self, painter: &Painter, region: Region) {
        let rect = region.rect;
        if !rect.is_positive() || !painter.is_visible() {
            return;
        }
        let mut reach = rect.expand(self.border.width);
        if let Some(s) = self.shadow {
            reach = reach.union(rect.translate(s.offset).expand(s.blur));
        }
        if !painter.clip_rect().intersects(reach) {
            return;
        }
        // egui batches a plain rectangle more cheaply than separate triangles.
        let slant = self.slant(rect);
        let simple = self.fill.len == 1
            && self.shadow.is_none()
            && self.picture.is_none()
            && self.border.is_empty();
        if simple && slant == 0. && self.radius == [self.radius[0]; 4] {
            painter.rect_filled(rect, self.radius[0], self.fill.stops[0].1);
            return;
        }
        for mesh in self.meshes(rect, painter.pixels_per_point()) {
            painter.add(Shape::mesh(mesh));
        }
    }

    /// To paint later in a place kept with `Painter::add`, when its size is
    /// only known after what it holds.
    pub fn shape(self, region: Region, dpi: f32, opacity: f32) -> Shape {
        let mut meshes = self.meshes(region.rect, dpi);
        for vertex in meshes.iter_mut().flat_map(|mesh| &mut mesh.vertices) {
            vertex.color = vertex.color.gamma_multiply(opacity);
        }
        Shape::Vec(meshes.into_iter().map(Shape::mesh).collect())
    }

    /// At most one mesh per texture change, in paint order.
    fn meshes(&self, rect: Rect, dpi: f32) -> Vec<Mesh> {
        let slant = self.slant(rect);
        let outline = Outline::new(rect, slant, self.radius, dpi);
        let half = 0.5 * outline.feather();
        let mut plain = Mesh::default();
        if let Some(shadow) = self.shadow {
            shadow.build(&mut plain, rect, slant, self.radius, dpi);
        }
        let mut brush = Brush::new(&outline, &self.fill, None);
        brush.fill(&mut plain, &outline, half);
        let mut meshes = vec![plain];
        if let Some(picture) = &self.picture {
            let mut mesh = Mesh::with_texture(picture.texture);
            let mut brush = Brush::new(&outline, &picture.tint, Some(cover(rect, picture.size)));
            brush.fill(&mut mesh, &outline, half);
            meshes.push(mesh);
        }
        if !self.border.is_empty() {
            let color = Gradient::solid(self.border.color);
            let mut brush = Brush::new(&outline, &color, None);
            let (start, width) = if self.outside {
                (-self.border.width, self.border.width)
            } else {
                (0., self.border.width.min(outline.thickness() * 0.5))
            };
            let half = half.min(width * 0.5);
            let rings = [
                (start - half, 0.),
                (start + half, 1.),
                (start + width - half, 1.),
                (start + width + half, 0.),
            ];
            let target = if meshes.len() == 1 {
                &mut meshes[0]
            } else {
                meshes.push(Mesh::default());
                meshes.last_mut().unwrap()
            };
            brush.rings(target, &outline, &rings);
        }
        meshes.retain(|m| !m.indices.is_empty());
        meshes
    }

    pub fn progress(self, painter: &Painter, region: Region, fraction: f32, fill: Color32) {
        self.paint(painter, region);
        if fraction > 0. {
            let mut rect = region.rect;
            rect.set_width(rect.width() * fraction.min(1.));
            Self {
                fill: Gradient::solid(fill),
                ..self
            }
            .paint(painter, Region::new(rect));
        }
    }
}

impl Shadow {
    fn build(self, mesh: &mut Mesh, rect: Rect, slant: f32, radius: [f32; 4], dpi: f32) {
        let blur = self.blur.max(0.5 / dpi);
        // A sharp corner still casts a round shadow.
        let radius = radius.map(|r| r.max(0.01));
        let mut outline = Outline::new(rect.translate(self.offset), slant, radius, dpi);
        outline.smooth(blur);
        let color = Gradient::solid(self.color);
        let mut brush = Brush::new(&outline, &color, None);
        const RINGS: usize = 8;
        let rings: [(f32, f32); RINGS + 1] = std::array::from_fn(|i| {
            let t = i as f32 / RINGS as f32;
            // Integral of a bell curve, as a blurred straight edge would give.
            let coverage = t * t * t * (t * (t * 6. - 15.) + 10.);
            (blur * (2. * t - 1.), coverage)
        });
        brush.rings(mesh, &outline, &rings);
        brush.inside(mesh, &outline, blur);
    }
}

/// Same number of points at every inset, so two insets always join up.
struct Outline {
    /// Upright box. A point at height y moves right by shear * (bottom - y).
    bounds: Rect,
    shear: f32,
    radius: [f32; 4],
    steps: [usize; 4],
    /// Direction of each point from the center of its corner, at any inset.
    turns: Vec<Vec2>,
    dpi: f32,
}

impl Outline {
    fn new(rect: Rect, slant: f32, radius: [f32; 4], dpi: f32) -> Self {
        let bounds = rect.with_max_x(rect.right() - slant);
        let limit = 0.5 * bounds.width().min(bounds.height());
        let radius = radius.map(|r| r.clamp(0., limit));
        let mut outline = Self {
            bounds,
            shear: slant / rect.height(),
            radius,
            steps: [0; 4],
            turns: vec![],
            dpi,
        };
        outline.smooth(0.);
        outline
    }

    fn smooth(&mut self, extra: f32) {
        self.steps = self.radius.map(|r| arc_steps(r + extra, self.dpi));
        self.turns.clear();
        for (i, &steps) in self.steps.iter().enumerate() {
            self.turns.extend((0..=steps).map(|j| {
                let turn = j as f32 / steps.max(1) as f32;
                Vec2::angled(FRAC_PI_2 * (i as f32 + 2. + turn))
            }));
        }
    }

    fn thickness(&self) -> f32 {
        self.bounds.width().min(self.bounds.height())
    }

    fn feather(&self) -> f32 {
        (1. / self.dpi).min(self.thickness())
    }

    fn at(&self, inset: f32) -> Vec<Pos2> {
        // Moving a slanted side by one point takes a longer horizontal step.
        let across = inset * (1. + self.shear * self.shear).sqrt();
        let mut b = self.bounds.shrink2(vec2(across, inset));
        if b.width() < 0. {
            b.min.x = b.center().x;
            b.max.x = b.min.x;
        }
        if b.height() < 0. {
            b.min.y = b.center().y;
            b.max.y = b.min.y;
        }
        let corners = [
            (b.left_top(), vec2(1., 1.)),
            (b.right_top(), vec2(-1., 1.)),
            (b.right_bottom(), vec2(-1., -1.)),
            (b.left_bottom(), vec2(1., -1.)),
        ];
        let mut points = Vec::with_capacity(self.turns.len());
        let mut turns = self.turns.iter();
        for (i, (corner, inward)) in corners.into_iter().enumerate() {
            let r = if self.radius[i] > 0. {
                (self.radius[i] - inset).clamp(0., 0.5 * b.width().min(b.height()))
            } else {
                0.
            };
            let center = corner + inward * r;
            for &turn in turns.by_ref().take(self.steps[i] + 1) {
                let mut p = center + turn * r;
                p.x += self.shear * (self.bounds.bottom() - p.y);
                points.push(p);
            }
        }
        points
    }
}

fn arc_steps(radius: f32, dpi: f32) -> usize {
    if radius <= 0. {
        0
    } else {
        ((radius * dpi).sqrt() * 2.).ceil().clamp(2., 24.) as usize
    }
}

fn cover(rect: Rect, size: Vec2) -> (Pos2, Vec2) {
    let size = size.max(Vec2::splat(1.));
    let zoom = (rect.width() / size.x).max(rect.height() / size.y);
    let drawn = size * zoom;
    let origin = rect.center() - drawn * 0.5;
    (origin, vec2(1. / drawn.x, 1. / drawn.y))
}

type Vertex = (Pos2, f32);

struct Brush {
    gradient: Gradient,
    bounds: Rect,
    shear: f32,
    image: Option<(Pos2, Vec2)>,
    scratch: [Vec<Vertex>; 2],
}

impl Brush {
    fn new(outline: &Outline, gradient: &Gradient, image: Option<(Pos2, Vec2)>) -> Self {
        let size = outline.bounds.size();
        let (length, across) = if gradient.vertical {
            (size.y, 1.)
        } else {
            (size.x, (1. + outline.shear * outline.shear).sqrt())
        };
        Self {
            gradient: gradient.soften(across / (outline.dpi * length)),
            bounds: outline.bounds,
            shear: outline.shear,
            image,
            scratch: Default::default(),
        }
    }

    fn position(&self, p: Pos2) -> f32 {
        let b = self.bounds;
        if self.gradient.vertical {
            (p.y - b.top()) / b.height()
        } else {
            (p.x - self.shear * (b.bottom() - p.y) - b.left()) / b.width()
        }
    }

    fn fill(&mut self, mesh: &mut Mesh, outline: &Outline, half: f32) {
        self.rings(mesh, outline, &[(-half, 0.), (half, 1.)]);
        self.inside(mesh, outline, half);
    }

    fn inside(&mut self, mesh: &mut Mesh, outline: &Outline, inset: f32) {
        let points: Vec<_> = outline.at(inset).into_iter().map(|p| (p, 1.)).collect();
        self.polygon(mesh, &points);
    }

    fn rings(&mut self, mesh: &mut Mesh, outline: &Outline, rings: &[(f32, f32)]) {
        if !self.cut() {
            return self.whole(mesh, outline, rings);
        }
        let mut outer = outline.at(rings[0].0);
        for pair in rings.windows(2) {
            let inner = outline.at(pair[1].0);
            for i in 0..outer.len() {
                let j = (i + 1) % outer.len();
                self.polygon(
                    mesh,
                    &[
                        (outer[i], pair[0].1),
                        (outer[j], pair[0].1),
                        (inner[j], pair[1].1),
                        (inner[i], pair[1].1),
                    ],
                );
            }
            outer = inner;
        }
    }

    /// Whether the slope changes somewhere in the shape.
    fn cut(&self) -> bool {
        let stops = &self.gradient.stops[..self.gradient.len];
        stops.iter().any(|&(t, _)| t > 0. && t < 1.)
    }

    /// The same rings, each sharing its points with the next one.
    fn whole(&self, mesh: &mut Mesh, outline: &Outline, rings: &[(f32, f32)]) {
        let first = mesh.vertices.len() as u32;
        let mut count = 0;
        for &(inset, coverage) in rings {
            let points = outline.at(inset);
            count = points.len() as u32;
            if self.gradient.len == 1 && self.image.is_none() {
                let color = self.gradient.stops[0].1.gamma_multiply(coverage);
                let uv = egui::epaint::WHITE_UV;
                let vertex = |pos| egui::epaint::Vertex { pos, uv, color };
                mesh.vertices.extend(points.into_iter().map(vertex));
            } else {
                self.points(mesh, points.into_iter().map(|p| (p, coverage)), 0., 1.);
            }
        }
        mesh.indices.reserve(6 * rings.len() * count as usize);
        for ring in 1..rings.len() as u32 {
            let inner = first + ring * count;
            let outer = inner - count;
            for i in 0..count {
                let j = (i + 1) % count;
                let [a, b, c, d] = [outer + i, outer + j, inner + j, inner + i];
                mesh.indices.extend([a, b, c, a, c, d]);
            }
        }
    }

    /// Triangles interpolate linearly, so cut the shape where the slope changes.
    fn polygon(&mut self, mesh: &mut Mesh, points: &[Vertex]) {
        let mut cuts = [0.; STOPS];
        let mut count = 0;
        for &(t, _) in &self.gradient.stops[..self.gradient.len] {
            if t > 0. && t < 1. {
                cuts[count] = t;
                count += 1;
            }
        }
        if count == 0 {
            return self.fan(mesh, points);
        }
        for band in 0..=count {
            let low = band.checked_sub(1).map_or(f32::NEG_INFINITY, |i| cuts[i]);
            let high = cuts[..count].get(band).copied().unwrap_or(f32::INFINITY);
            let [mut a, mut b] = std::mem::take(&mut self.scratch);
            self.clip(points, &mut a, |t| t - low);
            self.clip(&a, &mut b, |t| high - t);
            // Sample just inside the band: stops at the same position make a hard edge.
            self.fan_between(mesh, &b, low, high);
            self.scratch = [a, b];
        }
    }

    fn clip(&self, from: &[Vertex], to: &mut Vec<Vertex>, side: impl Fn(f32) -> f32) {
        to.clear();
        for (i, &(p, c)) in from.iter().enumerate() {
            let (q, d) = from[(i + 1) % from.len()];
            let (a, b) = (side(self.position(p)), side(self.position(q)));
            if a >= 0. {
                to.push((p, c));
            }
            if (a > 0. && b < 0.) || (a < 0. && b > 0.) {
                let t = a / (a - b);
                to.push((p + (q - p) * t, c + (d - c) * t));
            }
        }
    }

    fn fan(&self, mesh: &mut Mesh, points: &[Vertex]) {
        self.fan_between(mesh, points, f32::NEG_INFINITY, f32::INFINITY);
    }

    fn fan_between(&self, mesh: &mut Mesh, points: &[Vertex], low: f32, high: f32) {
        if points.len() < 3 {
            return;
        }
        let base = mesh.vertices.len() as u32;
        self.points(mesh, points.iter().copied(), low.max(0.), high.min(1.));
        for i in 2..points.len() as u32 {
            mesh.indices.extend([base, base + i - 1, base + i]);
        }
    }

    fn points(&self, mesh: &mut Mesh, points: impl Iterator<Item = Vertex>, low: f32, high: f32) {
        for (pos, coverage) in points {
            let t = self.position(pos).clamp(low, high);
            let color = self.gradient.at(t).gamma_multiply(coverage);
            let uv = self
                .image
                .map_or(egui::epaint::WHITE_UV, |(origin, scale)| {
                    ((pos - origin) * scale).to_pos2()
                });
            mesh.vertices.push(egui::epaint::Vertex { pos, uv, color });
        }
    }
}

#[cfg(test)]
mod tests;
