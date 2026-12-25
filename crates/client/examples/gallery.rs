//! Shared components on one page, to compare with the approved 4.0 preview.
//!
//! cargo run --release -p ritsu-client --example gallery
//! Set RITSU_RENDERER=dx11 or auto to choose the renderer. A PNG path saves the
//! page and quits. After it, "list", "typing" or "focus" opens that state first.
use egui::{
    Align2, Color32, ColorImage, Context, Event, Id, Key, Modifiers, Pos2, Rect, TextureHandle, Ui,
    Vec2, ViewportCommand, pos2, vec2,
};
use ritsu_client::map_panel::{self, Difficulty, Group, Set, Shape, star_spectrum};
use ritsu_contracts::profiles::Ruleset;
use ritsu_framework::ui::{
    Gradient, Grid, Label, Panel, Picture, Press, Region,
    colors::*,
    controls::{Icon, icon_scaled},
    kit::{Button, Choice, Kind, List, Range, Select, Slider, Switch, tip},
    motion,
    paint::{backdrop, configure},
    press,
};

struct Gallery {
    cover: Option<TextureHandle>,
    shape: usize,
    sort: usize,
    selected: usize,
    open: usize,
    queued: usize,
    vsync: bool,
    reduce: bool,
    dim: f64,
    tablet: f64,
    speed: f64,
    stars: [f64; 2],
}

fn label(ui: &Ui, at: Pos2, value: &str, size: f32, color: Color32) {
    Label::new(size, color).at(ui.painter(), at, Align2::LEFT_CENTER, value);
}

fn title(ui: &Ui, at: Pos2, value: &str, size: f32) {
    Label::new(size, TEXT)
        .bold()
        .at(ui.painter(), at, Align2::LEFT_CENTER, value);
}

fn text(p: &egui::Painter, at: Pos2, align: Align2, value: &str, size: f32, color: Color32) {
    Label::new(size, color).bold().at(p, at, align, value);
}

fn hit(ui: &Ui, id: &str, panel: Panel, rect: Rect) -> Press {
    press(ui, Id::new(id), &panel, rect)
}

const SONGS: [(&str, &str, &str); 5] = [
    ("Red Marble", "Insane", "3:42"),
    ("終電の海", "Extra", "4:21"),
    (
        "The Long Way Home (feat. everyone we met on the road)",
        "Hard",
        "3:07",
    ),
    ("Kaleido Rain", "Normal", "2:58"),
    ("Umbrella Season", "Expert", "5:16"),
];

impl Gallery {
    fn show(&mut self, ui: &mut Ui) {
        motion::set_reduced(ui.ctx(), self.reduce);
        let screen = ui.max_rect();
        let g = Grid::new(screen);
        backdrop(ui.painter(), screen);
        title(ui, g.at(4., 5.), "Components", 3. * g.unit);
        self.controls(ui, g);
        self.maps(ui, g, 67., Shape::Slanted);
        self.maps(ui, g, 119., Shape::Classic);
        self.queue(ui, g);
        footer(ui, g, screen);
    }

    fn controls(&mut self, ui: &Ui, g: Grid) {
        let u = g.unit;
        let section = |y: f32, name: &str| label(ui, g.at(4., y), name, 1.5 * u, SECONDARY);
        section(11., "Buttons");
        let kinds = [Kind::Normal, Kind::Primary, Kind::Danger, Kind::Normal];
        let names = ["Normal", "Primary", "Delete", "Unavailable"];
        for (i, (name, kind)) in names.into_iter().zip(kinds).enumerate() {
            let rect = g.rect(4. + 14.2 * i as f32, 13., 13.4, 4.4);
            let hit = Button::new(name, kind)
                .enabled(i < 3)
                .show(ui, Id::new(name), rect, u);
            if i == 3 {
                tip(ui, &hit, u, "A button that cannot be used says why here");
            }
        }

        section(20.5, "Choices and list");
        let shapes = ["Slanted", "Classic", "Compact"];
        let rect = g.rect(4., 22.5, 33., 4.4);
        Choice::new(&shapes).show(ui, Id::new("shape"), rect, u, &mut self.shape);
        let sorts = [
            "Title",
            "Artist",
            "Star rating",
            "Length",
            "Last played",
            "Date added",
        ];
        let rect = g.rect(39., 22.5, 21., 4.4);
        Select::new(&sorts)
            .disabled(&[4])
            .show(ui, Id::new("sort"), rect, u, &mut self.sort);

        section(30., "Settings");
        let row = |y: f32, h: f32| g.rect(4., y, 56., h);
        Switch::new("Vertical sync").usual(false).show(
            ui,
            Id::new("vsync"),
            row(32., 5.),
            u,
            &mut self.vsync,
        );
        Switch::new("Reduce animations").usual(false).show(
            ui,
            Id::new("reduce"),
            row(37.6, 5.),
            u,
            &mut self.reduce,
        );
        Slider::new("Background dim", 0., 1., 0.01)
            .percent()
            .usual(0.7)
            .show(ui, Id::new("dim"), row(43.2, 6.2), u, &mut self.dim);
        Slider::new("Tablet area width", 1., 152., 0.5)
            .decimals(2)
            .suffix(" mm")
            .usual(152.)
            .show(ui, Id::new("tablet"), row(50., 6.2), u, &mut self.tablet);
        Slider::new("Speed", 0.5, 2., 0.05)
            .decimals(2)
            .suffix("x")
            .usual(1.)
            .log()
            .show(ui, Id::new("speed"), row(56.8, 3.8), u, &mut self.speed);

        section(64., "Star rating");
        let rect = g.rect(4., 66., 56., 3.2);
        Range::new(0., 10., 0.1, &star_spectrum())
            .decimals(1)
            .endless()
            .show(ui, Id::new("stars"), rect, u, &mut self.stars);

        section(73., "Mods");
        let hues = [
            Color32::from_rgb(255, 102, 102),
            Color32::from_rgb(255, 178, 102),
            Color32::from_rgb(178, 255, 102),
        ];
        for (i, (name, hue)) in [("HD", 1), ("HR", 0), ("DT", 0), ("EZ", 2)]
            .into_iter()
            .enumerate()
        {
            let chip = g.rect(4. + 5. * i as f32, 75., 4.4, 2.4);
            let p = ui.painter();
            Panel::new(hues[hue])
                .slanted()
                .rounded(0.6 * u)
                .paint(p, Region::new(chip));
            text(p, chip.center(), Align2::CENTER_CENTER, name, 1.4 * u, INK);
        }
    }

    fn maps(&mut self, ui: &Ui, g: Grid, x: f32, shape: Shape) {
        let u = g.unit;
        let id = |name: &str| Id::new((name, x as u32));
        let name = format!("{shape:?}");
        label(ui, g.at(x, 11.), &name, 1.5 * u, SECONDARY);
        let cover = self.cover.as_ref().map(|c| (c.id(), c.size_vec2()));
        let sets = [
            ("Umbrella Season", "mizu/iro", Some(1)),
            ("終電の海", "夜行列車", Some(4)),
        ];
        let mut y = 13.;
        shape.group(
            ui,
            id("group"),
            g.rect(x, y, 48., map_panel::GROUP),
            u,
            true,
            &Group {
                name: "4 to 5 stars",
                sets: 128,
            },
        );
        y += map_panel::GROUP + 0.8;
        let levels = [
            ("Easy", "mizu", Ruleset::Osu, 1.6, Some("SS")),
            ("Kiki's Oni", "Kiki", Ruleset::Taiko, 3.5, None),
            ("Insane", "Aoi", Ruleset::Catch, 4.6, Some("A")),
            ("Last Stop", "Aoi", Ruleset::Mania, 7.42, None),
        ];
        let stars = levels.map(|l| l.3);
        for (i, (title, artist, status)) in sets.into_iter().enumerate() {
            let set = Set {
                title,
                artist,
                status,
                stars: &stars,
                cover,
                alone: None,
            };
            let rect = g.rect(x, y, 48., map_panel::SET);
            let hit = shape.set(ui, id(title), rect, u, self.open == i, &set);
            if hit.clicked {
                self.open = i;
            }
            y += map_panel::SET + 1.;
        }
        for (i, (name, mapper, mode, stars, grade)) in levels.into_iter().enumerate() {
            let map = Difficulty {
                name,
                mapper,
                mode,
                stars: Some(stars),
                grade,
            };
            let rect = g.rect(x + 3., y, 45., map_panel::DIFFICULTY);
            let hit = shape.difficulty(ui, id(name), rect, u, self.selected == i, &map);
            if hit.clicked {
                self.selected = i;
            }
            y += map_panel::DIFFICULTY + 0.7;
        }
    }

    fn queue(&mut self, ui: &mut Ui, g: Grid) {
        let u = g.unit;
        let panel = g.rect(67., 62., 56., 34.);
        Panel::new(BACKGROUND)
            .rounded(1.4 * u)
            .shadow(vec2(0., 1.2 * u), 3.6 * u, Color32::from_black_alpha(170))
            .paint(ui.painter(), Region::new(panel));
        title(ui, g.at(70., 65.5), "Play queue", 2.2 * u);
        label(ui, g.at(83., 65.6), "40 maps", 1.5 * u, SECONDARY);
        let cover = self.cover.clone();
        List::new(40, 6.2 * u, 0.7 * u).show(
            ui,
            Id::new("queue"),
            g.rect(69.5, 68.5, 51., 20.),
            u,
            &mut self.queued,
            |ui, row, item| {
                let p = ui.painter();
                let fill = if item.hovered { RAISED } else { SURFACE };
                let mut shape = Panel::new(fill).rounded(0.9 * u);
                if item.selected {
                    shape = shape.border(0.25 * u, PINK);
                }
                shape.paint(p, Region::new(row));
                if let Some(cover) = &cover {
                    let at = row.min + vec2(4.4, 0.8) * u;
                    Panel::new(RAISED)
                        .rounded(0.7 * u)
                        .picture(Picture {
                            texture: cover.id(),
                            size: cover.size_vec2(),
                            tint: Gradient::horizontal(Color32::WHITE, Color32::WHITE),
                        })
                        .paint(p, Region::new(Rect::from_min_size(at, vec2(7.6, 4.6) * u)));
                }
                let (name, level, time) = SONGS[item.index % SONGS.len()];
                let y = row.center().y;
                let number = (item.index + 1).to_string();
                label(
                    ui,
                    pos2(row.left() + 1.4 * u, y),
                    &number,
                    1.6 * u,
                    SECONDARY,
                );
                let cell = Rect::from_min_max(
                    pos2(row.left() + 13.4 * u, row.top()),
                    pos2(row.right() - 8. * u, y + 0.9 * u),
                );
                Label::new(1.8 * u, TEXT).bold().paint(
                    p,
                    Region::new(cell),
                    Align2::LEFT_CENTER,
                    name,
                );
                let at = pos2(row.left() + 13.4 * u, y + 1.5 * u);
                label(ui, at, level, 1.4 * u, SECONDARY);
                let time_cell =
                    Rect::from_center_size(pos2(row.right() - 4. * u, y), vec2(6., 3.) * u);
                Label::new(1.5 * u, SECONDARY).tabular().paint(
                    p,
                    Region::new(time_cell),
                    Align2::CENTER_CENTER,
                    time,
                );
            },
        );
        let blue = Color32::from_rgb(102, 204, 255);
        Button::new("Start queue", Kind::Primary)
            .color(blue, Color32::from_rgb(6, 32, 44))
            .slanted()
            .show(ui, Id::new("start"), g.rect(69.5, 90.2, 51., 4.2), u);
    }
}

/// Opens one state for a capture, through the same path as the keyboard.
fn stage(ctx: &Context, state: Option<&str>, frame: u32) {
    let id = match state {
        Some("list") => "sort",
        Some("typing") => "tablet",
        Some("focus") => "dim",
        _ => return,
    };
    let key = |key| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    if frame == 6 {
        ctx.memory_mut(|m| m.request_focus(Id::new(id)));
        ctx.input_mut(|i| i.events.push(key(Key::Tab)));
    }
    if frame == 9 && id != "dim" {
        ctx.input_mut(|i| i.events.push(key(Key::Enter)));
    }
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
    let hit_back = hit(ui, "Back", shape, back);
    let t = hit_back.hover;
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
    hit_back.ring(p, shape, back, u);
    tip(ui, &hit_back, u, "Escape goes back too");
    let modules = [
        ("Queue", Icon::List, Color32::from_rgb(255, 217, 102)),
        ("Library", Icon::Library, Color32::from_rgb(255, 154, 118)),
        ("Edit", Icon::Layers, LILAC),
    ];
    for (i, (name, symbol, hue)) in modules.into_iter().enumerate() {
        let x = g.at(31. + 15.4 * i as f32, 0.).x;
        let shape = Panel::new(RAISED).slanted().corners([u, u, 0., 0.]);
        let full = Rect::from_min_max(pos2(x, bottom - 9.2 * u), pos2(x + 16.4 * u, bottom));
        let t = hit(ui, name, shape, full).hover;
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
        shape: 0,
        sort: 2,
        selected: 2,
        open: 1,
        queued: 0,
        vsync: true,
        reduce: false,
        dim: 0.7,
        tablet: 76.25,
        speed: 1.,
        stars: [2.3, 7.],
    };
    let state = std::env::args().nth(2);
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
        stage(ctx, state.as_deref(), frame);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| gallery.show(ui));
        let Some(output) = &output else { return };
        ctx.request_repaint();
        if frame == 40 {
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
