//! The skins under the header, the saved versions, and the files that are
//! dropped on the window.
use super::*;
use crate::{
    bench::{Listed, Row},
    skin::Component,
};
use ritsu_framework::ui::kit::{Button, Entry};
use ritsu_lang::count;

const OWNER: &str = "skin-menu";

#[derive(Clone, Debug, PartialEq)]
pub(super) enum List {
    Skins,
    Versions,
}

/// Under the name of a skin.
pub(super) fn note(skin: Option<&Path>, changes: usize) -> String {
    if changes > 0 {
        return count("skin.changes", changes);
    }
    tr(if skin.is_some() {
        "skin.classic"
    } else {
        "skin.built_in"
    })
    .to_owned()
}

/// What an image is, for someone who does not know the names of the files.
pub(super) fn layer(layer: &str) -> &'static str {
    tr(match layer {
        "hitcircle" => "skin.file.hitcircle",
        "hitcircleoverlay" => "skin.file.hitcircleoverlay",
        "approachcircle" => "skin.file.approachcircle",
        "sliderb" => "skin.file.sliderb",
        "sliderb-nd" => "skin.file.sliderb_nd",
        "sliderb-spec" => "skin.file.sliderb_spec",
        "sliderfollowcircle" => "skin.file.sliderfollowcircle",
        "reversearrow" => "skin.file.reversearrow",
        "spinner-background" => "skin.file.spinner_background",
        "spinner-bottom" => "skin.file.spinner_bottom",
        "spinner-glow" => "skin.file.spinner_glow",
        "spinner-circle" => "skin.file.spinner_circle",
        "spinner-middle2" => "skin.file.spinner_middle2",
        "spinner-middle" => "skin.file.spinner_middle",
        "spinner-top" => "skin.file.spinner_top",
        "spinner-approachcircle" => "skin.file.spinner_approachcircle",
        "spinner-metre" => "skin.file.spinner_metre",
        "spinner-rpm" => "skin.file.spinner_rpm",
        "spinner-spin" => "skin.file.spinner_spin",
        "spinner-clear" => "skin.file.spinner_clear",
        "cursor" => "skin.file.cursor",
        "cursormiddle" => "skin.file.cursormiddle",
        "cursortrail" => "skin.file.cursortrail",
        "scorebar-bg" => "skin.file.scorebar_bg",
        "scorebar-colour" => "skin.file.scorebar_colour",
        "scorebar-marker" => "skin.file.scorebar_marker",
        "scorebar-ki" => "skin.file.scorebar_ki",
        "scorebar-kidanger" => "skin.file.scorebar_kidanger",
        "scorebar-kidanger2" => "skin.file.scorebar_kidanger2",
        "hit300" => "skin.file.hit300",
        "hit300g" => "skin.file.hit300g",
        "hit300k" => "skin.file.hit300k",
        "hit100" => "skin.file.hit100",
        "hit100k" => "skin.file.hit100k",
        "hit50" => "skin.file.hit50",
        "hit0" => "skin.file.hit0",
        "followpoint" => "skin.file.followpoint",
        _ => "skin.part.numbers",
    })
}

/// Where a dropped file goes.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Target {
    Image(Component, &'static str),
    Sound(String),
}
pub(super) struct Dropped {
    path: PathBuf,
    sound: bool,
    to: Option<Target>,
}
#[cfg(test)]
impl Dropped {
    pub fn to(&self) -> Option<Target> {
        self.to.clone()
    }
}

fn images() -> impl Iterator<Item = (Component, &'static str)> {
    let all = Category::ALL.into_iter().flat_map(gallery::components);
    all.flat_map(|c| c.layers().iter().map(|layer| (*c, *layer)))
}
/// By its name, as in the folder of a skin.
pub(super) fn target(path: &Path) -> Option<Dropped> {
    let end = path.extension()?.to_str()?.to_lowercase();
    let stem = path.file_stem()?.to_str()?.to_lowercase();
    let sound = matches!(end.as_str(), "wav" | "ogg" | "mp3");
    if !sound && end != "png" {
        return None;
    }
    let to = if sound {
        samples::known(&stem).then_some(Target::Sound(stem))
    } else {
        let stem = stem.trim_end_matches("@2x");
        images()
            .find(|(_, layer)| *layer == stem)
            .map(|(component, layer)| Target::Image(component, layer))
    };
    Some(Dropped {
        path: path.to_owned(),
        sound,
        to,
    })
}

/// Asks where each file goes.
pub(super) fn files(ctx: &Context, u: f32, files: &mut [Dropped], classic: bool) -> Answer {
    let id = Id::new("skin-files");
    let screen = ctx.screen_rect();
    let mut answer = Answer::Waits;
    if escape(ctx, id) {
        answer = Answer::Cancel;
    }
    let images: Vec<_> = images().collect();
    let sounds: Vec<_> = samples::slots().collect();
    let shown = files.len().min(8);
    let height = 13.6 + 5. * shown as f32 + 7.;
    let area = Rect::from_center_size(screen.center(), vec2(76., height) * u);
    Area::new(id)
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .constrain(false)
        .fade_in(false)
        .show(ctx, |ui| {
            ui.allocate_rect(screen, Sense::click());
            ui.painter()
                .rect_filled(screen, 0., Color32::from_black_alpha(150));
            Plate::new(RAISED)
                .rounded(1.2 * u)
                .paint(ui.painter(), Region::new(area));
            let left = area.left() + 2.8 * u;
            let title = Label::new(2.4 * u, TEXT).weight(800);
            let mut y = area.top() + 2.6 * u;
            let name = count("skin.import", files.len());
            title.at(ui.painter(), pos2(left, y), Align2::LEFT_TOP, &name);
            y += 4. * u;
            let note = Label::new(1.65 * u, SECONDARY);
            note.at(
                ui.painter(),
                pos2(left, y),
                Align2::LEFT_TOP,
                tr("skin.import_note"),
            );
            y += 4. * u;
            for (i, file) in files.iter_mut().enumerate().take(shown) {
                let line =
                    Rect::from_min_size(pos2(left, y), vec2(area.width() - 5.6 * u, 4.4 * u));
                y += 5. * u;
                let cell = line.with_min_x(line.center().x);
                let name = file.path.file_name().unwrap_or_default().to_string_lossy();
                let text = Region::new(line.with_max_x(cell.left() - 1.2 * u));
                let label = Label::new(1.65 * u, TEXT);
                label.paint(ui.painter(), text, Align2::LEFT_CENTER, &name);
                let skip = tr("skin.skip").to_owned();
                let names: Vec<String> = if file.sound {
                    sounds.iter().map(|stem| samples::title(stem)).collect()
                } else if classic {
                    let name = |(_, name): &(Component, &'static str)| layer(name).to_owned();
                    images.iter().map(name).collect()
                } else {
                    vec![]
                };
                let options: Vec<_> = std::iter::once(&skip)
                    .chain(&names)
                    .map(String::as_str)
                    .collect();
                let mut now = match &file.to {
                    Some(Target::Sound(stem)) => sounds.iter().position(|s| s == stem),
                    Some(Target::Image(_, name)) if classic => {
                        images.iter().position(|image| image.1 == *name)
                    }
                    _ => None,
                }
                .map_or(0, |at| at + 1);
                Select::new(&options).show(ui, id.with(i), cell, u, &mut now);
                file.to = now.checked_sub(1).map(|at| {
                    if file.sound {
                        Target::Sound(sounds[at].clone())
                    } else {
                        Target::Image(images[at].0, images[at].1)
                    }
                });
            }
            let mut right = area.right() - 2.8 * u;
            let label = Label::new(1.7 * u, TEXT).bold();
            let any = files.iter().any(|file| file.to.is_some());
            for (i, (name, tone, on)) in [
                (tr("bench.cancel"), Tone::Normal, true),
                (tr("skin.import_go"), Tone::Primary, any),
            ]
            .into_iter()
            .enumerate()
            {
                let width = label.measure(ctx, name).x + 4. * u;
                let cell = Rect::from_min_size(
                    pos2(right - width, area.bottom() - 6.6 * u),
                    vec2(width, 4.2 * u),
                );
                right -= width + u;
                let button = Button::new(name, tone).enabled(on);
                if button.show(ui, id.with(("answer", i)), cell, u).clicked {
                    answer = if i == 0 {
                        Answer::Cancel
                    } else {
                        Answer::Chosen(0)
                    };
                }
            }
        });
    answer
}

impl Panel {
    pub(super) fn dropped(&mut self, ctx: &Context, p: &Project<'_>) {
        let files = ctx.input(|i| i.raw.dropped_files.clone());
        if files.is_empty() || self.ask.is_some() {
            return;
        }
        let paths = files.iter().filter_map(|file| file.path.as_deref());
        let mut known: Vec<_> = paths.filter_map(target).collect();
        known.retain(|file| file.sound || p.classic());
        if known.is_empty() {
            self.message = if p.classic() {
                tr("skin.drop").to_owned()
            } else {
                ritsu_lang::fill("skin.drop_sounds", &[("name", &p.skin)])
            };
        } else {
            self.ask = Some(Ask::Files(known));
        }
    }
    pub(super) fn import(&mut self, p: &mut Project<'_>, files: Vec<Dropped>) {
        for file in files {
            match file.to {
                Some(Target::Image(component, layer)) => {
                    self.take_image(p, &file.path, component, layer);
                }
                Some(Target::Sound(stem)) => self.take_file(p, &file.path, &stem),
                None => {}
            }
        }
    }

    pub(super) fn lists(&mut self, ctx: &Context, p: &mut Project<'_>, screen: Rect, u: f32) {
        if let Some(list) = self.picker.clone() {
            let head = Room::new(screen, u).head;
            let mut ui = Ui::new(
                ctx.clone(),
                Id::new("skin-lists"),
                egui::UiBuilder::new().max_rect(screen),
            );
            match list {
                List::Skins => self.skins(&mut ui, p, head, u),
                List::Versions => self.saved(&mut ui, p, head, u),
            }
        }
        self.skin_menu(ctx, p, screen, u);
    }

    fn skins(&mut self, ui: &mut Ui, p: &mut Project<'_>, head: Rect, u: f32) {
        let skins: Vec<_> = std::iter::once(None)
            .chain(p.skins.iter().map(|path| Some(path.as_path())))
            .collect();
        let texts: Vec<_> = skins
            .iter()
            .map(|skin| {
                let name = skin.map_or_else(|| "Argon".into(), crate::skin_name);
                let kept = p.kept.iter().any(|kept| Some(kept.as_path()) == *skin);
                let note = if kept {
                    tr("skin.kept").to_owned()
                } else {
                    note(*skin, 0)
                };
                (name, note)
            })
            .collect();
        let mut rows: Vec<_> = texts
            .iter()
            .zip(&skins)
            .map(|((name, note), skin)| Row {
                icon: drawing::BRUSH,
                name,
                note,
                on: *skin == p.active_skin,
                new: false,
            })
            .collect();
        let mut more = vec![];
        if p.classic() {
            more.push((0, drawing::PLUS, tr("skin.new")));
        }
        more.extend([
            (1, drawing::BOOK, tr("skin.versions")),
            (2, drawing::DOWNLOAD, tr("skin.add_file")),
            (3, drawing::FOLDER, tr("skin.add_folder")),
        ]);
        for (_, icon, name) in &more {
            rows.push(Row {
                icon: *icon,
                name,
                note: "",
                on: false,
                new: true,
            });
        }
        match bench::list(ui, head, u, &rows, tr("skin.list_note")) {
            Listed::Nothing => {}
            Listed::Close => self.picker = None,
            Listed::Pick(i) if i < skins.len() => {
                self.picker = None;
                if skins[i] != p.active_skin {
                    let path = skins[i].map(Path::to_owned).unwrap_or_default();
                    self.leave(p, Way::Skin(path));
                }
            }
            Listed::Pick(i) => {
                self.picker = None;
                match more[i - skins.len()].0 {
                    0 => self.ask = Some(Ask::Skin(String::new())),
                    1 => self.picker = Some(List::Versions),
                    2 => {
                        self.browse_skin = rfd::FileDialog::new()
                            .add_filter("Skin", &["osk", "zip"])
                            .pick_file();
                    }
                    _ => self.browse_skin = rfd::FileDialog::new().pick_folder(),
                }
            }
            Listed::Menu(i, at) if i < skins.len() => {
                self.gallery_menu(ui.ctx(), skins[i], at);
                self.picker = None;
            }
            Listed::Menu(..) => {}
        }
    }
    fn gallery_menu(&mut self, ctx: &Context, skin: Option<&Path>, at: egui::Pos2) {
        let path = skin.map(Path::to_owned).unwrap_or_default();
        ctx.data_mut(|d| d.insert_temp(Id::new(OWNER), path));
        Menu::open(ctx, Id::new(OWNER), at);
    }
    fn skin_menu(&mut self, ctx: &Context, p: &Project<'_>, screen: Rect, u: f32) {
        let Some(path) = ctx.data(|d| d.get_temp::<PathBuf>(Id::new(OWNER))) else {
            return;
        };
        let skin = (!path.as_os_str().is_empty()).then_some(path.as_path());
        let name = skin.map_or_else(|| "Argon".into(), crate::skin_name);
        let open = skin == p.active_skin;
        let kept = p.kept.contains(&path);
        let mut entries = vec![];
        if !open {
            entries.push((0, Entry::new(tr("skin.retouch_this"), drawing::BRUSH)));
        }
        if kept && !open {
            entries.push((1, Entry::new(tr("skin.forget"), drawing::TRASH).danger()));
        }
        if open {
            entries.push((2, Entry::new(tr("skin.versions"), drawing::BOOK)));
        }
        let lines: Vec<_> = entries.iter().map(|entry| entry.1).collect();
        let ui = Ui::new(
            ctx.clone(),
            Id::new(OWNER),
            egui::UiBuilder::new().max_rect(screen),
        );
        match Menu::titled(&ui, Id::new(OWNER), u, &name, &lines).map(|i| entries[i].0) {
            Some(0) => self.leave(p, Way::Skin(path)),
            Some(1) => self.forget = Some(path),
            Some(_) => self.picker = Some(List::Versions),
            None => {}
        }
    }

    /// The versions that were kept, and where the rest of the skin comes from.
    fn saved(&mut self, ui: &mut Ui, p: &mut Project<'_>, head: Rect, u: f32) {
        let names: Vec<_> = self.versions.keys().cloned().collect();
        let mut rows: Vec<_> = names
            .iter()
            .map(|name| Row {
                icon: drawing::BOOK,
                name,
                note: tr("skin.version_of"),
                on: self.versions[name].0 == *p.sources,
                new: false,
            })
            .collect();
        let file = |path: &Option<PathBuf>| {
            let name = path.as_ref().and_then(|path| path.file_name());
            name.map(|name| name.to_string_lossy().into_owned())
        };
        let none = || tr("skin.none").to_owned();
        let layout = file(&p.sources.layout).unwrap_or_else(none);
        let retouches = file(&p.sources.retouches).unwrap_or_else(none);
        let prefer = tr(if p.sources.prefer_skin {
            "skin.on"
        } else {
            "skin.off"
        });
        for (icon, name, note) in [
            (drawing::PLUS, tr("skin.version"), ""),
            (drawing::LAYOUT, tr("skin.layout"), layout.as_str()),
            (drawing::LAYOUT, tr("skin.prefer"), prefer),
            (drawing::BRUSH, tr("skin.retouches"), retouches.as_str()),
        ] {
            rows.push(Row {
                icon,
                name,
                note,
                on: false,
                new: true,
            });
        }
        match bench::list(ui, head, u, &rows, tr("skin.versions_note")) {
            Listed::Nothing | Listed::Menu(..) => {}
            Listed::Close => self.picker = None,
            Listed::Pick(i) if i < names.len() => {
                self.picker = None;
                let (sources, recipe) = self.versions[&names[i]].clone();
                if recipe.is_some() && p.editor.is_none() {
                    self.message = tr("skin.version_lost").to_owned();
                } else if let Err(why) = (Snapshot { sources, recipe }).apply(p) {
                    self.message = why;
                } else {
                    self.changed();
                }
            }
            Listed::Pick(i) => {
                // A file that is there goes away, or one is chosen.
                let toggle = |path: &mut Option<PathBuf>| {
                    *path = if path.is_some() {
                        None
                    } else {
                        rfd::FileDialog::new()
                            .add_filter("JSON", &["json"])
                            .pick_file()
                    };
                };
                match i - names.len() {
                    0 => {
                        self.picker = None;
                        self.ask = Some(Ask::Version(String::new()));
                    }
                    1 => toggle(&mut p.sources.layout),
                    2 => p.sources.prefer_skin = !p.sources.prefer_skin,
                    _ => toggle(&mut p.sources.retouches),
                }
            }
        }
    }
}
