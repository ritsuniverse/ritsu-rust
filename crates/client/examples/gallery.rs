//! Shared components on one page, to compare with the approved 4.0 preview.
//!
//! cargo run --release -p ritsu-client --example gallery
//! Set RITSU_RENDERER=dx11 or auto to choose the renderer, and pass a PNG path
//! to save the page and quit.
use egui::{
    Align2, Color32, ColorImage, Event, Pos2, Rect, Sense, TextureHandle, Ui, Vec2,
    ViewportCommand, pos2, vec2,
};
use ritsu_framework::ui::{
    Gradient, Label, Panel, Picture, Region, SLANT,
    colors::*,
    controls::{Icon, icon_scaled},
    motion::{animate, out_quint},
    paint::{backdrop, configure},
};

const INK: Color32 = Color32::from_rgb(43, 6, 22);
const HOVER: Color32 = Color32::from_rgb(74, 70, 102);
const LILAC: Color32 = Color32::from_rgb(205, 176, 251);

/// The preview is laid out on a 192 by 108 grid. Same units here.
#[derive(Clone, Copy)]
struct Grid {
    origin: Pos2,
    unit: f32,
}

impl Grid {
    fn new(screen: Rect) -> Self {
        let unit = (screen.width() / 192.).min(screen.height() / 108.);
        Self {
            origin: screen.min,
            unit,
        }
    }
    fn at(self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.unit
    }
    fn rect(self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), vec2(w, h) * self.unit)
    }
}

struct Gallery {
    cover: Option<TextureHandle>,
    choice: usize,
    selected: usize,
    enabled: bool,
}

fn label(ui: &Ui, at: Pos2, value: &str, size: f32, color: Color32) {
    Label::new(size, color).at(ui.painter(), at, Align2::LEFT_CENTER, value);
}

/// Names of buttons, modules and badges are a little heavier than plain text.
fn text(p: &egui::Painter, at: Pos2, align: Align2, value: &str, size: f32, color: Color32) {
    Label::new(size, color).bold().at(p, at, align, value);
}

fn title(ui: &Ui, at: Pos2, value: &str, size: f32) {
    Label::new(size, TEXT)
        .bold()
        .at(ui.painter(), at, Align2::LEFT_CENTER, value);
}

/// Hover fades in, and slanted corners do not react to the pointer.
fn press(ui: &Ui, id: &str, panel: Panel, rect: Rect) -> (f32, bool) {
    let response = ui.interact(rect, ui.id().with(id), Sense::click());
    let inside = ui
        .ctx()
        .pointer_latest_pos()
        .is_some_and(|p| panel.contains(Region::new(rect), p));
    let over = (response.hovered() && inside) || response.has_focus();
    let t = animate(
        ui.ctx(),
        response.id.with("hover"),
        f32::from(over),
        0.,
        0.15,
        out_quint,
    );
    (t, response.clicked() && (inside || response.has_focus()))
}

fn button(ui: &Ui, g: Grid, rect: Rect, name: &str, fill: Color32, over: Color32, ink: Color32) {
    let shape = Panel::new(fill).rounded(0.8 * g.unit);
    let (t, _) = press(ui, name, shape, rect);
    Panel::new(fill.lerp_to_gamma(over, t))
        .rounded(0.8 * g.unit)
        .paint(ui.painter(), Region::new(rect));
    text(
        ui.painter(),
        rect.center(),
        Align2::CENTER_CENTER,
        name,
        1.7 * g.unit,
        ink,
    );
}

impl Gallery {
    fn show(&mut self, ui: &Ui) {
        let screen = ui.max_rect();
        let g = Grid::new(screen);
        let p = ui.painter();
        backdrop(p, screen);
        title(ui, g.at(4., 5.), "Components", 3. * g.unit);
        self.controls(ui, g);
        self.floating(ui, g);
        self.maps(ui, g, 92., false);
        self.maps(ui, g, 142., true);
        footer(ui, g, screen);
    }

    fn controls(&mut self, ui: &Ui, g: Grid) {
        let u = g.unit;
        let p = ui.painter();
        label(ui, g.at(4., 11.), "Buttons", 1.5 * u, SECONDARY);
        button(
            ui,
            g,
            g.rect(4., 13., 18., 4.4),
            "Normal",
            CONTROL,
            HOVER,
            TEXT,
        );
        let pink = Color32::from_rgb(255, 133, 188);
        button(
            ui,
            g,
            g.rect(23., 13., 18., 4.4),
            "Primary",
            PINK,
            pink,
            INK,
        );
        let red = Color32::from_rgb(184, 50, 79);
        button(ui, g, g.rect(42., 13., 18., 4.4), "Delete", red, RED, TEXT);

        label(ui, g.at(4., 22.), "Choices", 1.5 * u, SECONDARY);
        let names = ["Slanted", "Classic", "Compact"];
        let row = g.rect(4., 24., 42., 4.4);
        let shape = Panel::new(CONTROL).rounded(0.8 * u);
        shape.paint(p, Region::new(row));
        for (i, name) in names.into_iter().enumerate() {
            let w = row.width() / names.len() as f32;
            let cell = Rect::from_min_size(row.min + vec2(w * i as f32, 0.), vec2(w, row.height()));
            let r = 0.8 * u;
            let corners = match i {
                0 => [r, 0., 0., r],
                2 => [0., r, r, 0.],
                _ => [0.; 4],
            };
            let (t, clicked) = press(ui, name, Panel::new(PINK).corners(corners), cell);
            if clicked {
                self.choice = i;
            }
            let active = self.choice == i;
            let fill = if active {
                PINK
            } else {
                CONTROL.lerp_to_gamma(HOVER, t)
            };
            Panel::new(fill)
                .corners(corners)
                .paint(p, Region::new(cell));
            let ink = if active { INK } else { TEXT };
            text(p, cell.center(), Align2::CENTER_CENTER, name, 1.6 * u, ink);
        }

        let track = g.rect(50., 25.1, 4.8, 2.2);
        let shape = Panel::new(LILAC).rounded(1.1 * u);
        let (_, clicked) = press(ui, "switch", shape, track);
        self.enabled ^= clicked;
        let id = ui.id().with("switch-position");
        let t = animate(ui.ctx(), id, f32::from(self.enabled), 0., 0.2, out_quint);
        Panel::new(LILAC.gamma_multiply(t))
            .rounded(1.1 * u)
            .border(0.3 * u, LILAC)
            .paint(p, Region::new(track));

        label(ui, g.at(4., 33.), "Mods and status", 1.5 * u, SECONDARY);
        let chips = [("HD", 1), ("HR", 0), ("DT", 0), ("EZ", 2)];
        let hues = [
            Color32::from_rgb(255, 102, 102),
            Color32::from_rgb(255, 178, 102),
            Color32::from_rgb(178, 255, 102),
        ];
        for (i, (name, hue)) in chips.into_iter().enumerate() {
            let chip = g.rect(4. + 5. * i as f32, 35., 4.4, 2.4);
            Panel::new(hues[hue])
                .slanted()
                .rounded(0.6 * u)
                .paint(p, Region::new(chip));
            text(p, chip.center(), Align2::CENTER_CENTER, name, 1.4 * u, INK);
        }
        status(ui, g.rect(26., 35.2, 7.6, 1.9), u);
    }

    fn floating(&self, ui: &Ui, g: Grid) {
        let u = g.unit;
        let p = ui.painter();
        let panel = g.rect(4., 44., 56., 40.);
        Panel::new(BACKGROUND)
            .rounded(1.4 * u)
            .shadow(vec2(0., 1.2 * u), 3.6 * u, Color32::from_black_alpha(170))
            .paint(p, Region::new(panel));
        title(ui, g.at(7., 48.), "Play queue", 2.2 * u);
        label(ui, g.at(20., 48.1), "3 maps", 1.5 * u, SECONDARY);
        for (i, (name, detail)) in [
            ("Red Marble", "Insane"),
            ("終電の海", "Extra"),
            (
                "The Long Way Home (feat. everyone we met on the road)",
                "Hard",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let row = g.rect(6.5, 52. + 8. * i as f32, 51., 7.);
            let mut shape = Panel::new(SURFACE).rounded(0.9 * u);
            if i == 0 {
                shape = shape.border(0.25 * u, PINK);
            }
            shape.paint(p, Region::new(row));
            if let Some(cover) = &self.cover {
                let thumb = Rect::from_min_size(row.min + vec2(4.4, 0.9) * u, vec2(8.6, 5.2) * u);
                Panel::new(RAISED)
                    .rounded(0.7 * u)
                    .picture(Picture {
                        texture: cover.id(),
                        size: cover.size_vec2(),
                        tint: Gradient::horizontal(Color32::WHITE, Color32::WHITE),
                    })
                    .paint(p, Region::new(thumb));
            }
            let x = row.left();
            let y = row.center().y;
            let number = (i + 1).to_string();
            label(ui, pos2(x + 1.8 * u, y), &number, 1.6 * u, SECONDARY);
            let cell = Rect::from_min_max(
                pos2(x + 14.5 * u, row.top()),
                pos2(row.right() - 8. * u, y + 1.4 * u),
            );
            Label::new(1.8 * u, TEXT)
                .bold()
                .paint(p, Region::new(cell), Align2::LEFT_CENTER, name);
            let time = Rect::from_center_size(pos2(row.right() - 4. * u, y), vec2(6., 3.) * u);
            Label::new(1.5 * u, SECONDARY).tabular().paint(
                p,
                Region::new(time),
                Align2::CENTER_CENTER,
                ["3:42", "4:21"][i % 2],
            );
            label(
                ui,
                pos2(x + 14.5 * u, y + 1.5 * u),
                detail,
                1.4 * u,
                SECONDARY,
            );
        }
        let start = g.rect(6.5, 77.5, 51., 4.4);
        let blue = Color32::from_rgb(102, 204, 255);
        let shape = Panel::new(blue).slanted().rounded(0.7 * u);
        let (t, _) = press(ui, "Start queue", shape, start);
        Panel::new(blue.lerp_to_gamma(Color32::from_rgb(140, 218, 255), t))
            .slanted()
            .rounded(0.7 * u)
            .paint(p, Region::new(start));
        let ink = Color32::from_rgb(6, 32, 44);
        text(
            p,
            start.center(),
            Align2::CENTER_CENTER,
            "Start queue",
            1.7 * u,
            ink,
        );
    }

    fn maps(&mut self, ui: &Ui, g: Grid, x: f32, classic: bool) {
        let u = g.unit;
        let title = if classic { "Classic" } else { "Slanted" };
        label(ui, g.at(x - 25., 11.), title, 1.5 * u, SECONDARY);
        let x = x - 25.;
        self.set(
            ui,
            g,
            g.rect(x, 13., 46., 8.),
            classic,
            false,
            "Umbrella Season",
        );
        self.set(
            ui,
            g,
            g.rect(x, 22.5, 46., 8.),
            classic,
            true,
            "Kaleido Rain",
        );
        let levels = [
            ("Easy", "1.60", Color32::from_rgb(79, 158, 251)),
            ("Hard", "3.50", Color32::from_rgb(140, 255, 97)),
            ("Insane", "4.60", Color32::from_rgb(255, 170, 91)),
        ];
        for (i, (name, stars, hue)) in levels.into_iter().enumerate() {
            let on = self.selected == i;
            let rect = g.rect(x + 3., 31.8 + 5.7 * i as f32, 43., 5.);
            let id = format!("{name}{classic}");
            let (t, clicked) = press(ui, &id, Panel::new(hue).rounded(u), rect);
            if clicked {
                self.selected = i;
            }
            difficulty(ui, u, rect, classic, on, t, (name, stars, hue));
        }
    }

    fn set(&self, ui: &Ui, g: Grid, rect: Rect, classic: bool, open: bool, name: &str) {
        let u = g.unit;
        let p = ui.painter();
        let blue = Color32::from_rgb(143, 192, 251);
        let mut base = Panel::new(if classic && open { TEXT } else { BACKGROUND }).rounded(u);
        base = match (classic, open) {
            (_, false) => base.shadow(vec2(0., 0.1 * u), 0.6 * u, Color32::from_black_alpha(110)),
            (true, true) => base
                .shadow(Vec2::ZERO, u, Color32::from_white_alpha(100))
                .outline(0.2 * u, TEXT),
            (false, true) => base
                .shadow(Vec2::ZERO, 2.4 * u, blue.gamma_multiply(0.55))
                .outline(0.3 * u, TEXT),
        };
        let mut face = rect;
        let mut art = base;
        if classic {
            base.paint(p, Region::new(rect));
            if open {
                face.min.x += 2. * u;
                icon_scaled(
                    p,
                    pos2(rect.left() + u, rect.center().y),
                    Icon::Down,
                    BACKGROUND,
                    0.1 * u,
                );
            }
            art = Panel::new(RAISED).rounded(1.1 * u);
        } else {
            art = art.slanted();
        }
        if let Some(cover) = &self.cover {
            let tint = if classic {
                Gradient::horizontal(Color32::from_gray(90), Color32::from_gray(210))
            } else {
                Gradient::horizontal(TEXT, TEXT).stops(&[
                    (0., Color32::from_white_alpha(38)),
                    (0.75, Color32::from_white_alpha(191)),
                ])
            };
            art = art.picture(Picture {
                texture: cover.id(),
                size: cover.size_vec2(),
                tint,
            });
        }
        art.paint(p, Region::new(face));
        let left = face.left() + 2.6 * u;
        title(ui, pos2(left, rect.top() + 2. * u), name, 2. * u);
        label(
            ui,
            pos2(left, rect.top() + 4.1 * u),
            "mizu/iro",
            1.5 * u,
            TEXT,
        );
        let pill = Rect::from_min_size(pos2(left, rect.top() + 5.4 * u), vec2(6.4, 1.6) * u);
        status(ui, pill, u);
        for (i, hue) in [BLUE, CYAN, LIME, PINK].into_iter().enumerate() {
            let at = pill.right_top() + vec2(1. + 1.1 * i as f32, 0.) * u;
            Panel::new(hue)
                .rounded(0.35 * u)
                .paint(p, Region::new(Rect::from_min_size(at, vec2(0.7, 1.5) * u)));
        }
    }
}

fn status(ui: &Ui, rect: Rect, u: f32) {
    Panel::new(Color32::from_rgb(179, 255, 102))
        .rounded(rect.height() * 0.5)
        .paint(ui.painter(), Region::new(rect));
    let ink = Color32::from_rgb(21, 36, 10);
    text(
        ui.painter(),
        rect.center(),
        Align2::CENTER_CENTER,
        "RANKED",
        1.15 * u,
        ink,
    );
}

fn difficulty(
    ui: &Ui,
    u: f32,
    rect: Rect,
    classic: bool,
    on: bool,
    hover: f32,
    (name, stars, hue): (&str, &str, Color32),
) {
    let p = ui.painter();
    let region = Region::new(rect);
    let mut left = rect.left() + 2.6 * u;
    if classic {
        if on {
            Panel::new(BACKGROUND)
                .rounded(1.1 * u)
                .shadow(Vec2::ZERO, 0.9 * u, hue.gamma_multiply(0.5))
                .outline(0.2 * u, hue)
                .paint(p, region);
        }
        // Stop the strip under the face, or its colour shows around the far edge.
        Panel::new(hue)
            .corners([1.1 * u, 0., 0., 1.1 * u])
            .paint(p, Region::new(rect.with_max_x(rect.left() + 2.6 * u)));
        let face = rect.with_min_x(rect.left() + 1.5 * u);
        let from = CONTROL.lerp_to_gamma(hue, 0.27 + 0.1 * hover);
        Panel::new(RAISED)
            .gradient(Gradient::horizontal(from, RAISED).stops(&[(0., from), (0.85, RAISED)]))
            .rounded(1.1 * u)
            .paint(p, Region::new(face));
    } else {
        let run = rect.width() - rect.height() * SLANT;
        let edge = 0.8 * u / run;
        let (from, to) = if on {
            (
                Color32::from_rgb(70, 65, 122),
                Color32::from_rgb(43, 41, 71),
            )
        } else {
            let fill = SURFACE.lerp_to_gamma(CONTROL, hover);
            (fill, fill)
        };
        let bands = [(0., hue), (edge, hue), (edge, from), (1., to)];
        let mut shape = Panel::new(SURFACE)
            .gradient(Gradient::horizontal(hue, to).stops(&bands))
            .slanted()
            .rounded(u);
        if on {
            shape = shape.outline(0.3 * u, PINK);
        }
        shape.paint(p, region);
        left += 0.8 * u;
    }
    title(ui, pos2(left, rect.top() + 1.6 * u), name, 1.6 * u);
    let badge = Rect::from_min_size(pos2(left, rect.top() + 2.8 * u), vec2(4.2, 1.6) * u);
    Panel::new(hue)
        .rounded(0.8 * u)
        .paint(p, Region::new(badge));
    text(
        p,
        badge.center(),
        Align2::CENTER_CENTER,
        stars,
        1.25 * u,
        BACKGROUND,
    );
}

fn footer(ui: &Ui, g: Grid, screen: Rect) {
    let u = g.unit;
    let p = ui.painter();
    let bottom = screen.bottom();
    let back = Rect::from_min_max(
        pos2(g.at(2., 0.).x, bottom - 7.6 * u),
        pos2(g.at(29.3, 0.).x, bottom - u),
    );
    let shape = Panel::new(PINK).slanted().rounded(u);
    let (t, _) = press(ui, "Back", shape, back);
    let light = |c: Color32| c.lerp_to_gamma(Color32::WHITE, 0.15 * t);
    Panel::new(PINK)
        .gradient(Gradient::horizontal(
            light(Color32::from_rgb(222, 49, 174)),
            light(Color32::from_rgb(255, 102, 196)),
        ))
        .slanted()
        .rounded(u)
        .paint(p, Region::new(back));
    icon_scaled(
        p,
        back.center() - vec2(4. * u, 0.),
        Icon::Back,
        TEXT,
        0.13 * u,
    );
    text(
        p,
        back.center() + vec2(1.5 * u, 0.),
        Align2::CENTER_CENTER,
        "Back",
        2. * u,
        TEXT,
    );
    let modules = [
        ("Queue", Icon::List, Color32::from_rgb(255, 217, 102)),
        ("Library", Icon::Library, Color32::from_rgb(255, 154, 118)),
        ("Edit", Icon::Layers, LILAC),
    ];
    for (i, (name, symbol, hue)) in modules.into_iter().enumerate() {
        let x = g.at(31. + 15.4 * i as f32, 0.).x;
        let shape = Panel::new(RAISED).slanted().corners([u, u, 0., 0.]);
        let full = Rect::from_min_max(pos2(x, bottom - 9.2 * u), pos2(x + 16.4 * u, bottom));
        let (t, _) = press(ui, name, shape, full);
        let rect = full.with_min_y(bottom - (8.4 + 0.8 * t) * u);
        // The colour line is a hard stop at the bottom of the same surface.
        let line = 1. - 0.6 * u / rect.height();
        let fill = RAISED.lerp_to_gamma(CONTROL, t);
        Panel::new(fill)
            .gradient(Gradient::vertical(fill, hue).stops(&[(0., fill), (line, fill), (line, hue)]))
            .slanted()
            .corners([u, u, 0., 0.])
            .shadow(Vec2::ZERO, u, Color32::from_black_alpha(85))
            .paint(p, Region::new(rect));
        let c = rect.center();
        icon_scaled(p, c - vec2(0., 2. * u), symbol, hue, 0.14 * u);
        text(
            p,
            c + vec2(0., 1.6 * u),
            Align2::CENTER_CENTER,
            name,
            1.6 * u,
            TEXT,
        );
    }
}

fn main() -> Result<(), String> {
    let output = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    let mut gallery = Gallery {
        cover: None,
        choice: 0,
        selected: 2,
        enabled: true,
    };
    let mut frame = 0;
    let options = ritsu_framework::RunOptions::default();
    ritsu_framework::run_with_options(options, move |ctx, _| {
        frame += 1;
        if gallery.cover.is_none() {
            configure(ctx);
            let bytes = include_bytes!("../assets/menu/silk.png");
            let image = image::load_from_memory(bytes)
                .expect("built-in artwork")
                .to_rgba8();
            let size = [image.width() as usize, image.height() as usize];
            let image = ColorImage::from_rgba_unmultiplied(size, &image);
            gallery.cover = Some(ctx.load_texture("cover", image, Default::default()));
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| gallery.show(ui));
        let Some(output) = &output else { return };
        ctx.request_repaint();
        if frame == 30 {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
        let shot = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(shot) = shot {
            let bytes: Vec<_> = shot.pixels.iter().flat_map(|p| p.to_array()).collect();
            let (w, h) = (shot.width() as u32, shot.height() as u32);
            image::save_buffer(output, &bytes, w, h, image::ColorType::Rgba8)
                .expect("write the page");
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    })
}
