use super::*;
use egui::{vec2, Context, DragValue, Key, Rect, Sense, Ui};
use ritsu_framework::ui::colors::*;
use ritsu_framework::Entrance;
impl Editor {
    pub fn ui(&mut self, ctx: &Context, audio: &mut Audio) -> Option<Action> {
        let mut action = None;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.spacing_mut().button_padding = vec2(9., 6.);
            ui.spacing_mut().item_spacing = vec2(6., 5.);
            if self.confirm {
                ui.vertical_centered(|ui| {
                    ui.heading("Discard unsaved changes?");
                    if ui.button("Keep editing").clicked() {
                        self.confirm = false
                    }
                    if ui.button("Discard changes").clicked() {
                        self.close()
                    }
                });
                return;
            }
            let mut back = false;
            ui.horizontal_wrapped(|ui| {
                back = ui.button("‹ Back").clicked();
                ui.heading("Beatmap editor");
                if let Some(s) = self.session.as_ref() {
                    let dirty = if s.saved.as_ref() == Some(&s.doc) {
                        ""
                    } else {
                        "  • Unsaved"
                    };
                    let [title, artist, _, version, ..] = &s.doc.fields;
                    let label = format!("{artist}  /  {title} [{version}]{dirty}");
                    ui.add(egui::Label::new(egui::RichText::new(label).color(PINK)).truncate());
                }
            });
            if back {
                if self.back() {
                    action = Some(Action::Back)
                }
                return;
            }
            if self.mapper.open {
                action = self
                    .mapper
                    .ui(ui, self.root.parent().unwrap().join("mapperatorinator"));
                return;
            }
            if !self.message.is_empty() {
                ui.label(&self.message);
            }
            if let Some(s) = self.session.as_mut() {
                match s.controls(ui, audio, &mut self.message) {
                    Ok(a) => action = a,
                    Err(e) => self.message = e,
                }
                return;
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("New from audio").clicked() {
                    action = Some(Action::New)
                }
                if ui.button("Mapperatorinator").clicked() {
                    self.mapper.open = true;
                }
                if ui.button("Copy selected standard map").clicked() {
                    action = Some(Action::Fork)
                }
            });
            let hint =
                "Copies include audio and cover. Custom samples and storyboards are omitted.";
            ui.colored_label(MUTED, hint);
            ui.separator();
            ui.heading("Local drafts");
            if self.drafts.is_empty() {
                ui.label("Save a difficulty to reopen it here.");
            }
            let mut picked = None;
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (title, path) in &self.drafts {
                    if ui
                        .button(title)
                        .on_hover_text(path.display().to_string())
                        .clicked()
                    {
                        picked = Some(path.clone())
                    }
                }
            });
            if let Some(path) = picked {
                if let Err(e) = read(&path.join("draft.osu")).and_then(|d| self.load(path, d, None))
                {
                    self.message = e
                }
            }
        });
        action
    }
}
impl Session {
    fn seek(&mut self, t: i32) {
        self.player = None;
        self.cursor = t.clamp(0, self.duration);
    }
    pub(super) fn snap(&self, t: i32, step: i32) -> i32 {
        let (_, offset, beat) = self.doc.beat(t);
        let unit = beat / self.divisor as f64;
        (offset + (((t as f64 - offset) / unit).round() + step as f64) * unit)
            .round()
            .max(0.) as i32
    }
    pub(super) fn history(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(doc) = from.pop() {
            to.push(std::mem::replace(&mut self.doc, doc));
            self.selected = None;
            self.grouping = false
        }
    }
    pub(super) fn checkpoint(&mut self, before: Document, held: bool) {
        if before != self.doc {
            if !self.grouping {
                if self.undo.len() == 48 {
                    self.undo.remove(0);
                }
                self.undo.push(before);
            }
            self.redo.clear();
            self.grouping = held;
        }
        if !held {
            self.grouping = false
        }
    }
    fn controls(
        &mut self,
        ui: &mut Ui,
        audio: &mut Audio,
        message: &mut String,
    ) -> Result<Option<Action>, String> {
        if let Some(player) = &self.player {
            let (now, duration, _) = player.position();
            self.cursor = (now * 1000.) as i32;
            self.duration = (duration * 1000.).max(1.) as i32;
            if player.finished() {
                self.player = None
            }
            ui.ctx().request_repaint();
        }
        let key = |k| !ui.ctx().wants_keyboard_input() && ui.input(|i| i.key_pressed(k));
        let cmd = ui.input(|i| i.modifiers.command);
        let mut play = key(Key::Space);
        let mut prev = key(Key::ArrowLeft);
        let mut next = key(Key::ArrowRight);
        let mut save = cmd && key(Key::S);
        let mut undo = cmd && key(Key::Z);
        let mut redo = cmd && key(Key::Y);
        let delete = key(Key::Delete);
        let mut test = key(Key::F5);
        let mut export = false;
        ui.horizontal_wrapped(|ui| {
            play |= ui
                .button(if self.player.is_some() {
                    "Pause"
                } else {
                    "Play"
                })
                .on_hover_text("Space")
                .clicked();
            prev |= ui
                .button("−")
                .on_hover_text("Previous subdivision")
                .clicked();
            next |= ui.button("+").on_hover_text("Next subdivision").clicked();
            let mut t = self.cursor;
            if ui.add(DragValue::new(&mut t).suffix(" ms")).changed() {
                self.seek(t)
            }
            ui.label("Snap");
            for n in [1, 2, 3, 4, 6, 8, 12, 16] {
                ui.selectable_value(&mut self.divisor, n, format!("1/{n}"));
            }
            ui.label(format!("{} objects", self.doc.notes.len()));
        });
        if prev || next {
            self.seek(self.snap(self.cursor, if next { 1 } else { -1 }))
        }
        if play {
            if self.player.is_some() {
                self.player = None
            } else {
                let p = audio.preview_music(&self.music, 0., Entrance::Seek)?;
                self.duration = (p.position().1 * 1000.).max(1.) as i32;
                if self.cursor >= self.duration {
                    self.cursor = 0
                }
                self.player = Some(if self.cursor == 0 {
                    p
                } else {
                    audio.preview_music(&self.music, self.cursor as f64, Entrance::Seek)?
                });
            }
        }
        self.timeline(ui);
        ui.horizontal_wrapped(|ui| {
            undo |= ui
                .add_enabled(!self.undo.is_empty(), egui::Button::new("Undo"))
                .clicked();
            redo |= ui
                .add_enabled(!self.redo.is_empty(), egui::Button::new("Redo"))
                .clicked();
            save |= ui.button("Save").on_hover_text("Ctrl+S").clicked();
            export = ui.button("Export .osz").clicked();
            test |= ui.button("Test play").on_hover_text("F5").clicked();
        });
        if undo || redo {
            self.history(redo)
        }
        let before = self.doc.clone();
        let size = ui.available_size();
        let side = (size.x * 0.28).clamp(155., 285.);
        ui.horizontal_top(|ui| {
            egui::ScrollArea::vertical()
                .id_salt("tools")
                .max_height(size.y)
                .show(ui, |ui| {
                    ui.set_width(if size.x < 750. { 84. } else { 120. });
                    ui.heading("Compose");
                    for (k, name) in [(0, "Select"), (1, "Circle"), (2, "Slider"), (8, "Spinner")] {
                        ui.selectable_value(&mut self.tool, k, name);
                    }
                    ui.separator();
                    ui.label("Objects");
                    let count = self.doc.notes.len();
                    let mut pick = None;
                    egui::ScrollArea::vertical().id_salt("objects").show_rows(
                        ui,
                        20.,
                        count,
                        |ui, range| {
                            for i in range {
                                if ui
                                    .selectable_label(
                                        self.selected == Some(i),
                                        format!("{} ms", self.doc.notes[i].time),
                                    )
                                    .clicked()
                                {
                                    pick = Some(i)
                                }
                            }
                        },
                    );
                    if let Some(i) = pick {
                        self.selected = Some(i);
                        self.seek(self.doc.notes[i].time)
                    }
                });
            let area = vec2(
                (ui.available_width() - side - 10.).max(40.),
                size.y.max(40.),
            );
            self.field(ui, area);
            egui::ScrollArea::vertical()
                .id_salt("inspector")
                .max_height(size.y)
                .show(ui, |ui| {
                    ui.set_width(side - 15.);
                    self.inspector(ui, delete);
                });
        });
        self.checkpoint(before, ui.input(|i| i.pointer.primary_down()));
        if save {
            self.save()?;
            *message = "Draft saved".into()
        }
        if export || test {
            self.player = None
        }
        if test {
            self.playtest()?;
            return Ok(Some(Action::Test(
                self.preview.as_ref().unwrap().to_path_buf(),
            )));
        }
        Ok(export.then_some(Action::Export))
    }
    fn timeline(&mut self, ui: &mut Ui) {
        let (r, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 46.), Sense::click_and_drag());
        let p = ui.painter_at(r);
        p.rect_filled(r, 3., SURFACE);
        let x = |t: i32| r.left() + r.width() * t as f32 / self.duration as f32;
        for n in self.doc.notes.iter() {
            p.vline(
                x(n.time),
                r.top() + 12. ..=r.bottom() - 10.,
                (1., if n.kind & 10 == 0 { MUTED } else { TEXT }),
            );
        }
        p.vline(x(self.cursor), r.y_range(), (2., PINK));
        if let Some(pos) = response.interact_pointer_pos() {
            self.seek(((pos.x - r.left()) / r.width() * self.duration as f32) as i32)
        }
    }
    fn field(&mut self, ui: &mut Ui, area: egui::Vec2) {
        let (outer, response) = ui.allocate_exact_size(area, Sense::click_and_drag());
        let scale = (area.x / 544.).min(area.y / 416.);
        let r = Rect::from_center_size(outer.center(), vec2(512., 384.) * scale);
        let p = ui.painter_at(outer);
        p.rect_filled(r, 4., SURFACE);
        let at = |x: i32, y: i32| r.min + vec2(x as f32, y as f32) * scale;
        for i in 1..16 {
            p.vline(at(i * 32, 0).x, r.y_range(), (1., RAISED));
        }
        for i in 1..12 {
            p.hline(r.x_range(), at(0, i * 32).y, (1., RAISED));
        }
        let mut hit = None;
        let pointer = response.interact_pointer_pos();
        let radius = (54.4 - 4.48 * self.doc.difficulty[1].clamp(0., 10.) as f32) * scale;
        for (i, n) in self.doc.notes.iter().enumerate() {
            if n.time > self.cursor.saturating_add(1200)
                || n.end() < self.cursor.saturating_sub(230)
            {
                continue;
            }
            let head = at(n.x, n.y);
            let color = if self.selected == Some(i) { PINK } else { TEXT };
            if n.kind & 2 != 0 {
                let mut a = head;
                for (x, y) in n.points() {
                    let b = at(x, y);
                    p.line_segment([a, b], (radius, CONTROL));
                    a = b
                }
            }
            if n.kind & 8 != 0 {
                p.circle_stroke(head, 130. * scale, (3., color));
            }
            p.circle(head, radius, CONTROL, (2., color));
            p.text(
                head,
                egui::Align2::CENTER_CENTER,
                i + 1,
                egui::FontId::proportional(14.),
                color,
            );
            if pointer.is_some_and(|pt| pt.distance(head) <= radius) {
                hit = Some(i)
            }
        }
        let Some(point) = pointer else { return };
        let x = ((point.x - r.left()) / scale).round().clamp(0., 512.) as i32;
        let y = ((point.y - r.top()) / scale).round().clamp(0., 384.) as i32;
        if response.secondary_clicked() {
            if let Some(i) = hit {
                Arc::make_mut(&mut self.doc.notes).remove(i);
                self.selected = None
            }
            return;
        }
        if self.tool == 0 {
            if response.clicked() || response.drag_started() {
                self.selected = hit
            }
            if response.dragged() {
                if let Some(i) = self.selected {
                    let n = &mut Arc::make_mut(&mut self.doc.notes)[i];
                    n.x = x;
                    n.y = y;
                }
            }
        } else if response.clicked() && r.contains(point) {
            let t = self.snap(self.cursor, 0);
            let tail = match self.tool {
                2 => format!("L|{}:{y},1,120", if x < 256 { x + 120 } else { x - 120 }),
                8 => format!("{},0:0:0:0:", t.saturating_add(1000)),
                _ => "0:0:0:0:".into(),
            };
            let (x, y) = if self.tool == 8 { (256, 192) } else { (x, y) };
            let notes = Arc::make_mut(&mut self.doc.notes);
            let i = notes.partition_point(|n| n.time <= t);
            notes.insert(
                i,
                Note {
                    x,
                    y,
                    time: t,
                    kind: self.tool,
                    sound: 0,
                    tail: tail.into(),
                },
            );
            self.selected = Some(i);
        }
    }
    fn inspector(&mut self, ui: &mut Ui, delete: bool) {
        if let Some(i) = self.selected {
            let mut n = self.doc.notes[i].clone();
            ui.heading(format!("{} #{}", n.name(), i + 1));
            let mut time = n.time;
            if ui.add(DragValue::new(&mut time).suffix(" ms")).changed() {
                n.retime(time)
            }
            ui.horizontal_wrapped(|ui| {
                ui.add(DragValue::new(&mut n.x).prefix("X "));
                ui.add(DragValue::new(&mut n.y).prefix("Y "));
            });
            if n.kind & 8 != 0 {
                let mut end = n.end();
                if ui
                    .add(DragValue::new(&mut end).prefix("End ").suffix(" ms"))
                    .changed()
                {
                    n.set_end(end.max(n.time.saturating_add(1)))
                }
            }
            if n.kind & 2 != 0 {
                let mut tail_edit = None;
                if let Some((path, rest)) = n.tail.split_once(',') {
                    if path.starts_with("L|") && path.matches('|').count() == 1 {
                        if let Some((mut x, mut y)) = n.points().next() {
                            let mut spans = rest
                                .split(',')
                                .next()
                                .unwrap_or("1")
                                .parse::<u32>()
                                .unwrap_or(1);
                            ui.label("End point");
                            let xx = ui
                                .add(DragValue::new(&mut x).prefix("X ").range(0..=512))
                                .changed();
                            let yy = ui
                                .add(DragValue::new(&mut y).prefix("Y ").range(0..=384))
                                .changed();
                            if ui
                                .add(DragValue::new(&mut spans).prefix("Spans ").range(1..=64))
                                .changed()
                                || xx
                                || yy
                            {
                                let length =
                                    (x as f64 - n.x as f64).hypot(y as f64 - n.y as f64).max(1.);
                                let suffix = rest
                                    .splitn(3, ',')
                                    .nth(2)
                                    .map(|s| format!(",{s}"))
                                    .unwrap_or_default();
                                tail_edit = Some(format!("L|{x}:{y},{spans},{length}{suffix}"));
                            }
                        }
                    }
                }
                if let Some(edit) = tail_edit {
                    n.tail = edit.into()
                }
                ui.label("Path, spans, length");
                let mut tail = n.tail.to_string();
                if ui.text_edit_singleline(&mut tail).changed() {
                    n.tail = tail.into()
                }
            }
            let mut combo = n.kind & 4 != 0;
            if ritsu_client::controls::checkbox(ui, &mut combo, "New combo").changed() {
                n.kind ^= 4
            }
            ui.add(
                DragValue::new(&mut n.sound)
                    .range(0..=15)
                    .prefix("Hitsound "),
            );
            if ui.button("Delete object").clicked() || delete {
                Arc::make_mut(&mut self.doc.notes).remove(i);
                self.selected = None
            } else if n != self.doc.notes[i] {
                let notes = Arc::make_mut(&mut self.doc.notes);
                notes.remove(i);
                let idx = notes.partition_point(|other| other.time <= n.time);
                notes.insert(idx, n);
                self.selected = Some(idx)
            }
            ui.separator();
        }
        ui.heading("Timing");
        let (index, mut offset, beat) = self.doc.beat(self.cursor);
        let mut bpm = 60000. / beat;
        let speed = ui
            .add(
                DragValue::new(&mut bpm)
                    .range(1.0..=1000.)
                    .speed(0.1)
                    .suffix(" BPM"),
            )
            .changed();
        if ui
            .add(DragValue::new(&mut offset).prefix("Offset ").suffix(" ms"))
            .changed()
            || speed
        {
            self.doc.tempo(index, offset, bpm)
        }
        if ui.button("Add tempo here").clicked() {
            self.doc.tempo(None, self.cursor as f64, bpm)
        }
        if let Some(i) = index {
            if self.doc.timing.len() > 1 && ui.button("Remove tempo").clicked() {
                Arc::make_mut(&mut self.doc.timing).remove(i);
            }
        }
        ui.heading("Difficulty");
        for (i, (k, v)) in document::STATS
            .iter()
            .zip(&mut self.doc.difficulty)
            .enumerate()
        {
            ui.label(*k);
            ui.add(
                DragValue::new(v)
                    .speed(0.05)
                    .range(if i >= 4 { 0.1..=10. } else { 0.0..=10. }),
            );
        }
        ui.heading("Metadata");
        for (k, v) in document::META.iter().zip(&mut self.doc.fields) {
            ui.label(*k);
            ui.text_edit_singleline(v);
        }
    }
}
