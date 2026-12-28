//! The beatmap editor: the drafts, the one that is open, and the generator.
//! Files, music and playtests belong to the program that shows it.
mod curve;
mod desk;
mod document;
mod drafts;
mod inspector;
mod mapper;
#[cfg(test)]
mod tests;

use crate::{
    bench::{self, Answer, Column, History, Question},
    footer::{self, Tile},
    theme::*,
};
pub use document::{Document, META, Note, STATS};
use egui::{
    Align2, Area, Color32, Context, CursorIcon, Id, Key, Modifiers, Order, Rect, Sense, Stroke, Ui,
    pos2, vec2,
};
pub use mapper::{MODELS, MODES, Mapper, Parameters, State};
use ritsu_framework::ui::{
    Grid, Label, Panel, Region,
    drawing::{self, Drawing},
    escape,
    kit::{self, Button, Choice, Field, Kind as Tone, Menu, Scroll, Slider, Switch},
    press_with,
};
use ritsu_lang::{count, fill, tr};
use std::sync::Arc;

/// A draft while it is edited.
pub struct Sheet {
    pub doc: Document,
    saved: Option<Document>,
    /// In milliseconds.
    pub cursor: i32,
    pub duration: i32,
    /// Parts of a beat.
    pub divisor: i32,
    pub selected: Option<usize>,
    /// Kind of what a click adds. 0 only selects.
    pub tool: u32,
    /// Of the column on the right.
    tab: usize,
    history: History<Document>,
}
impl Sheet {
    /// `kept` is false until it was saved once.
    pub fn new(doc: Document, kept: bool) -> Self {
        let end = doc.notes.last().map_or(0, Note::end);
        Self {
            saved: kept.then(|| doc.clone()),
            duration: end.saturating_add(5000).max(180_000),
            doc,
            cursor: 0,
            divisor: 4,
            selected: None,
            tool: 1,
            tab: 0,
            history: History::default(),
        }
    }
    pub fn changed(&self) -> bool {
        self.saved.as_ref() != Some(&self.doc)
    }
    pub fn kept(&mut self) {
        self.saved = Some(self.doc.clone());
    }
    /// The closest mark of the beat, or the ones around it.
    pub fn snap(&self, t: i32, step: i32) -> i32 {
        let (_, offset, beat) = self.doc.beat(t);
        let unit = beat / f64::from(self.divisor);
        let mark = ((f64::from(t) - offset) / unit).round() + f64::from(step);
        (offset + mark * unit).round().max(0.) as i32
    }
    pub fn turn(&mut self, redo: bool) {
        let done = if redo {
            self.history.redo(&mut self.doc)
        } else {
            self.history.undo(&mut self.doc)
        };
        if done {
            self.selected = None;
        }
    }
    /// Another time for the music.
    fn seek(&mut self, t: i32) -> Do {
        self.cursor = t.clamp(0, self.duration);
        Do::Stop
    }
    fn remove(&mut self, index: usize) {
        Arc::make_mut(&mut self.doc.notes).remove(index);
        self.selected = None;
    }
    /// Keeps them in the order of time.
    fn put(&mut self, note: Note) {
        let notes = Arc::make_mut(&mut self.doc.notes);
        let index = notes.partition_point(|other| other.time <= note.time);
        notes.insert(index, note);
        self.selected = Some(index);
    }
}

/// One of the saved drafts.
pub struct Row {
    pub title: String,
    pub artist: String,
    pub version: String,
    /// None for one that cannot be read.
    pub objects: Option<usize>,
}

/// What the editor needs from the program.
pub struct Around<'a> {
    pub drafts: &'a [Row],
    pub sheet: Option<&'a mut Sheet>,
    pub playing: bool,
    /// The beatmap that can be copied.
    pub selected: Option<String>,
    /// Open over the drafts.
    pub mapper: Option<&'a mut Mapper>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Do {
    #[default]
    None,
    Back,
    New,
    Fork,
    Open(usize),
    Save,
    SaveAndClose,
    Close,
    Export,
    Test,
    Play,
    /// The music has to start from another place.
    Stop,
    OpenMapper,
    CloseMapper,
    ChooseSong,
    Install,
    Generate,
    Cancel,
    Import,
}

#[derive(Default)]
pub struct Screen {
    asking: bool,
    said: Option<(String, f64)>,
    /// Said from the next frame.
    pub message: String,
}

impl Screen {
    pub fn show(&mut self, ctx: &Context, mut around: Around<'_>) -> Do {
        let screen = ctx.screen_rect();
        let u = Grid::new(screen).unit;
        let id = Id::new("editor");
        let back = escape(ctx, id.with("escape"));
        let mut asked = Do::None;
        Area::new(id)
            .order(Order::Middle)
            .fixed_pos(screen.min)
            .constrain(false)
            .default_size(screen.size())
            .fade_in(false)
            .sense(Sense::hover())
            .show(ctx, |ui| {
                ui.set_min_size(screen.size());
                ui.set_clip_rect(screen);
                ui.painter().rect_filled(screen, 0., BACKGROUND);
                asked = if let Some(mapper) = around.mapper.as_deref_mut() {
                    mapper.show(ui, screen, u)
                } else if let Some(sheet) = around.sheet.as_deref_mut() {
                    self.desk(ui, sheet, around.playing, screen, u)
                } else {
                    self.drafts(ui, &around, screen, u)
                };
            });
        if back {
            asked = Do::Back;
        }
        if asked == Do::Back {
            asked = self.leave(&around);
        }
        if self.asking && asked == Do::None {
            asked = self.question(ctx, u);
        }
        self.notice(ctx, screen, u);
        asked
    }

    fn leave(&mut self, around: &Around<'_>) -> Do {
        if around.mapper.is_some() {
            return Do::CloseMapper;
        }
        match &around.sheet {
            None => Do::Back,
            Some(sheet) if sheet.changed() => {
                self.asking = true;
                Do::Stop
            }
            Some(_) => Do::Close,
        }
    }
    fn question(&mut self, ctx: &Context, u: f32) -> Do {
        let question = Question {
            title: tr("editor.leave"),
            note: tr("bench.leave_note"),
            text: None,
            buttons: &[
                (tr("bench.save"), Tone::Primary),
                (tr("bench.discard"), Tone::Danger),
                (tr("bench.cancel"), Tone::Normal),
            ],
        };
        match question.show(ctx, u) {
            Answer::Waits => return Do::None,
            Answer::Chosen(0) => {
                self.asking = false;
                return Do::SaveAndClose;
            }
            Answer::Chosen(1) => {
                self.asking = false;
                return Do::Close;
            }
            _ => self.asking = false,
        }
        Do::None
    }
    fn notice(&mut self, ctx: &Context, screen: Rect, u: f32) {
        let now = ctx.input(|i| i.time);
        if !self.message.is_empty() {
            self.said = Some((std::mem::take(&mut self.message), now + 6.));
        }
        if self.said.as_ref().is_some_and(|said| now >= said.1) {
            self.said = None;
        }
        if let Some((text, until)) = &self.said {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(until - now));
            bench::notice(ctx, screen, u, text);
        }
    }
}

/// The name of the page, with what it is about under it.
fn header(ui: &Ui, area: Rect, u: f32, icon: Drawing, name: &str, note: &str) {
    let p = ui.painter();
    icon.paint(
        p,
        pos2(area.left() + 4. * u, area.center().y),
        2.8 * u,
        LILAC,
        0.,
    );
    let text = area.with_min_x(area.left() + 7. * u);
    let up = Region::new(text.with_max_y(text.center().y + 0.4 * u));
    let title = Label::new(2.2 * u, TEXT).weight(800);
    title.paint(p, up, Align2::LEFT_BOTTOM, name);
    let down = Region::new(text.with_min_y(text.center().y + 0.6 * u));
    let small = Label::new(1.5 * u, SECONDARY);
    small.paint(p, down, Align2::LEFT_TOP, note);
}
