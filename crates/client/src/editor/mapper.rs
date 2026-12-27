//! Mapperatorinator, by OliBomby: a beatmap made by this computer from a song.
use super::*;
use egui::UiBuilder;
use std::path::PathBuf;

pub const MODES: [&str; 4] = ["osu!", "taiko", "catch", "mania"];
pub const MODELS: [&str; 3] = ["v32", "v32-mini", "v31"];

#[derive(Clone)]
pub struct Parameters {
    pub mode: usize,
    pub model: usize,
    pub stars: f32,
    pub keys: u8,
    pub seed: Option<u32>,
    pub year: Option<u16>,
    pub hitsounds: bool,
    pub timing: bool,
}
impl Default for Parameters {
    fn default() -> Self {
        Self {
            mode: 0,
            model: 0,
            stars: 5.,
            keys: 4,
            seed: None,
            year: None,
            hitsounds: true,
            timing: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// It has to be downloaded first.
    #[default]
    Missing,
    Ready,
    Working,
}

#[derive(Default)]
pub struct Mapper {
    pub state: State,
    pub status: String,
    pub audio: Option<PathBuf>,
    /// The last beatmap it made.
    pub output: Option<PathBuf>,
    pub params: Parameters,
    /// The models may be downloaded this time.
    pub models: bool,
}

impl Mapper {
    pub(super) fn show(&mut self, ui: &mut Ui, screen: Rect, u: f32) -> Do {
        let head = screen.with_max_y(screen.top() + bench::HEAD * u);
        header(
            ui,
            head,
            u,
            drawing::WAND,
            "Mapperatorinator",
            tr("mapper.note"),
        );
        let width = (64. * u).min(screen.width() - 6. * u);
        let view = Rect::from_min_max(
            pos2(screen.center().x - width * 0.5, head.bottom()),
            pos2(screen.center().x + width * 0.5, screen.bottom() - 9.6 * u),
        );
        let id = Id::new(("mapper", self.state as u8));
        let mut scroll = Scroll::load(ui, id);
        let known = id.with("height");
        let content = ui.data(|d| d.get_temp::<f32>(known)).unwrap_or(0.);
        scroll.update(ui, id, view, content * u, u);
        let mut inner = ui.new_child(UiBuilder::new().max_rect(view));
        inner.set_clip_rect(view);
        let top = view.top() - scroll.offset();
        let mut column = Column {
            left: view.left(),
            width: view.width(),
            y: top + 2. * u,
            u,
        };
        let mut asked = match self.state {
            State::Missing => self.missing(&mut inner, &mut column),
            State::Working => self.working(&mut inner, &mut column),
            State::Ready => self.ready(&mut inner, &mut column),
        };
        ui.data_mut(|d| d.insert_temp(known, (column.y - top) / u + 2.));
        scroll.save(ui, id);
        footer::bar(ui, screen, u);
        if footer::back(ui, Id::new("mapper-back"), footer::back_place(screen, u), u) {
            asked = Do::Back;
        }
        asked
    }

    fn say(&self, ui: &Ui, column: &mut Column) {
        if !self.status.is_empty() {
            for line in self.status.lines().take(12) {
                column.note(ui, line);
            }
        }
    }
    fn missing(&self, ui: &mut Ui, column: &mut Column) -> Do {
        column.title(ui, tr("mapper.missing"));
        column.note(ui, tr("mapper.missing_note"));
        self.say(ui, column);
        let button = Button::new(tr("mapper.install"), Tone::Primary);
        let cell = column.next(4.2, 0.6);
        if button
            .show(ui, Id::new("mapper-install"), cell, column.u)
            .clicked
        {
            return Do::Install;
        }
        Do::None
    }
    fn working(&self, ui: &mut Ui, column: &mut Column) -> Do {
        let u = column.u;
        column.title(ui, tr("mapper.working"));
        self.say(ui, column);
        let cell = column.next(4., 1.4);
        let place = Rect::from_center_size(cell.center(), vec2(3.4, 3.4) * u);
        egui::Spinner::new().color(PINK).paint_at(ui, place);
        let button = Button::new(tr("bench.cancel"), Tone::Normal);
        let cell = column.next(4.2, 0.6);
        if button.show(ui, Id::new("mapper-cancel"), cell, u).clicked {
            return Do::Cancel;
        }
        Do::None
    }

    fn ready(&mut self, ui: &mut Ui, column: &mut Column) -> Do {
        let u = column.u;
        let mut asked = Do::None;
        self.say(ui, column);
        if let Some(path) = &self.output {
            column.title(ui, tr("mapper.made"));
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            column.note(ui, &name);
            let button = Button::new(tr("mapper.import"), Tone::Primary);
            let cell = column.next(4.2, 2.);
            if button.show(ui, Id::new("mapper-import"), cell, u).clicked {
                asked = Do::Import;
            }
        }
        column.title(ui, tr("mapper.song"));
        let cell = column.next(5.8, 1.6);
        let inner = kit::row(ui, Id::new("mapper-song"), cell, u, "").rect;
        let text = tr("skin.choose");
        let wide = Label::new(1.7 * u, TEXT).bold().measure(ui.ctx(), text).x + 3. * u;
        let place = Rect::from_center_size(
            pos2(inner.right() - wide * 0.5, cell.center().y),
            vec2(wide, 3.8 * u),
        );
        let button = Button::new(text, Tone::Normal);
        if button.show(ui, Id::new("mapper-choose"), place, u).clicked {
            asked = Do::ChooseSong;
        }
        let name = match &self.audio {
            Some(path) => path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            None => tr("mapper.no_song").to_owned(),
        };
        let left = Region::new(Rect::from_min_max(
            pos2(cell.left() + 1.6 * u, cell.top()),
            pos2(place.left() - u, cell.bottom()),
        ));
        Label::new(1.7 * u, TEXT).paint(ui.painter(), left, Align2::LEFT_CENTER, &name);

        column.title(ui, tr("mapper.beatmap"));
        let p = &mut self.params;
        let part = |ui: &Ui, column: &mut Column, name: &str, options: &[&str], now: &mut usize| {
            let line = column.next(4.8, 0.6);
            let label = Label::new(1.7 * u, TEXT);
            label.paint(ui.painter(), Region::new(line), Align2::LEFT_CENTER, name);
            let cell = line
                .with_min_x(line.left() + line.width() * 0.4)
                .shrink2(vec2(0., 0.5 * u));
            Choice::new(options).show(ui, Id::new(("mapper", name)), cell, u, now);
        };
        part(ui, column, tr("mapper.mode"), &MODES, &mut p.mode);
        part(ui, column, tr("mapper.model"), &MODELS, &mut p.model);
        let slide =
            |ui: &Ui, column: &mut Column, slider: Slider<'_>, id: &str, value: &mut f64| {
                slider.show(
                    ui,
                    Id::new(("mapper-slider", id)),
                    column.next(5.4, 0.6),
                    u,
                    value,
                )
            };
        let mut stars = f64::from(p.stars);
        let slider = Slider::new(tr("mapper.stars"), 0.5, 12., 0.1)
            .decimals(1)
            .usual(5.);
        if slide(ui, column, slider, "stars", &mut stars) {
            p.stars = stars as f32;
        }
        if p.mode == 3 {
            let mut keys = f64::from(p.keys);
            let slider = Slider::new(tr("mapper.keys"), 1., 10., 1.).usual(4.);
            if slide(ui, column, slider, "keys", &mut keys) {
                p.keys = keys as u8;
            }
        }
        let flag = |ui: &Ui, column: &mut Column, name: &'static str, tip, value: &mut bool| {
            let switch = Switch::new(tr(name)).tip(tip);
            switch.show(ui, Id::new(name), column.next(4.8, 0.6), u, value)
        };
        flag(ui, column, "mapper.hitsounds", "", &mut p.hitsounds);
        flag(
            ui,
            column,
            "mapper.timing",
            tr("mapper.timing_tip"),
            &mut p.timing,
        );
        let mut own = p.seed.is_some();
        if flag(ui, column, "mapper.seed", tr("mapper.seed_tip"), &mut own) {
            p.seed = own.then_some(0);
        }
        if let Some(seed) = &mut p.seed {
            let mut now = f64::from(*seed);
            let slider = Slider::new(tr("mapper.seed_value"), 0., f64::from(u32::MAX), 1.);
            if slide(ui, column, slider, "seed", &mut now) {
                *seed = now as u32;
            }
        }
        let mut own = p.year.is_some();
        if flag(ui, column, "mapper.year", tr("mapper.year_tip"), &mut own) {
            p.year = own.then_some(2023);
        }
        if let Some(year) = &mut p.year {
            let most = if p.model == 2 { 2023 } else { 2024 };
            *year = (*year).min(most);
            let mut now = f64::from(*year);
            let slider = Slider::new(tr("mapper.year_value"), 2007., f64::from(most), 1.);
            if slide(ui, column, slider, "year", &mut now) {
                *year = now as u16;
            }
        }
        column.y += 1.4 * u;
        column.title(ui, tr("mapper.start"));
        flag(
            ui,
            column,
            "mapper.models",
            tr("mapper.models_tip"),
            &mut self.models,
        );
        let name = tr(if self.models {
            "mapper.go_download"
        } else {
            "mapper.go"
        });
        let button = Button::new(name, Tone::Primary).enabled(self.audio.is_some());
        let cell = column.next(4.2, 0.6);
        if button.show(ui, Id::new("mapper-go"), cell, u).clicked {
            asked = Do::Generate;
        }
        asked
    }
}
