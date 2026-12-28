//! The draft that is open: its tools, the playfield, and the music under it.
use super::*;
use crate::{bench::Room, shortcuts::Command as Cmd};

const TOOLS: [(u32, Drawing, &str, Key); 4] = [
    (0, drawing::CURSOR, "editor.select", Key::Num1),
    (1, drawing::CIRCLE, "editor.circle", Key::Num2),
    (2, drawing::SLIDER, "editor.slider", Key::Num3),
    (8, drawing::SPINNER, "editor.spinner", Key::Num4),
];
const DIVISORS: [i32; 8] = [1, 2, 3, 4, 6, 8, 12, 16];
/// Of the music under the playfield, in units.
const STRIP: f32 = 7.;
/// How long before its time an object is there.
const BEFORE: i32 = 1200;
const AFTER: i32 = 230;

impl Screen {
    pub(super) fn desk(
        &mut self,
        ui: &mut Ui,
        sheet: &mut Sheet,
        playing: bool,
        screen: Rect,
        u: f32,
    ) -> Do {
        let ctx = &ui.ctx().clone();
        let room = Room::new(screen, u);
        let middle = room
            .stage
            .with_max_y(room.stage.bottom() - (STRIP + 1.) * u);
        let strip = Rect::from_min_max(
            pos2(middle.left() + 2. * u, middle.bottom() + u),
            pos2(middle.right() - 2. * u, middle.bottom() + STRIP * u),
        );
        let mut asked = Do::None;
        let mut also = |what: Do| {
            if what != Do::None {
                asked = what;
            }
        };
        also(head(ui, sheet, room.head, u));
        tools(ui, sheet, room.left, u);
        also(bar(ui, sheet, playing, room.bar, u));
        field(ui, sheet, middle, u);
        also(timeline(ui, sheet, strip, u));
        sheet.inspector(ui, room.right, u);
        also(foot(ui, sheet, screen, u));
        if !self.asking && !Menu::is_open(ctx) && !ctx.wants_keyboard_input() {
            let once = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
            for (kind, .., key) in TOOLS {
                if once(key) {
                    sheet.tool = kind;
                }
            }
            if once(Key::Delete)
                && let Some(index) = sheet.selected
            {
                sheet.remove(index);
            }
            if Cmd::Preview.once(ctx) {
                also(Do::Play);
            }
            if Cmd::Save.once(ctx) {
                also(Do::Save);
            }
            if once(Key::F5) {
                also(Do::Test);
            }
            for (key, step) in [(Key::ArrowLeft, -1), (Key::ArrowRight, 1)] {
                if once(key) {
                    let at = sheet.snap(sheet.cursor, step);
                    also(sheet.seek(at));
                }
            }
            let [undo, redo] = bench::history_keys(ctx);
            if undo || redo {
                sheet.turn(redo);
            }
        }
        let held = ctx.input(|i| i.pointer.any_down());
        sheet.history.follow(&sheet.doc, held);
        asked
    }
}

fn head(ui: &Ui, sheet: &mut Sheet, area: Rect, u: f32) -> Do {
    let [title, artist, _, version, ..] = &sheet.doc.fields;
    let note = format!("{artist} · {version}");
    header(
        ui,
        area.with_max_x(area.right() - 30. * u),
        u,
        drawing::PENCIL,
        title,
        &note,
    );
    let mut x = area.right() - 2. * u;
    for (redo, icon, name, on) in [
        (
            true,
            drawing::REDO,
            tr("bench.redo"),
            sheet.history.can_redo(),
        ),
        (
            false,
            drawing::UNDO,
            tr("bench.undo"),
            sheet.history.can_undo(),
        ),
    ] {
        let at = pos2(x - 4.4 * u, area.center().y - 2.2 * u);
        let cell = Rect::from_min_size(at, vec2(4.4, 4.4) * u);
        x -= 5. * u;
        if bench::icon_button(ui, Id::new(("editor-turn", redo)), cell, u, icon, name, on) {
            sheet.turn(redo);
        }
    }
    let changed = sheet.changed();
    let (text, ink) = if changed {
        (tr("bench.unsaved"), TEXT)
    } else {
        (tr("bench.saved"), SECONDARY)
    };
    let label = Label::new(1.6 * u, ink).weight(if changed { 700 } else { 400 });
    let at = pos2(x - u, area.center().y);
    let left = label
        .at(ui.painter(), at, Align2::RIGHT_CENTER, text)
        .left();
    if changed {
        let dot = pos2(left - 1.4 * u, at.y);
        ui.painter().circle_filled(dot, 0.5 * u, PINK);
    }
    Do::None
}

fn tools(ui: &Ui, sheet: &mut Sheet, area: Rect, u: f32) {
    let inner = area.shrink2(vec2(1.2 * u, u));
    let mut y = inner.top();
    for (i, (kind, icon, name, _)) in TOOLS.into_iter().enumerate() {
        let cell = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), 5. * u));
        y += 5.4 * u;
        if bench::category(ui, cell, u, icon, tr(name), 0, sheet.tool == kind) {
            sheet.tool = kind;
        }
        let key = pos2(cell.right() - 1.4 * u, cell.center().y);
        let small = Label::new(1.4 * u, SECONDARY).tabular();
        small.at(
            ui.painter(),
            key,
            Align2::RIGHT_CENTER,
            &(i + 1).to_string(),
        );
    }
    let note = Label::new(1.45 * u, SECONDARY);
    let text = tr(if sheet.tool == 0 {
        "editor.select_note"
    } else {
        "editor.add_note"
    });
    let mut at = pos2(inner.left() + 0.4 * u, y + 1.2 * u);
    for line in note.lines(ui.ctx(), text, inner.width() - 0.8 * u) {
        note.at(ui.painter(), at, Align2::LEFT_TOP, &line);
        at.y += 1.95 * u;
    }
    let total = count("editor.objects", sheet.doc.notes.len());
    let at = pos2(inner.left() + 0.4 * u, inner.bottom() - u);
    Label::new(1.6 * u, LILAC)
        .bold()
        .at(ui.painter(), at, Align2::LEFT_BOTTOM, &total);
}

fn bar(ui: &Ui, sheet: &mut Sheet, playing: bool, area: Rect, u: f32) -> Do {
    let ctx = ui.ctx();
    let mut asked = Do::None;
    let names = DIVISORS.map(|n| format!("1/{n}"));
    let names = names.each_ref().map(String::as_str);
    let title = tr("editor.snap");
    let small = Label::new(1.5 * u, SECONDARY);
    let whole = 25. * u + small.measure(ctx, title).x + bench::segment_width(ctx, u, &names);
    let narrow = whole > area.width() - 2. * u;
    let mut x = (area.center().x - whole * 0.5).max(area.left() + u);
    let y = area.center().y;
    let mut button = |icon, name, key: &str| {
        let cell = Rect::from_min_size(pos2(x, y - 2. * u), vec2(4., 4.) * u);
        x += 4.6 * u;
        let name = format!("{name}  {key}");
        bench::icon_button(ui, Id::new(("editor-bar", key)), cell, u, icon, &name, true)
    };
    if button(drawing::PREVIOUS, tr("editor.previous"), "←") {
        let at = sheet.snap(sheet.cursor, -1);
        asked = sheet.seek(at);
    }
    let (icon, name) = if playing {
        (drawing::PAUSE, tr("skin.pause"))
    } else {
        (drawing::PLAY, tr("skin.play"))
    };
    let key = Cmd::Preview.active(ctx).label();
    if button(icon, name, &key) {
        asked = Do::Play;
    }
    if button(drawing::NEXT, tr("editor.next"), "→") {
        let at = sheet.snap(sheet.cursor, 1);
        asked = sheet.seek(at);
    }
    let time = Label::new(1.9 * u, TEXT).bold().tabular();
    time.at(
        ui.painter(),
        pos2(x + 0.6 * u, y),
        Align2::LEFT_CENTER,
        &clock(sheet.cursor),
    );
    x += 12. * u;
    let mut now = DIVISORS
        .iter()
        .position(|n| *n == sheet.divisor)
        .unwrap_or(3);
    let title = if narrow { "" } else { title };
    let id = Id::new("editor-snap");
    let area = area.with_max_x(area.right() - u);
    if bench::segment_as(ui, id, &mut x, area, u, title, &names, &mut now) {
        sheet.divisor = DIVISORS[now];
    }
    asked
}
/// Minutes, seconds and milliseconds.
fn clock(ms: i32) -> String {
    format!("{:02}:{:02}:{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
}

fn timeline(ui: &Ui, sheet: &mut Sheet, area: Rect, u: f32) -> Do {
    let p = ui.painter();
    Panel::new(SURFACE)
        .rounded(0.8 * u)
        .paint(p, Region::new(area));
    let line = area.shrink2(vec2(1.2 * u, 0.8 * u));
    let end = sheet.duration.max(1) as f32;
    let x = |t: i32| line.left() + line.width() * (t as f32 / end).clamp(0., 1.);
    // One mark for all the objects that share a pixel.
    let mut last = f32::NEG_INFINITY;
    let thin = (0.15 * u).max(1.);
    for note in sheet.doc.notes.iter() {
        let at = x(note.time);
        if at - last < thin {
            continue;
        }
        last = at;
        let ink = match note.kind & 11 {
            1 => LILAC,
            2 => PINK,
            _ => GOLD,
        };
        let mark =
            Rect::from_center_size(pos2(at, line.center().y), vec2(thin, line.height() * 0.5));
        p.rect_filled(mark, 0., ink.gamma_multiply(0.8));
    }
    for row in sheet.doc.timing.iter() {
        let mut parts = row.split(',').map(|part| part.trim().parse::<f64>());
        if let (Some(Ok(offset)), Some(Ok(beat))) = (parts.next(), parts.next())
            && beat > 0.
        {
            let at = x(offset as i32);
            let mark = Rect::from_min_size(pos2(at, line.top()), vec2(thin, 0.9 * u));
            p.rect_filled(mark, 0., Color32::from_rgb(255, 100, 120));
        }
    }
    let at = x(sheet.cursor);
    p.vline(
        at,
        area.y_range(),
        Stroke::new((0.25 * u).max(1.), Color32::WHITE),
    );
    p.circle_filled(pos2(at, area.top()), 0.6 * u, Color32::WHITE);
    let hit = ui.interact(area, Id::new("editor-time"), Sense::click_and_drag());
    if hit.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if hit.is_pointer_button_down_on()
        && let Some(at) = hit.interact_pointer_pos()
    {
        return sheet.seek(((at.x - line.left()) / line.width() * end) as i32);
    }
    Do::None
}

/// Of the combos, in the order they come.
fn combos(notes: &[Note]) -> impl Iterator<Item = (usize, usize)> + '_ {
    let (mut combo, mut number) = (1, 0);
    notes.iter().enumerate().map(move |(i, note)| {
        if i > 0 && note.kind & 4 != 0 || note.kind & 8 != 0 {
            combo += 1;
            number = 0;
        }
        number += 1;
        (combo, number)
    })
}

fn field(ui: &mut Ui, sheet: &mut Sheet, outer: Rect, u: f32) {
    let scale = (outer.width() / 560.).min(outer.height() / 432.);
    let r = Rect::from_center_size(outer.center(), vec2(512., 384.) * scale);
    let p = ui.painter().with_clip_rect(outer);
    p.rect_filled(outer, 0., bench::DARK);
    p.rect_filled(r, 0.6 * u, SURFACE.gamma_multiply(0.6));
    let at = |x: f32, y: f32| r.min + vec2(x, y) * scale;
    let thin = Stroke::new(1_f32, Color32::from_white_alpha(10));
    for i in 1..16 {
        p.vline(at(i as f32 * 32., 0.).x, r.y_range(), thin);
    }
    for i in 1..12 {
        p.hline(r.x_range(), at(0., i as f32 * 32.).y, thin);
    }
    let response = ui.interact(outer, Id::new("editor-field"), Sense::click_and_drag());
    let pointer = response.interact_pointer_pos();
    let size = sheet.doc.difficulty[1].clamp(0., 10.) as f32;
    let radius = (54.4 - 4.48 * size) * scale;
    let now = sheet.cursor;
    let there = |note: &Note| {
        note.time <= now.saturating_add(BEFORE) && note.end() >= now.saturating_sub(AFTER)
    };
    let seen: Vec<_> = sheet
        .doc
        .notes
        .iter()
        .zip(combos(&sheet.doc.notes))
        .enumerate()
        .filter(|(i, (note, _))| there(note) || sheet.selected == Some(*i))
        .collect();
    let mut hit = None;
    // The next one is over the ones after it.
    for (i, (note, (combo, number))) in seen.into_iter().rev() {
        let head = at(note.x as f32, note.y as f32);
        let color = crate::gameplay::PALETTE[combo % crate::gameplay::PALETTE.len()];
        let away = (note.time - now) as f32 / BEFORE as f32;
        let fade = if there(note) {
            (1.4 - away.max(0.)).min(1.)
        } else {
            0.35
        };
        let ink = Color32::WHITE.gamma_multiply(fade);
        let tint = color.gamma_multiply(fade);
        let thick = 0.12 * radius;
        if note.kind & 2 != 0 {
            let path: Vec<_> = curve::points(note).iter().map(|p| at(p[0], p[1])).collect();
            for (width, ink) in [(2. * radius, ink), (2. * (radius - thick), SURFACE)] {
                for point in [path[0], path[path.len() - 1]] {
                    p.circle_filled(point, 0.5 * width, ink);
                }
                for pair in path.windows(2) {
                    p.line_segment([pair[0], pair[1]], Stroke::new(width, ink));
                    p.circle_filled(pair[0], 0.5 * width, ink);
                }
            }
        }
        if note.kind & 8 != 0 {
            let wide = Stroke::new(thick, tint);
            p.circle_stroke(head, 150. * scale, wide);
            p.circle_filled(head, 0.3 * radius, tint);
        } else {
            p.circle_filled(head, radius, ink);
            p.circle_filled(head, radius - thick, tint);
            let label = Label::new(0.8 * radius, ink).bold();
            label.at(&p, head, Align2::CENTER_CENTER, &number.to_string());
            if (0. ..=1.).contains(&away) {
                let wide = Stroke::new(thick, tint);
                p.circle_stroke(head, radius * (1. + 2.5 * away), wide);
            }
        }
        if sheet.selected == Some(i) {
            let wide = if note.kind & 8 != 0 {
                160. * scale
            } else {
                1.18 * radius
            };
            p.circle_stroke(head, wide, Stroke::new((0.3 * u).max(1.), PINK));
        }
        let reach = if note.kind & 8 != 0 {
            150. * scale
        } else {
            radius
        };
        if pointer.is_some_and(|pointer| pointer.distance(head) <= reach) {
            hit = Some(i);
        }
    }
    if response.hovered() {
        let ticks = ui.input(|i| i.raw_scroll_delta.y);
        if ticks != 0. {
            let step = if ticks > 0. { -1 } else { 1 };
            sheet.cursor = sheet.snap(sheet.cursor, step).clamp(0, sheet.duration);
        }
    }
    let Some(point) = pointer else { return };
    let x = ((point.x - r.left()) / scale).round().clamp(0., 512.) as i32;
    let y = ((point.y - r.top()) / scale).round().clamp(0., 384.) as i32;
    if response.secondary_clicked() {
        if let Some(i) = hit {
            sheet.remove(i);
        }
    } else if sheet.tool == 0 {
        if response.clicked() || response.drag_started() {
            sheet.selected = hit;
            sheet.tab = 0;
        }
        if response.dragged()
            && let Some(i) = sheet.selected
            && sheet.doc.notes[i].kind & 8 == 0
        {
            Arc::make_mut(&mut sheet.doc.notes)[i].move_to(x, y);
        }
    } else if response.clicked() && r.contains(point) {
        let time = sheet.snap(sheet.cursor, 0);
        let tail = match sheet.tool {
            2 => format!("L|{}:{y},1,120", if x < 256 { x + 120 } else { x - 120 }),
            8 => format!("{},0:0:0:0:", time.saturating_add(1000)),
            _ => "0:0:0:0:".into(),
        };
        let (x, y) = if sheet.tool == 8 { (256, 192) } else { (x, y) };
        sheet.put(Note {
            x,
            y,
            time,
            kind: sheet.tool,
            sound: 0,
            tail: tail.into(),
        });
        sheet.tab = 0;
    }
}

fn foot(ui: &Ui, sheet: &Sheet, screen: Rect, u: f32) -> Do {
    footer::bar(ui, screen, u);
    let id = Id::new("editor-foot");
    let rgb = Color32::from_rgb;
    let some = !sheet.doc.notes.is_empty();
    let tiles = [
        (
            Do::Save,
            "bench.save",
            drawing::CHECK,
            rgb(255, 102, 171),
            "Ctrl+S",
            sheet.changed(),
        ),
        (
            Do::Test,
            "editor.test",
            drawing::PLAY,
            rgb(178, 255, 102),
            "F5",
            some,
        ),
        (
            Do::Export,
            "editor.export",
            drawing::DOWNLOAD,
            rgb(102, 204, 255),
            "",
            some,
        ),
    ];
    let mut asked = Do::None;
    for (i, (what, name, icon, color, key, enabled)) in tiles.into_iter().enumerate() {
        let tile = Tile {
            key,
            enabled,
            strong: i == 0 && enabled,
            ..Tile::new(id.with(i), tr(name), icon, color)
        };
        if tile.show(ui, footer::place(screen, u, i, tiles.len()), u).0 {
            asked = what;
        }
    }
    if footer::back(ui, id.with("back"), footer::back_place(screen, u), u) {
        asked = Do::Back;
    }
    asked
}
