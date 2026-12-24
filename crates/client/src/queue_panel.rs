//! Play queue panel: ordered maps and the local playlists built from them.
//! Modelled on Ritsu's C# RitsuQueuePanel (MIT). It only reports commands; the
//! caller owns the queue and its persistence.
use crate::controls::{caption, plate, scale};
use crate::queue::{Command, Panel};
use crate::theme::*;
use egui::{
    Align2, Color32, CursorIcon, FontId, Id, Key, Modifiers, PointerButton, Rect, ScrollArea,
    Sense, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2,
};
use ritsu_contracts::MapInfo;

const ROW_GAP: f32 = 4.;
const NAME_LIMIT: usize = 64;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Queue,
    Playlists,
}

/// Playlist entries keep their name so that a changed list invalidates the question.
#[derive(Clone, PartialEq)]
enum Confirm {
    Clear,
    Overwrite(String),
    Replace(usize, String),
    Delete(usize, String),
}

/// Tracked here rather than by egui: the source row stops existing for egui as
/// soon as the virtualized list scrolls past it.
#[derive(Clone, Copy)]
struct Drag {
    from: usize,
    item: Option<usize>,
    count: usize,
    y: f32,
    inside: bool,
}

#[derive(Clone, Default)]
struct State {
    tab: Tab,
    name: String,
    confirm: Option<Confirm>,
    drag: Option<Drag>,
    pass: u64,
}

#[derive(Clone, Copy)]
enum Glyph {
    Play,
    Cross,
}

pub(crate) fn show(ui: &mut Ui, data: Panel<'_>) -> Option<Command> {
    let key = Id::new("play-queue-state");
    let mut state = ui
        .ctx()
        .data_mut(|d| d.get_temp::<State>(key))
        .unwrap_or_default();
    let pass = ui.ctx().cumulative_pass_nr();
    // The parent may close the modal itself, leaving a stale question behind.
    if pass.saturating_sub(state.pass) > 2 {
        state.confirm = None;
        state.drag = None;
    }
    state.pass = pass;
    let stale = match &state.confirm {
        Some(Confirm::Clear) => data.items.is_empty(),
        Some(Confirm::Overwrite(name)) => {
            data.items.is_empty() || !data.playlists.iter().any(|p| p.0 == *name)
        }
        Some(Confirm::Replace(i, name) | Confirm::Delete(i, name)) => {
            data.playlists.get(*i).is_none_or(|p| p.0 != *name)
        }
        None => false,
    };
    if stale {
        state.confirm = None;
    }
    if (state.drag.is_some() || state.confirm.is_some())
        && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        && state.drag.take().is_none()
    {
        state.confirm = None;
    }

    let size = vec2(ui.available_width(), data.height.max(200.));
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut child = ui.new_child(UiBuilder::new().max_rect(area).id_salt("play-queue"));
    let ui = &mut child;
    let s = scale(ui)
        .min(area.width() / 600.)
        .min(area.height() / 420.)
        .max(0.75);
    let gap = 8. * s;

    let header = area.with_max_y(area.top() + 40. * s);
    let tabs = Rect::from_min_size(
        pos2(area.left(), header.bottom() + gap),
        vec2(area.width(), 30. * s),
    );
    let tools = Rect::from_min_size(
        pos2(area.left(), tabs.bottom() + gap),
        vec2(area.width(), 48. * s),
    );
    let footer = area.with_min_y(area.bottom() - 36. * s);
    let list = Rect::from_min_max(
        pos2(area.left(), tools.bottom() + gap),
        pos2(area.right(), footer.top() - gap),
    );

    let mut command = show_header(ui, header, &data, s);
    show_tabs(ui, tabs, &data, &mut state, s);
    let body = match state.tab {
        Tab::Queue => {
            let added = selection(ui, tools, &data, s);
            queue_list(ui, list, &data, &mut state, s).or(added)
        }
        Tab::Playlists => {
            state.drag = None;
            let saved = save_row(ui, tools, &data, &mut state, s);
            playlist_list(ui, list, &data, &mut state, s).or(saved)
        }
    };
    command = command.or(body);
    let bottom = if state.confirm.is_some() {
        confirmation(ui, footer, &data, &mut state, s)
    } else {
        show_footer(ui, footer, &data, &mut state, s)
    };
    command = command.or(bottom);

    if let Some(command) = &command {
        state.confirm = None;
        if matches!(command, Command::Load(_)) {
            state.tab = Tab::Queue;
        }
        if matches!(command, Command::Close) {
            state.drag = None;
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(key, state));
    command
}

fn show_header(ui: &Ui, r: Rect, data: &Panel<'_>, s: f32) -> Option<Command> {
    plate(ui.painter(), r, RAISED, RAISED);
    let count = data.items.len();
    let (mut missing, mut total) = (0_usize, 0_f64);
    for item in data.items {
        match map_at(data, *item) {
            Some(map) => total += length(map),
            None => missing += 1,
        }
    }
    let mut summary = format!("{}  ·  {}", maps_label(count), duration(total));
    if missing > 0 {
        summary += &format!("  ·  {missing} unavailable");
    }
    let title = ui.painter().text(
        r.left_center() + vec2(16. * s, 0.),
        Align2::LEFT_CENTER,
        "Play queue",
        FontId::proportional(17. * s),
        TEXT,
    );
    let close = square(r, 16. * s, 28. * s);
    let mut right = close.left() - 8. * s;
    if data.running {
        let pill = Rect::from_min_max(
            pos2(right - 72. * s, r.center().y - 10. * s),
            pos2(right, r.center().y + 10. * s),
        );
        ui.painter()
            .rect_filled(pill, 10. * s, SURFACE.lerp_to_gamma(PINK, 0.25));
        text(
            ui.painter(),
            pill.center(),
            Align2::CENTER_CENTER,
            "Running",
            11.5 * s,
            PINK,
        );
        right = pill.left() - 8. * s;
    }
    caption(
        ui,
        r.with_min_x(title.right() + 14. * s).with_max_x(right),
        &summary,
        12.5 * s,
        SECONDARY,
    );
    glyph_button(ui, close, "close", Glyph::Cross, "Close", TEXT, true, s).then_some(Command::Close)
}

fn show_tabs(ui: &Ui, r: Rect, data: &Panel<'_>, state: &mut State, s: f32) {
    let width = (130. * s).min(r.width() * 0.5);
    for (i, (tab, label)) in [
        (Tab::Queue, "Queue".to_owned()),
        (
            Tab::Playlists,
            format!("Playlists ({})", data.playlists.len()),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let r = Rect::from_min_size(
            r.min + vec2(i as f32 * width, 0.),
            vec2(width - 4. * s, r.height()),
        );
        let active = state.tab == tab;
        let response = ui
            .interact(r, id(("tab", i)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, true, active, &label)
        });
        let lit = active || response.hovered() || response.has_focus();
        let fill = if lit { CONTROL } else { RAISED };
        plate(ui.painter(), r, fill, fill);
        if active {
            let line = r
                .with_min_y(r.bottom() - 2.5 * s)
                .with_max_x(r.right() - 6. * s);
            plate(ui.painter(), line, PINK, PINK);
        }
        text(
            ui.painter(),
            r.center(),
            Align2::CENTER_CENTER,
            &label,
            12.5 * s,
            if lit { TEXT } else { SECONDARY },
        );
        if response.clicked() && !active {
            state.tab = tab;
            state.confirm = None;
            state.drag = None;
        }
    }
}

/// The map selected in song select, which Add and Next refer to.
fn selection(ui: &Ui, r: Rect, data: &Panel<'_>, s: f32) -> Option<Command> {
    ui.painter().rect_filled(r, 6. * s, SURFACE);
    let map = data.maps.get(data.selected);
    let add = button_slot(r, 8. * s, 92. * s, s);
    let next = button_slot(r, 106. * s, 88. * s, s);
    let area = r
        .with_min_x(r.left() + 12. * s)
        .with_max_x(next.left() - 10. * s);
    match map {
        Some(map) => names(ui, area, map, s),
        None => caption(ui, area, "No map selected", 13. * s, SECONDARY),
    }
    let enabled = map.is_some();
    if button(ui, next, "next", "Play next", None, enabled, s) {
        return Some(Command::Next);
    }
    button(ui, add, "add", "Add to end", Some(BLUE), enabled, s).then_some(Command::Add)
}

fn queue_list(ui: &Ui, list: Rect, data: &Panel<'_>, state: &mut State, s: f32) -> Option<Command> {
    let count = data.items.len();
    if state
        .drag
        .is_some_and(|d| d.count != count || data.items.get(d.from) != Some(&d.item))
    {
        state.drag = None;
    }
    if count == 0 {
        empty(
            ui,
            list,
            "The queue is empty",
            "Add the selected map or load a playlist.",
            s,
        );
        return None;
    }
    let (pointer, down) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
    let mut command = None;
    rows(ui, list, "queue-rows", count, s, |ui, range, row_h| {
        let stride = row_h + ROW_GAP;
        let mut origin = list.top();
        for index in range {
            let (r, row) =
                ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());
            origin = r.top() - index as f32 * stride;
            let item = data.items[index];
            let map = map_at(data, item);
            let current = map.is_some() && item == Some(data.selected);
            let dragged = state.drag.is_some_and(|d| d.from == index);
            let mut fill = if row.hovered() || dragged {
                RAISED
            } else {
                SURFACE
            };
            if current {
                fill = fill.lerp_to_gamma(PINK, 0.12);
            }
            ui.painter().rect_filled(r, 5. * s, fill);
            if current {
                ui.painter()
                    .rect_filled(r.with_max_x(r.left() + 3. * s), 2. * s, PINK);
            }

            let grip = r
                .with_min_x(r.left() + 4. * s)
                .with_max_x(r.left() + 28. * s);
            let handle = ui
                .interact(grip, id(("grip", index)), Sense::drag())
                .on_hover_cursor(CursorIcon::Grab);
            let ink = if handle.hovered() || dragged {
                TEXT
            } else {
                SECONDARY
            };
            for x in [-2.5, 2.5] {
                for y in [-5., 0., 5.] {
                    ui.painter()
                        .circle_filled(grip.center() + vec2(x, y) * s, 1.3 * s, ink);
                }
            }
            if state.drag.is_none() && handle.drag_started_by(PointerButton::Primary) {
                state.drag = Some(Drag {
                    from: index,
                    item,
                    count,
                    y: r.center().y,
                    inside: true,
                });
            }

            let remove = square(r, 8. * s, 28. * s);
            let play = remove.translate(vec2(-32. * s, 0.));
            text(
                ui.painter(),
                pos2(r.left() + 44. * s, r.center().y),
                Align2::CENTER_CENTER,
                index + 1,
                11.5 * s,
                if current { PINK } else { SECONDARY },
            );
            let mut area = r
                .with_min_x(r.left() + 62. * s)
                .with_max_x(play.left() - 8. * s);
            if let Some(map) = map {
                text(
                    ui.painter(),
                    area.right_center(),
                    Align2::RIGHT_CENTER,
                    duration(length(map)),
                    12.5 * s,
                    TEXT,
                );
                area.max.x -= 56. * s;
                if let Some(difficulty) = map.difficulty.filter(|_| r.width() > 440. * s) {
                    text(
                        ui.painter(),
                        area.right_center(),
                        Align2::RIGHT_CENTER,
                        format!("SR {:.2}", difficulty.stars),
                        11.5 * s,
                        SECONDARY,
                    );
                    area.max.x -= 62. * s;
                }
                names(ui, area, map, s);
            } else {
                lines(
                    ui,
                    area,
                    ("Map unavailable", RED),
                    ("No longer in the library", SECONDARY),
                    s,
                );
            }

            let playable = map.is_some();
            if glyph_button(
                ui,
                play,
                ("play", index),
                Glyph::Play,
                "Play now",
                PINK,
                playable,
                s,
            ) || playable && row.double_clicked()
            {
                command = Some(Command::Play(index));
            }
            if glyph_button(
                ui,
                remove,
                ("remove", index),
                Glyph::Cross,
                "Remove from queue",
                RED,
                true,
                s,
            ) {
                command = Some(Command::Remove(index));
            }
            // Reordering without a drag, notably across a long queue.
            row.context_menu(|ui| {
                let last = count - 1;
                for (label, enabled, action) in [
                    ("Go to difficulty", playable, Command::Reveal(index)),
                    ("Play now", playable, Command::Play(index)),
                    ("Move to top", index > 0, Command::Move(index, 0)),
                    (
                        "Move up",
                        index > 0,
                        Command::Move(index, index.saturating_sub(1)),
                    ),
                    (
                        "Move down",
                        index < last,
                        Command::Move(index, (index + 1).min(last)),
                    ),
                    ("Move to bottom", index < last, Command::Move(index, last)),
                    ("Remove", true, Command::Remove(index)),
                ] {
                    if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                        command = Some(action);
                        ui.close_menu();
                    }
                }
            });
        }

        let Some(mut drag) = state.drag else {
            return;
        };
        if let Some(pointer) = pointer {
            drag.y = pointer.y;
            drag.inside = list.expand(48. * s).contains(pointer);
        }
        let slot = ((drag.y - origin) / stride).round().clamp(0., count as f32) as usize;
        let to = destination(drag.from, slot);
        if !down {
            state.drag = None;
            if drag.inside && to != drag.from {
                command = Some(Command::Move(drag.from, to));
            }
            return;
        }
        state.drag = Some(drag);
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        if drag.inside {
            let x = ui.max_rect().x_range();
            let y = (origin + slot as f32 * stride - ROW_GAP * 0.5)
                .clamp(list.top() + 1., list.bottom() - 1.);
            ui.painter().hline(x, y, Stroke::new(2.5 * s, BLUE));
            ui.painter()
                .circle_filled(pos2(x.min + 3. * s, y), 4. * s, BLUE);
            let ghost = Rect::from_center_size(
                pos2(x.center(), drag.y.clamp(list.top(), list.bottom())),
                vec2(x.span() * 0.6, 26. * s),
            );
            ui.painter()
                .rect_filled(ghost, 5. * s, CONTROL.gamma_multiply(0.94));
            let label = map_at(data, drag.item).map_or("Map unavailable", |m| m.title.as_str());
            caption(ui, ghost.shrink2(vec2(10. * s, 0.)), label, 12.5 * s, TEXT);
        }
        // Scroll faster the further the pointer goes into the edge zone.
        let edge = 32. * s;
        let push = (list.top() + edge - drag.y).max(0.) - (drag.y - list.bottom() + edge).max(0.);
        if push != 0. {
            let dt = ui.input(|i| i.stable_dt).min(0.05);
            ui.scroll_with_delta_animation(
                vec2(0., push.clamp(-2. * edge, 2. * edge) * 12. * dt),
                egui::style::ScrollAnimation::none(),
            );
            ui.ctx().request_repaint();
        }
    });
    command
}

fn save_row(ui: &mut Ui, r: Rect, data: &Panel<'_>, state: &mut State, s: f32) -> Option<Command> {
    ui.painter().rect_filled(r, 6. * s, SURFACE);
    let save = button_slot(r, 8. * s, 104. * s, s);
    let field = Rect::from_min_max(
        pos2(r.left() + 8. * s, save.top()),
        pos2(save.left() - 8. * s, save.bottom()),
    );
    let response = ui.put(
        field,
        egui::TextEdit::singleline(&mut state.name)
            .id(id("name"))
            .char_limit(NAME_LIMIT)
            .desired_width(field.width())
            .min_size(field.size())
            .font(FontId::proportional(13.5 * s))
            .vertical_align(egui::Align::Center)
            .margin(egui::Margin::symmetric((10. * s) as i8, (4. * s) as i8))
            .background_color(BACKGROUND)
            .hint_text(egui::RichText::new("Name for the current queue").color(SECONDARY)),
    );
    let name = state.name.trim();
    let enabled = !name.is_empty() && !data.items.is_empty();
    let entered = response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    let clicked = button(ui, save, "save", "Save queue", Some(BLUE), enabled, s);
    if !enabled || !(clicked || entered) {
        return None;
    }
    // Reuse the stored spelling: names differing only by case would be confusing.
    let lower = name.to_lowercase();
    if let Some((existing, _)) = data.playlists.iter().find(|p| p.0.to_lowercase() == lower) {
        state.confirm = Some(Confirm::Overwrite(existing.clone()));
        return None;
    }
    Some(Command::Save(name.to_owned()))
}

fn playlist_list(
    ui: &Ui,
    list: Rect,
    data: &Panel<'_>,
    state: &mut State,
    s: f32,
) -> Option<Command> {
    if data.playlists.is_empty() {
        empty(
            ui,
            list,
            "No playlists yet",
            "Name the current queue above to save it on this computer.",
            s,
        );
        return None;
    }
    let mut command = None;
    rows(
        ui,
        list,
        "playlist-rows",
        data.playlists.len(),
        s,
        |ui, range, row_h| {
            for index in range {
                let (r, row) =
                    ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::hover());
                let (name, count) = &data.playlists[index];
                let asked = matches!(
                    &state.confirm,
                    Some(Confirm::Replace(i, _) | Confirm::Delete(i, _)) if *i == index
                );
                let fill = if asked || row.contains_pointer() {
                    RAISED
                } else {
                    SURFACE
                };
                ui.painter().rect_filled(r, 5. * s, fill);
                if asked {
                    ui.painter().rect_stroke(
                        r,
                        5. * s,
                        Stroke::new(1.5 * s, PINK),
                        StrokeKind::Inside,
                    );
                }
                let delete = square(r, 8. * s, 28. * s);
                let append = button_slot(r, 44. * s, 74. * s, s);
                let load = button_slot(r, 124. * s, 62. * s, s);
                lines(
                    ui,
                    r.with_min_x(r.left() + 12. * s)
                        .with_max_x(load.left() - 10. * s),
                    (name, TEXT),
                    (&maps_label(*count), SECONDARY),
                    s,
                );
                let enabled = *count > 0;
                if button(ui, load, ("load", index), "Load", Some(PINK), enabled, s) {
                    if data.items.is_empty() {
                        command = Some(Command::Load(index));
                    } else {
                        state.confirm = Some(Confirm::Replace(index, name.clone()));
                    }
                }
                if button(ui, append, ("append", index), "Append", None, enabled, s) {
                    command = Some(Command::Append(index));
                }
                if glyph_button(
                    ui,
                    delete,
                    ("delete", index),
                    Glyph::Cross,
                    "Delete playlist",
                    RED,
                    true,
                    s,
                ) {
                    state.confirm = Some(Confirm::Delete(index, name.clone()));
                }
            }
        },
    );
    command
}

fn show_footer(ui: &Ui, r: Rect, data: &Panel<'_>, state: &mut State, s: f32) -> Option<Command> {
    let start = Rect::from_min_size(r.min, vec2(124. * s, r.height()));
    if data.running {
        if button(ui, start, "stop", "Stop queue", Some(RED), true, s) {
            return Some(Command::Stop);
        }
    } else {
        let playable = data.items.iter().any(|i| map_at(data, *i).is_some());
        if button(ui, start, "start", "Start queue", Some(PINK), playable, s) {
            return Some(Command::Start);
        }
    }
    if state.tab == Tab::Playlists {
        caption(
            ui,
            r.with_min_x(start.right() + 14. * s),
            "Load replaces the queue. Append adds to its end.",
            12. * s,
            SECONDARY,
        );
        return None;
    }
    let clear = r.with_min_x(r.right() - 80. * s);
    let shuffle = clear.translate(vec2(-88. * s, 0.));
    if button(ui, clear, "clear", "Clear", None, !data.items.is_empty(), s) {
        state.confirm = Some(Confirm::Clear);
    }
    button(
        ui,
        shuffle,
        "shuffle",
        "Shuffle",
        None,
        data.items.len() > 1,
        s,
    )
    .then_some(Command::Shuffle)
}

/// Cancel sits where Clear was, so a double click never confirms by accident.
fn confirmation(ui: &Ui, r: Rect, data: &Panel<'_>, state: &mut State, s: f32) -> Option<Command> {
    let queued = maps_label(data.items.len());
    let (question, label, action) = match state.confirm.clone()? {
        Confirm::Clear => (
            format!("Remove {queued} from the queue?"),
            "Clear queue",
            Command::Clear,
        ),
        Confirm::Overwrite(name) => (
            format!("Overwrite “{name}” with the current queue?"),
            "Overwrite",
            Command::Save(name),
        ),
        Confirm::Replace(index, name) => (
            format!("Replace {queued} with “{name}”?"),
            "Replace",
            Command::Load(index),
        ),
        Confirm::Delete(index, name) => (
            format!("Delete playlist “{name}”?"),
            "Delete",
            Command::Delete(index),
        ),
    };
    let bar = r.with_max_x(r.right() - 188. * s);
    ui.painter()
        .rect_filled(bar, 5. * s, SURFACE.lerp_to_gamma(RED, 0.14));
    caption(
        ui,
        bar.shrink2(vec2(12. * s, 0.)),
        &question,
        12.5 * s,
        TEXT,
    );
    let cancel = r.with_min_x(r.right() - 80. * s);
    let accept = r
        .with_min_x(r.right() - 180. * s)
        .with_max_x(cancel.left() - 8. * s);
    if button(ui, cancel, "cancel", "Cancel", None, true, s) {
        state.confirm = None;
        return None;
    }
    button(ui, accept, "accept", label, Some(RED), true, s).then_some(action)
}

/// Fixed-height virtualized rows, laying out only the visible range.
fn rows(
    ui: &Ui,
    list: Rect,
    salt: &str,
    count: usize,
    s: f32,
    contents: impl FnOnce(&mut Ui, std::ops::Range<usize>, f32),
) {
    if !list.is_positive() {
        return;
    }
    let row_h = (46. * s).round();
    let mut style = (**ui.style()).clone();
    style.spacing.item_spacing.y = ROW_GAP;
    // A reserved scroll bar keeps the row buttons reachable.
    style.spacing.scroll = egui::style::ScrollStyle::solid();
    let mut inner = Ui::new(
        ui.ctx().clone(),
        ui.id().with(salt),
        UiBuilder::new()
            .max_rect(list)
            .layer_id(ui.layer_id())
            .style(style),
    );
    inner.set_clip_rect(list.intersect(ui.clip_rect()));
    ScrollArea::vertical()
        .id_salt(salt)
        .auto_shrink([false, false])
        .show_rows(&mut inner, row_h, count, |ui, range| {
            contents(ui, range, row_h);
        });
}

fn names(ui: &Ui, r: Rect, map: &MapInfo, s: f32) {
    lines(
        ui,
        r,
        (&format!("{}  –  {}", map.title, map.artist), TEXT),
        (&format!("{}  ·  {}", map.version, map.creator), BLUE),
        s,
    );
}

fn lines(ui: &Ui, r: Rect, first: (&str, Color32), second: (&str, Color32), s: f32) {
    let middle = r.center().y;
    let top = Rect::from_x_y_ranges(r.x_range(), middle - 20. * s..=middle);
    let bottom = Rect::from_x_y_ranges(r.x_range(), middle..=middle + 18. * s);
    caption(ui, top, first.0, 13.5 * s, first.1);
    caption(ui, bottom, second.0, 11.5 * s, second.1);
}

fn empty(ui: &Ui, r: Rect, title: &str, hint: &str, s: f32) {
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    p.rect_filled(r, 6. * s, SURFACE.gamma_multiply(0.6));
    let c = r.center();
    let center = Align2::CENTER_CENTER;
    text(&p, c - vec2(0., 11. * s), center, title, 15. * s, TEXT);
    text(&p, c + vec2(0., 12. * s), center, hint, 12. * s, SECONDARY);
}

fn button(
    ui: &Ui,
    r: Rect,
    salt: impl std::hash::Hash,
    label: &str,
    accent: Option<Color32>,
    enabled: bool,
    s: f32,
) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(r, id(salt), sense);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    let lit = enabled && (response.hovered() || response.has_focus());
    let (fill, ink) = match accent {
        _ if !enabled => (RAISED.gamma_multiply(0.7), SECONDARY.gamma_multiply(0.6)),
        Some(color) if lit => (color.lerp_to_gamma(TEXT, 0.25), BACKGROUND),
        Some(color) => (color, BACKGROUND),
        None if lit => (CONTROL.lerp_to_gamma(TEXT, 0.12), TEXT),
        None => (CONTROL, TEXT),
    };
    ui.painter().rect_filled(r, 5. * s, fill);
    if response.has_focus() {
        ui.painter()
            .rect_stroke(r, 5. * s, Stroke::new(1.5 * s, TEXT), StrokeKind::Inside);
    }
    text(
        ui.painter(),
        r.center(),
        Align2::CENTER_CENTER,
        label,
        12.5 * s,
        ink,
    );
    enabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

#[allow(clippy::too_many_arguments)]
fn glyph_button(
    ui: &Ui,
    r: Rect,
    salt: impl std::hash::Hash,
    glyph: Glyph,
    label: &str,
    accent: Color32,
    enabled: bool,
    s: f32,
) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(r, id(salt), sense);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    let lit = enabled && (response.hovered() || response.has_focus());
    if lit {
        ui.painter().rect_filled(r, 5. * s, CONTROL);
    }
    let ink = if !enabled {
        SECONDARY.gamma_multiply(0.4)
    } else if lit {
        accent
    } else {
        SECONDARY
    };
    let c = r.center();
    match glyph {
        Glyph::Play => {
            ui.painter().add(egui::Shape::convex_polygon(
                vec![
                    c + vec2(-4., -6.) * s,
                    c + vec2(6.5, 0.) * s,
                    c + vec2(-4., 6.) * s,
                ],
                ink,
                Stroke::NONE,
            ));
        }
        Glyph::Cross => {
            for y in [-4.5, 4.5] {
                ui.painter().line_segment(
                    [c + vec2(-4.5, y) * s, c + vec2(4.5, -y) * s],
                    Stroke::new(1.7 * s, ink),
                );
            }
        }
    }
    if !enabled {
        return false;
    }
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(label)
        .clicked()
}

fn id(salt: impl std::hash::Hash) -> Id {
    Id::new("play-queue").with(salt)
}

/// A square control inset from the right edge of `r`.
fn square(r: Rect, inset: f32, size: f32) -> Rect {
    Rect::from_center_size(
        pos2(r.right() - inset - size * 0.5, r.center().y),
        egui::Vec2::splat(size),
    )
}

fn button_slot(r: Rect, inset: f32, width: f32, s: f32) -> Rect {
    Rect::from_center_size(
        pos2(r.right() - inset - width * 0.5, r.center().y),
        vec2(width, 30. * s),
    )
}

fn map_at<'a>(data: &Panel<'a>, item: Option<usize>) -> Option<&'a MapInfo> {
    data.maps.get(item?)
}

fn length(map: &MapInfo) -> f64 {
    if map.duration_ms.is_finite() {
        map.duration_ms.max(0.)
    } else {
        0.
    }
}

fn duration(ms: f64) -> String {
    let total = (ms / 1000.).round() as u64;
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

fn maps_label(count: usize) -> String {
    format!("{count} {}", if count == 1 { "map" } else { "maps" })
}

/// Converts an insertion gap into the index held once the source row is removed.
fn destination(from: usize, slot: usize) -> usize {
    if slot > from { slot - 1 } else { slot }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drop_gap_gives_the_final_index() {
        assert_eq!(destination(2, 0), 0);
        assert_eq!(destination(2, 2), 2);
        assert_eq!(destination(2, 3), 2);
        assert_eq!(destination(2, 5), 4);
    }

    #[test]
    fn durations_show_hours_only_when_needed() {
        assert_eq!(duration(0.), "0:00");
        assert_eq!(duration(65_400.), "1:05");
        assert_eq!(duration(3_661_000.), "1:01:01");
    }
}
