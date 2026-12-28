//! The keys: those of the game, of each mode and every command. A click on a
//! key waits for the next one, and two that meet can swap.
use super::{
    Host, Pane,
    page::{Mark, Nav, link},
    row,
    shell::head,
    shortcuts::{self, Chord, Clash, Command},
};
use crate::{
    finder::{fold, marked, same},
    theme::*,
};
use egui::{
    Align2, Color32, Context, Event, Id, Key, Modifiers, Rect, Sense, Ui, UiBuilder, pos2, vec2,
};
use ritsu_contracts::{NativeKeys, Settings, mania_keys::MAX_COLUMNS, profiles::Ruleset};
use ritsu_framework::{
    keyboard,
    ui::{
        Label, Panel, Region,
        drawing::{self, Drawing},
        kit::{self, Button, Field, Kind, Scroll, Slider},
        press_with,
    },
};
use ritsu_lang::{fill, tr};

const PANE: f32 = 78.;
const NAV: f32 = 23.;
const LEFT: f32 = 2.8;
const WIDTH: f32 = 48.6;
const LINE: f32 = 5.;
const GAP: f32 = 0.6;
/// A conflict, under its key.
const CLASH: f32 = 8.4;

/// What a key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Bind {
    Hit(usize),
    Mode(Ruleset, usize),
    Command(Command),
}

#[derive(Default)]
pub(super) struct State {
    waits: Option<Bind>,
    /// What the key that was pressed meets.
    clash: Option<Clash>,
    /// Shift, Ctrl or Alt, down with nothing else yet.
    lone: Option<Key>,
    search: String,
    /// Of the mania layout shown, 0 until it is chosen.
    columns: u8,
    to: Option<&'static str>,
    at: &'static str,
}
impl State {
    pub fn waits(&self) -> bool {
        self.waits.is_some()
    }
    pub fn stop(&mut self) {
        self.waits = None;
        self.clash = None;
        self.lone = None;
        keyboard::arm(false);
    }
    #[cfg(test)]
    pub fn search(&mut self, text: &str) {
        self.search = text.into();
    }
    fn columns(&self) -> u8 {
        if self.columns == 0 { 4 } else { self.columns }
    }
}

enum Source {
    Hits,
    Mode(Ruleset),
    Commands(&'static str),
}
struct Section {
    id: &'static str,
    /// Under Gameplay in the list.
    inside: bool,
    parts: &'static [(&'static str, Source)],
}
const SECTIONS: &[Section] = &[
    Section {
        id: "global",
        inside: false,
        parts: &[
            ("set.keys.general", Source::Commands("GENERAL")),
            ("set.keys.menu", Source::Commands("MAIN MENU")),
        ],
    },
    Section {
        id: "gameplay",
        inside: false,
        parts: &[
            ("set.keys.playing", Source::Commands("GAMEPLAY")),
            ("set.keys.launch", Source::Commands("LAUNCH")),
            ("set.keys.pause", Source::Commands("PAUSE MENU")),
            ("set.keys.replay", Source::Commands("REPLAY")),
        ],
    },
    Section {
        id: "osu",
        inside: true,
        parts: &[("set.keys.hits", Source::Hits)],
    },
    Section {
        id: "taiko",
        inside: true,
        parts: &[("set.keys.hits", Source::Mode(Ruleset::Taiko))],
    },
    Section {
        id: "catch",
        inside: true,
        parts: &[("set.keys.moves", Source::Mode(Ruleset::Catch))],
    },
    Section {
        id: "mania",
        inside: true,
        parts: &[("set.keys.layout", Source::Mode(Ruleset::Mania))],
    },
    Section {
        id: "select",
        inside: false,
        parts: &[("set.keys.select", Source::Commands("SONG SELECT"))],
    },
    Section {
        id: "workshop",
        inside: false,
        parts: &[("set.keys.workshop", Source::Commands("SKIN WORKSHOP"))],
    },
];
impl Section {
    fn name(&self) -> &'static str {
        match self.id {
            "global" => tr("set.keys.global"),
            "gameplay" => tr("set.keys.gameplay"),
            "osu" => "osu!",
            "taiko" => "osu!taiko",
            "catch" => "osu!catch",
            "mania" => "osu!mania",
            "select" => tr("set.keys.select"),
            _ => tr("set.keys.workshop"),
        }
    }
    fn mark(&self) -> Mark {
        let drawing = |drawing: Drawing| Mark::Drawing(drawing);
        match self.id {
            "global" => drawing(drawing::GLOBE),
            "gameplay" => drawing(drawing::GAMEPAD),
            "osu" => Mark::Mode(Ruleset::Osu),
            "taiko" => Mark::Mode(Ruleset::Taiko),
            "catch" => Mark::Mode(Ruleset::Catch),
            "mania" => Mark::Mode(Ruleset::Mania),
            "select" => drawing(drawing::LIST),
            _ => drawing(drawing::BRUSH),
        }
    }
}

impl Source {
    fn binds(&self, columns: u8, s: &Settings) -> Vec<Bind> {
        match self {
            Self::Hits => vec![Bind::Hit(0), Bind::Hit(1)],
            Self::Mode(mode) => {
                let count = mode_keys(&s.native_keys, *mode, columns).len();
                (0..count).map(|n| Bind::Mode(*mode, n)).collect()
            }
            Self::Commands(section) => {
                let all = shortcuts::ALL.iter().copied();
                all.filter(|command| command.section() == *section)
                    .map(Bind::Command)
                    .collect()
            }
        }
    }
}

fn mode_keys(keys: &NativeKeys, mode: Ruleset, columns: u8) -> &[u16] {
    match mode {
        Ruleset::Taiko => &keys.taiko,
        Ruleset::Catch => &keys.catch,
        _ => keys.mania.keys(columns),
    }
}

impl Bind {
    fn name(self) -> String {
        let named = |keys: &[&'static str], n: usize| tr(keys[n]).to_owned();
        match self {
            Self::Hit(n) => fill("set.keys.hit", &[("n", &(n + 1))]),
            Self::Mode(Ruleset::Taiko, n) => named(
                &[
                    "set.keys.left_rim",
                    "set.keys.left_centre",
                    "set.keys.right_centre",
                    "set.keys.right_rim",
                ],
                n,
            ),
            Self::Mode(Ruleset::Catch, n) => named(
                &[
                    "set.keys.left",
                    "set.keys.right",
                    "set.keys.dash",
                    "set.keys.other_left",
                    "set.keys.other_right",
                    "set.keys.other_dash",
                ],
                n,
            ),
            Self::Mode(_, n) => fill("set.keys.column", &[("n", &(n + 1))]),
            Self::Command(command) => command.name().to_owned(),
        }
    }
    fn code(self, s: &Settings, columns: u8) -> u16 {
        match self {
            Self::Hit(n) => s.keys[n],
            Self::Mode(mode, n) => mode_keys(&s.native_keys, mode, columns)[n],
            Self::Command(_) => 0,
        }
    }
    fn cap(self, s: &Settings, columns: u8) -> String {
        match self {
            Self::Command(command) => command.binding(s).label(),
            _ => keyboard::label(self.code(s, columns)),
        }
    }
    fn changed(self, s: &Settings, columns: u8) -> bool {
        match self {
            Self::Command(command) => command.changed(s),
            _ => self.code(s, columns) != self.code(&Settings::default(), columns),
        }
    }
    /// The usual key, when nothing else has it.
    fn reset(self, s: &mut Settings, columns: u8) -> Result<(), Clash> {
        match self {
            Self::Command(command) => shortcuts::reset(s, command),
            _ => set(s, self, self.code(&Settings::default(), columns), columns),
        }
    }
}

/// Gives this key of the keyboard to a hit or a column.
fn set(s: &mut Settings, bind: Bind, code: u16, columns: u8) -> Result<(), Clash> {
    let reserved =
        |mode| code == 27 || code == 32 && matches!(mode, Ruleset::Taiko | Ruleset::Catch);
    match bind {
        Bind::Hit(n) => {
            if s.keys[1 - n] == code {
                return Err(Clash::Key(Bind::Hit(1 - n), code));
            }
            let mut next = s.clone();
            next.keys[n] = code;
            shortcuts::validate(&next).map_err(|_| Clash::Never("set.keys.gameplay_command"))?;
            *s = next;
        }
        Bind::Mode(mode, n) => {
            if !keyboard::valid(code) || reserved(mode) {
                return Err(Clash::Never("set.keys.reserved"));
            }
            let keys = mode_keys(&s.native_keys, mode, columns);
            if let Some(other) = keys.iter().position(|key| *key == code)
                && other != n
            {
                return Err(Clash::Key(Bind::Mode(mode, other), code));
            }
            write(&mut s.native_keys, mode, n, code, columns)?;
        }
        Bind::Command(_) => {}
    }
    Ok(())
}
fn write(
    keys: &mut NativeKeys,
    mode: Ruleset,
    n: usize,
    code: u16,
    columns: u8,
) -> Result<(), Clash> {
    match mode {
        Ruleset::Taiko => keys.taiko[n] = code,
        Ruleset::Catch => keys.catch[n] = code,
        _ if !keys.mania.bind(columns, n, code) => {
            return Err(Clash::Never("set.keys.reserved"));
        }
        _ => {}
    }
    Ok(())
}

/// Each takes the key of the other.
fn swap(s: &mut Settings, bind: Bind, clash: Clash, columns: u8) -> Result<(), Clash> {
    match (bind, clash) {
        (Bind::Command(command), Clash::Command(other, chord)) => {
            shortcuts::swap(s, command, other, chord)
        }
        (Bind::Hit(_), Clash::Key(..)) => {
            s.keys.swap(0, 1);
            Ok(())
        }
        (Bind::Mode(mode, n), Clash::Key(Bind::Mode(_, other), code)) => {
            let mine = bind.code(s, columns);
            match mode {
                Ruleset::Taiko => s.native_keys.taiko.swap(n, other),
                Ruleset::Catch => s.native_keys.catch.swap(n, other),
                _ => {
                    // A free key in between: a layout never has the same twice.
                    let layout = mode_keys(&s.native_keys, mode, columns).to_vec();
                    let free = (65..=90).find(|key| !layout.contains(key));
                    let free = free.ok_or(Clash::Never("set.keys.reserved"))?;
                    for (n, code) in [(other, free), (n, code), (other, mine)] {
                        write(&mut s.native_keys, mode, n, code, columns)?;
                    }
                }
            }
            Ok(())
        }
        (_, clash) => Err(clash),
    }
}

/// While a key is awaited, nothing else hears the keyboard.
pub(super) fn capture(host: &mut Host, ctx: &Context) {
    let Some(bind) = host.keys.waits else {
        return;
    };
    let raw = !matches!(bind, Bind::Command(_));
    keyboard::arm(raw);
    if !ctx.input(|i| i.focused) || host.pane != Pane::Keys {
        host.keys.stop();
        return;
    }
    let mut lone = host.keys.lone;
    let pressed = ctx.input_mut(|i| {
        let pressed = i.events.iter().find_map(|event| match event {
            // For a shortcut, Ctrl may only come before the letter: it counts
            // by itself once it is released.
            Event::Key { key, pressed, .. } if !raw && keyboard::modifier(*key) => {
                if *pressed {
                    lone = Some(*key);
                    return None;
                }
                lone.take_if(|held| held == key)
                    .map(|key| (key, Modifiers::NONE))
            }
            Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } => {
                lone = None;
                Some((*key, *modifiers))
            }
            _ => None,
        });
        i.events.retain(|event| {
            !matches!(
                event,
                Event::Key { .. } | Event::Text(_) | Event::Paste(_) | Event::Copy | Event::Cut
            )
        });
        pressed
    });
    host.keys.lone = lone;
    if pressed.is_some_and(|(key, _)| key == Key::Escape) {
        host.keys.stop();
        return;
    }
    let columns = host.keys.columns();
    let result = match bind {
        Bind::Command(command) => pressed.map(|(key, modifiers)| {
            shortcuts::bind(&mut host.now, command, Chord::new(key, modifiers))
        }),
        _ => {
            let code =
                keyboard::take().or_else(|| pressed.and_then(|(key, _)| keyboard::fallback(key)));
            code.map(|code| set(&mut host.now, bind, code, columns))
        }
    };
    match result {
        Some(Ok(())) => host.keys.stop(),
        Some(Err(clash)) => host.keys.clash = Some(clash),
        None => {}
    }
}

/// The large button of the page.
pub(super) fn configure(host: &mut Host, ui: &mut Ui, rect: Rect, u: f32) {
    let id = Id::new("set-configure");
    let violet = Color32::from_rgb(88, 50, 200);
    let hit = Button::new(tr("set.keys.go"), Kind::Normal)
        .color(violet, TEXT)
        .icon(crate::controls::Icon::Settings)
        .show(ui, id, rect, u);
    if hit.clicked {
        host.pane = Pane::Keys;
        host.keys.search.clear();
        host.keys.to = Some("global");
    }
}

enum What {
    Section(&'static Section),
    Part(&'static Section, usize, bool),
    Columns,
    Bind(Bind),
    Nothing,
}

fn found(bind: Bind, title: &str, cap: &str, words: &[String]) -> bool {
    if words.is_empty() {
        return true;
    }
    let mut text = format!("{title} {} {cap}", bind.name());
    if let Bind::Command(command) = bind {
        text += &ritsu_lang::with("en", || format!(" {}", command.name()));
    }
    let text = format!(" {}", fold(&text));
    // One letter is a key.
    let has = |word: &str| {
        if word.len() > 1 {
            text.contains(word)
        } else {
            fold(cap).split(' ').any(|part| part == word)
        }
    };
    words
        .iter()
        .all(|word| same(word).iter().any(|word| has(word)))
}

/// `rect` starts after the rail of the categories.
pub(super) fn show(host: &mut Host, ui: &mut Ui, rect: Rect, u: f32) {
    let here = host.pane == Pane::Keys;
    if here && !host.keys.waits() {
        let ctx = ui.ctx();
        if ritsu_framework::ui::escape(ctx, Id::new("settings-keys")) {
            host.pane = Pane::None;
        }
        if !host.keys.search.is_empty()
            && ritsu_framework::ui::escape(ctx, Id::new("settings-keys-search"))
        {
            host.keys.search.clear();
        }
    }
    let rect = rect.with_max_x(rect.left() + PANE * u);
    let nav = rect.with_max_x(rect.left() + NAV * u);
    let pane = rect.with_min_x(nav.right());
    ui.painter().rect_filled(nav, 0, super::shell::SIDE);
    head(host, ui, pane, u, tr("set.keys.title"));
    let left = pane.left() + LEFT * u;
    let hint = Rect::from_min_size(pos2(left, pane.top() + 5.8 * u), vec2(WIDTH, 2.2) * u);
    let label = Label::new(1.45 * u, SECONDARY);
    label.paint(
        ui.painter(),
        Region::new(hint),
        Align2::LEFT_CENTER,
        tr("set.keys.hint"),
    );
    let field = Rect::from_min_size(pos2(left, hint.bottom() + 0.6 * u), vec2(WIDTH, 4.4) * u);
    let id = Id::new("settings-keys-field");
    if here && shortcuts::consume(ui.ctx(), Command::FindSettings) {
        ui.memory_mut(|m| m.request_focus(id));
    }
    let hint = tr("set.keys.search");
    Field::new(hint)
        .fill(row::FIELD)
        .most(60)
        .show(ui, id, field, u, &mut host.keys.search);
    let words = fold(&host.keys.search);
    let words: Vec<_> = words.split_whitespace().map(str::to_owned).collect();

    let lines = plan(host, &words);
    let body = pane.with_min_y(field.bottom() + 1.2 * u);
    let view = body.height() / u;
    let mut height = lines.last().map_or(0., |(top, height, _)| top + height) + 3.;
    let last = lines.iter().rev().find_map(|(top, _, what)| match what {
        What::Section(_) => Some(*top),
        _ => None,
    });
    if let Some(last) = last.filter(|_| words.is_empty()) {
        height = height.max(last + view);
    }
    let id = Id::new("settings-keys-scroll");
    let mut scroll = Scroll::load(ui, id);
    if let Some(to) = host.keys.to.take() {
        let place = lines
            .iter()
            .find(|(_, _, what)| matches!(what, What::Section(section) if section.id == to));
        if let Some((top, _, _)) = place {
            scroll.lead(top * u);
        }
    }
    scroll.update(ui, id, body, height * u, u);
    let offset = scroll.offset();
    let sight = offset / u + 0.3 * view;
    for (top, _, what) in &lines {
        if let What::Section(section) = what
            && (*top <= sight || host.keys.at.is_empty())
        {
            host.keys.at = section.id;
        }
    }
    let before = host.keys.waits;
    let mut rows = ui.new_child(UiBuilder::new().max_rect(body));
    rows.shrink_clip_rect(body);
    for (top, height, what) in &lines {
        let y = body.top() + top * u - offset;
        let place = Rect::from_min_size(pos2(left, y), vec2(WIDTH, *height) * u);
        if place.bottom() < body.top() - 20. * u || y > body.bottom() + 20. * u {
            continue;
        }
        line(host, &rows, what, place, u, &words);
    }
    scroll.save(ui, id);
    // A click elsewhere is not a key.
    let clicked = ui.input(|i| i.pointer.primary_released());
    if clicked && before.is_some() && host.keys.waits == before && !host.keys.clash_kept(ui, body) {
        host.keys.stop();
    }
    sections(host, ui, nav, u, &words);
}

impl State {
    /// The pointer is over the conflict, whose buttons answer for themselves.
    fn clash_kept(&self, ui: &Ui, body: Rect) -> bool {
        self.clash.is_some() && ui.rect_contains_pointer(body)
    }
}

/// Everything that shows: its top, its height, and what it is.
fn plan(host: &Host, words: &[String]) -> Vec<(f32, f32, What)> {
    let columns = host.keys.columns();
    let mut lines = vec![];
    let mut y = 0.;
    for section in SECTIONS {
        let mut titled = false;
        for (n, (title, source)) in section.parts.iter().enumerate() {
            let title = format!("{} {}", section.name(), tr(title));
            let mut binds = source.binds(columns, &host.now);
            binds.retain(|bind| found(*bind, &title, &bind.cap(&host.now, columns), words));
            if binds.is_empty() {
                continue;
            }
            if !titled {
                titled = true;
                y += if lines.is_empty() { 0. } else { 3. };
                lines.push((y, 4., What::Section(section)));
                y += 4.;
            }
            let changed = binds.iter().any(|bind| bind.changed(&host.now, columns));
            lines.push((y, 4.3, What::Part(section, n, changed)));
            y += 4.3;
            if matches!(source, Source::Mode(Ruleset::Mania)) {
                lines.push((y, 6., What::Columns));
                y += 6. + GAP;
            }
            for bind in binds {
                let clash = host.keys.waits == Some(bind) && host.keys.clash.is_some();
                let height = LINE + if clash { CLASH } else { 0. };
                lines.push((y, height, What::Bind(bind)));
                y += height + GAP;
            }
        }
    }
    if lines.is_empty() {
        lines.push((0., 4., What::Nothing));
    }
    lines
}

fn line(host: &mut Host, ui: &Ui, what: &What, place: Rect, u: f32, words: &[String]) {
    let p = ui.painter();
    let columns = host.keys.columns();
    match what {
        What::Section(section) => {
            let cell = place.with_max_y(place.top() + 3.6 * u);
            let label = Label::new(2.6 * u, TEXT).bold();
            label.paint(p, Region::new(cell), Align2::LEFT_CENTER, section.name());
        }
        What::Part(section, n, changed) => {
            let cell = place.with_min_y(place.top() + 1.4 * u);
            let cell = cell.with_max_y(cell.top() + 2.2 * u);
            let (title, source) = &section.parts[*n];
            let label = Label::new(1.6 * u, LILAC);
            label.paint(p, Region::new(cell), Align2::LEFT_CENTER, tr(title));
            let id = Id::new(("set-keys-part", section.id, *n));
            let mut right = cell.right();
            if *changed && link(ui, id, &mut right, cell, u, tr("set.reset_part")) {
                host.keys.stop();
                let binds = source.binds(columns, &host.now);
                reset_all(&mut host.now, &binds, columns);
            }
        }
        What::Columns => {
            let mut count = f64::from(columns);
            let most = MAX_COLUMNS as f64;
            let slider = Slider::new(tr("set.keys.columns"), 1., most, 1.);
            if slider.show(ui, Id::new("set-columns"), place, u, &mut count) {
                host.keys.stop();
                host.keys.columns = count as u8;
            }
        }
        What::Bind(bind) => bind_row(host, ui, *bind, place, u, words),
        What::Nothing => {
            let label = Label::new(1.6 * u, SECONDARY);
            let text = fill("set.keys.none", &[("text", &host.keys.search.trim())]);
            label.paint(p, Region::new(place), Align2::LEFT_CENTER, &text);
        }
    }
}

/// All at once: one key may wait for another to move first.
fn reset_all(s: &mut Settings, binds: &[Bind], columns: u8) {
    for _ in 0..binds.len() {
        let mut left = false;
        for bind in binds {
            if bind.changed(s, columns)
                && let Err(clash) = bind.reset(s, columns)
            {
                let mut next = s.clone();
                if swap(&mut next, *bind, clash, columns).is_ok() {
                    *s = next;
                }
                left = true;
            }
        }
        if !left {
            return;
        }
    }
}

fn bind_row(host: &mut Host, ui: &Ui, bind: Bind, place: Rect, u: f32, words: &[String]) {
    let columns = host.keys.columns();
    let id = Id::new(("set-key", format!("{bind:?}")));
    let waits = host.keys.waits == Some(bind);
    let changed = bind.changed(&host.now, columns);
    row::surface(ui, id, place, u, SURFACE, changed.then_some(GOLD));
    let p = ui.painter();
    let top = place.with_max_y(place.top() + LINE * u);
    let inner = top.shrink2(vec2(1.6 * u, 0.));
    let text = if waits {
        tr("set.keys.press").to_owned()
    } else {
        bind.cap(&host.now, columns)
    };
    let label = Label::new(1.5 * u, TEXT).bold();
    let width = (label.measure(ui.ctx(), &text).x + 2.4 * u).max(4.4 * u);
    let cap = Align2::RIGHT_CENTER.align_size_within_rect(vec2(width, 3.2 * u), inner);
    let shape = Panel::new(CONTROL).rounded(0.6 * u);
    let hit = press_with(ui, id, &shape, cap, Sense::click());
    let fill = CONTROL.lerp_to_gamma(HOVER, hit.hover);
    shape_of(fill, u).paint(p, Region::new(cap));
    if waits {
        shape.ring(0.2 * u, PINK).paint(p, Region::new(cap));
    } else {
        hit.ring(p, shape, cap, u);
    }
    label.paint(p, Region::new(cap), Align2::CENTER_CENTER, &text);
    let name = inner.with_max_x(cap.left() - u);
    let label = Label::new(row::NAME * u, TEXT);
    marked(p, label, Region::new(name), &bind.name(), words);
    if hit.clicked {
        host.keys.stop();
        if !waits {
            host.keys.waits = Some(bind);
            // The key that opened it is not the answer.
            ui.memory_mut(|m| m.surrender_focus(id));
        }
    }
    if changed && !waits && kit::reset(ui, id, top.right_center() + vec2(2.9 * u, 0.), u) {
        match bind.reset(&mut host.now, columns) {
            Ok(()) => host.keys.stop(),
            Err(clash) => {
                host.keys.waits = Some(bind);
                host.keys.clash = Some(clash);
            }
        }
    }
    if let Some(clash) = host.keys.clash.filter(|_| waits) {
        let under = place.with_min_y(top.bottom()).shrink2(vec2(1.6 * u, 0.));
        clash_row(host, ui, bind, clash, under, u);
    }
}
fn shape_of(fill: Color32, u: f32) -> Panel {
    Panel::new(fill).rounded(0.6 * u)
}

fn clash_row(host: &mut Host, ui: &Ui, bind: Bind, clash: Clash, rect: Rect, u: f32) {
    let said = clash.say();
    let label = Label::new(1.45 * u, Color32::from_rgb(255, 176, 190));
    let line = rect.with_max_y(rect.top() + 2.6 * u);
    label.paint(ui.painter(), Region::new(line), Align2::LEFT_CENTER, &said);
    let foot = Rect::from_min_size(
        pos2(rect.left(), line.bottom() + 0.6 * u),
        vec2(rect.width(), 3.8 * u),
    );
    let half = (foot.width() - 0.8 * u) * 0.5;
    let id = Id::new("set-key-clash");
    let keep = foot.with_max_x(foot.left() + half);
    let button = Button::new(tr("set.keys.keep"), Kind::Normal);
    if button.show(ui, id.with("keep"), keep, u).clicked {
        host.keys.stop();
    }
    if matches!(clash, Clash::Never(_)) {
        return;
    }
    let other = foot.with_min_x(foot.right() - half);
    let button = Button::new(tr("set.keys.swap"), Kind::Primary);
    if button.show(ui, id.with("swap"), other, u).clicked {
        let columns = host.keys.columns();
        match swap(&mut host.now, bind, clash, columns) {
            Ok(()) => host.keys.stop(),
            Err(clash) => host.keys.clash = Some(clash),
        }
    }
}

impl Clash {
    fn say(self) -> String {
        match self {
            Self::Never(key) => tr(key).to_owned(),
            Self::Command(other, chord) => fill(
                "set.keys.used",
                &[("key", &chord.label()), ("name", &other.name())],
            ),
            Self::Key(other, code) => fill(
                "set.keys.used",
                &[("key", &keyboard::label(code)), ("name", &other.name())],
            ),
        }
    }
}

fn sections(host: &mut Host, ui: &Ui, rect: Rect, u: f32, words: &[String]) {
    let columns = host.keys.columns();
    let mut y = rect.top() + 1.2 * u;
    for section in SECTIONS {
        let place = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), 3.8 * u));
        y += 3.8 * u;
        let count = (!words.is_empty()).then(|| {
            let parts = section.parts.iter().map(|(title, source)| {
                let title = format!("{} {}", section.name(), tr(title));
                let binds = source.binds(columns, &host.now).into_iter();
                binds
                    .filter(|b| found(*b, &title, &b.cap(&host.now, columns), words))
                    .count()
            });
            parts.sum()
        });
        let nav = Nav {
            icon: section.mark(),
            name: section.name(),
            on: host.keys.at == section.id,
            found: count,
            indent: if section.inside { 2. } else { 0. },
        };
        if nav.show(ui, Id::new(("settings-keys-nav", section.id)), place, u) {
            host.keys.to = Some(section.id);
        }
    }
    let foot = Rect::from_min_size(
        pos2(rect.left() + 1.8 * u, rect.bottom() - 6. * u),
        vec2(rect.width() - 3.6 * u, 4. * u),
    );
    let button = Button::new(tr("set.back"), Kind::Normal);
    if button
        .show(ui, Id::new("settings-keys-back"), foot, u)
        .clicked
    {
        host.pane = Pane::None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_is_in_one_section() {
        let s = Settings::default();
        let parts = SECTIONS.iter().flat_map(|section| section.parts);
        let all: Vec<_> = parts.flat_map(|(_, source)| source.binds(4, &s)).collect();
        for &command in shortcuts::ALL {
            let here = all.iter().filter(|bind| **bind == Bind::Command(command));
            assert_eq!(here.count(), 1, "{command:?}");
        }
    }

    #[test]
    fn a_key_already_used_can_be_swapped() {
        let mut s = Settings::default();
        let [first, second] = s.keys;
        let clash = set(&mut s, Bind::Hit(0), second, 4).unwrap_err();
        assert_eq!(s.keys, [first, second]);
        swap(&mut s, Bind::Hit(0), clash, 4).unwrap();
        assert_eq!(s.keys, [second, first]);

        for mode in [Ruleset::Taiko, Ruleset::Catch, Ruleset::Mania] {
            let before = mode_keys(&s.native_keys, mode, 4).to_vec();
            let clash = set(&mut s, Bind::Mode(mode, 0), before[2], 4).unwrap_err();
            swap(&mut s, Bind::Mode(mode, 0), clash, 4).unwrap();
            let after = mode_keys(&s.native_keys, mode, 4);
            assert_eq!((after[0], after[2]), (before[2], before[0]), "{mode:?}");
        }
        // The other layouts of mania stay as they were.
        let usual = NativeKeys::default();
        assert_eq!(s.native_keys.mania.keys(5), usual.mania.keys(5));
        reset_all(
            &mut s,
            &Source::Mode(Ruleset::Mania).binds(4, &Settings::default()),
            4,
        );
        assert_eq!(s.native_keys.mania.keys(4), usual.mania.keys(4));
    }

    #[test]
    fn native_layouts_do_not_share_conflicts() {
        let mut s = Settings::default();
        assert!(set(&mut s, Bind::Mode(Ruleset::Taiko, 0), 32, 4).is_err());
        assert!(set(&mut s, Bind::Mode(Ruleset::Mania, 0), 32, 4).is_ok());
        assert!(set(&mut s, Bind::Mode(Ruleset::Mania, 1), 32, 4).is_err());
        assert_eq!(s.native_keys.mania.keys(5), [68, 70, 32, 74, 75]);
        assert!(set(&mut s, Bind::Mode(Ruleset::Catch, 0), 68, 4).is_ok());
    }

    #[test]
    fn a_search_finds_a_name_or_a_key() {
        let s = Settings::default();
        let words = |text: &str| -> Vec<String> {
            fold(text).split_whitespace().map(str::to_owned).collect()
        };
        let retry = Bind::Command(Command::Retry);
        let has = |text: &str| found(retry, "Gameplay", &retry.cap(&s, 4), &words(text));
        assert!(has("retry") && has("r") && has("recommencer"));
        assert!(!has("t") && !has("volume"));
    }
}
