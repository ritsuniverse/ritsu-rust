//! What can be typed: the object, the tempo, and what the beatmap is.
use super::*;
use egui::UiBuilder;

const STAT_NAMES: [&str; 6] = [
    "editor.stat.hp",
    "editor.stat.cs",
    "editor.stat.od",
    "editor.stat.ar",
    "editor.stat.velocity",
    "editor.stat.ticks",
];
const META_NAMES: [&str; 8] = [
    "editor.meta.title",
    "editor.meta.artist",
    "editor.meta.creator",
    "editor.meta.version",
    "editor.meta.source",
    "editor.meta.tags",
    "editor.meta.title_unicode",
    "editor.meta.artist_unicode",
];

impl Sheet {
    pub(super) fn inspector(&mut self, ui: &mut Ui, area: Rect, u: f32) {
        let area = area.shrink2(vec2(1.6 * u, 0.));
        let tabs = [tr("editor.object"), tr("editor.timing"), tr("editor.song")];
        let cell = Rect::from_min_size(area.min + vec2(0., 1.2 * u), vec2(area.width(), 3.8 * u));
        Choice::new(&tabs).show(ui, Id::new("editor-tab"), cell, u, &mut self.tab);
        let view = area.with_min_y(cell.bottom() + 1.2 * u);
        let id = Id::new(("editor-column", self.tab));
        let mut scroll = Scroll::load(ui, id);
        let known = id.with("height");
        let content = ui.data(|d| d.get_temp::<f32>(known)).unwrap_or(0.);
        let around = view.with_max_x(view.right() + 1.2 * u);
        scroll.update(ui, id, around, content * u, u);
        let mut inner = ui.new_child(UiBuilder::new().max_rect(view));
        inner.set_clip_rect(view);
        let ui = &mut inner;
        let top = view.top() - scroll.offset();
        let mut column = Column {
            left: view.left(),
            width: view.width(),
            y: top + 0.6 * u,
            u,
        };
        match self.tab {
            0 => self.object(ui, &mut column),
            1 => self.timing(ui, &mut column),
            _ => self.song(ui, &mut column),
        }
        ui.data_mut(|d| d.insert_temp(known, (column.y - top) / u + 2.));
        scroll.save(ui, id);
    }

    fn object(&mut self, ui: &mut Ui, column: &mut Column) {
        let Some(index) = self.selected.filter(|i| *i < self.doc.notes.len()) else {
            self.selected = None;
            return column.note(ui, tr("editor.no_object"));
        };
        let u = column.u;
        let mut note = self.doc.notes[index].clone();
        let name = tr(match note.kind & 11 {
            2 => "editor.slider",
            8 => "editor.spinner",
            _ => "editor.circle",
        });
        column.title(ui, &format!("{name} {}", index + 1));
        let end = f64::from(self.duration);
        let slide =
            |ui: &Ui, column: &mut Column, key: &str, name, range: [f64; 2], value: &mut i32| {
                let mut now = f64::from(*value);
                let slider = Slider::new(name, range[0], range[1], 1.);
                let slider = if key == "time" || key == "end" {
                    slider.suffix(" ms")
                } else {
                    slider
                };
                let id = Id::new(("editor-object", key));
                let done = slider.show(ui, id, column.next(5.4, 0.6), u, &mut now);
                if done {
                    *value = now.round() as i32;
                }
                done
            };
        let mut time = note.time;
        if slide(ui, column, "time", tr("editor.time"), [0., end], &mut time) {
            note.retime(time);
        }
        if note.kind & 8 != 0 {
            let mut last = note.end();
            let range = [
                f64::from(note.time) + 1.,
                end.max(f64::from(note.time) + 2.),
            ];
            if slide(ui, column, "end", tr("editor.end"), range, &mut last) {
                note.set_end(last.max(note.time.saturating_add(1)));
            }
        } else {
            let (mut x, mut y) = (note.x, note.y);
            let mut moved = slide(ui, column, "x", "X", [0., 512.], &mut x);
            moved |= slide(ui, column, "y", "Y", [0., 384.], &mut y);
            if moved {
                note.move_to(x, y);
            }
        }
        if let Some((mut x, mut y, mut spans)) = note.line() {
            let mut moved = slide(ui, column, "tail-x", tr("editor.end_x"), [0., 512.], &mut x);
            moved |= slide(ui, column, "tail-y", tr("editor.end_y"), [0., 384.], &mut y);
            moved |= slide(
                ui,
                column,
                "spans",
                tr("editor.spans"),
                [1., 64.],
                &mut spans,
            );
            if moved {
                note.set_line(x, y, spans);
            }
        }
        if note.kind & 2 != 0 {
            let mut tail = note.tail.to_string();
            if text(ui, column, "tail", tr("editor.path"), &mut tail) {
                note.tail = tail.into();
            }
        }
        let flag = |ui: &Ui, column: &mut Column, name, value: &mut u32, bit: u32| {
            let mut on = *value & bit != 0;
            let id = Id::new(("editor-flag", name));
            if Switch::new(tr(name)).show(ui, id, column.next(4.8, 0.6), u, &mut on) {
                *value ^= bit;
            }
        };
        if note.kind & 8 == 0 {
            flag(ui, column, "editor.combo", &mut note.kind, 4);
        }
        for (name, bit) in [
            ("editor.whistle", 2),
            ("editor.finish", 4),
            ("editor.clap", 8),
        ] {
            flag(ui, column, name, &mut note.sound, bit);
        }
        column.y += 0.6 * u;
        let button = Button::new(tr("editor.delete"), Tone::Danger);
        let cell = column.next(3.8, 0.6);
        if button.show(ui, Id::new("editor-delete"), cell, u).clicked {
            self.remove(index);
        } else if note != self.doc.notes[index] {
            Arc::make_mut(&mut self.doc.notes).remove(index);
            self.put(note);
        }
    }

    fn timing(&mut self, ui: &mut Ui, column: &mut Column) {
        let u = column.u;
        column.title(ui, tr("editor.tempo"));
        column.note(ui, tr("editor.tempo_note"));
        let (index, mut offset, beat) = self.doc.beat(self.cursor);
        let mut bpm = 60_000. / beat;
        let slider = Slider::new(tr("editor.bpm"), 1., 1000., 0.01)
            .decimals(2)
            .log();
        let cell = column.next(5.4, 0.6);
        let mut moved = slider.show(ui, Id::new("editor-bpm"), cell, u, &mut bpm);
        let end = f64::from(self.duration).max(offset);
        let slider = Slider::new(tr("editor.offset"), offset.min(0.), end, 1.).suffix(" ms");
        let cell = column.next(5.4, 1.2);
        moved |= slider.show(ui, Id::new("editor-offset"), cell, u, &mut offset);
        if moved {
            self.doc.tempo(index, offset, bpm.max(1.));
        }
        let button = Button::new(tr("editor.tempo_add"), Tone::Normal);
        let cell = column.next(3.8, 0.8);
        if button
            .show(ui, Id::new("editor-tempo-add"), cell, u)
            .clicked
        {
            self.doc.tempo(None, f64::from(self.cursor), bpm.max(1.));
        }
        if let Some(index) = index
            && self.doc.timing.len() > 1
        {
            let button = Button::new(tr("editor.tempo_away"), Tone::Danger);
            let cell = column.next(3.8, 0.8);
            if button
                .show(ui, Id::new("editor-tempo-away"), cell, u)
                .clicked
            {
                Arc::make_mut(&mut self.doc.timing).remove(index);
            }
        }
    }

    fn song(&mut self, ui: &mut Ui, column: &mut Column) {
        let u = column.u;
        column.title(ui, tr("editor.difficulty"));
        for (i, (name, value)) in STAT_NAMES.iter().zip(&mut self.doc.difficulty).enumerate() {
            let least = if i >= 4 { 0.1 } else { 0. };
            let slider =
                Slider::new(tr(name), least, 10., 0.1).decimals(if i == 4 { 2 } else { 1 });
            let id = Id::new(("editor-stat", i));
            slider.show(ui, id, column.next(5.4, 0.6), u, value);
        }
        column.y += 1.2 * u;
        column.title(ui, tr("editor.about"));
        for (name, value) in META_NAMES.iter().zip(&mut self.doc.fields) {
            text(ui, column, name, tr(name), value);
        }
    }
}

/// A name with a text under it. Says whether it changed.
fn text(ui: &mut Ui, column: &mut Column, key: &str, name: &str, value: &mut String) -> bool {
    let u = column.u;
    let label = Label::new(1.5 * u, SECONDARY);
    let cell = Region::new(column.next(2.2, 0.2));
    label.paint(ui.painter(), cell, Align2::LEFT_CENTER, name);
    let before = value.clone();
    let cell = column.next(4.2, 1.);
    Field::new("").show(ui, Id::new(("editor-text", key)), cell, u, value);
    *value != before
}
