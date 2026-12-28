//! What a right click offers, the kinds of a new profile and the questions.
use super::{blocks::*, *};
use egui::{Align2, Sense, text::CCursor, text_edit::TextEditState, text_selection::CCursorRange};
use ritsu_contracts::profiles::{
    page::{Banner, Counting, Reach},
    report::Entry as Play,
};
use ritsu_framework::ui::{
    kit::{self, Bubble, Button, Entry, Field, Kind as Look9},
    press_with,
};

/// What the open menu is about.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Subject {
    /// What counts for the pp.
    Counting,
    Banner,
    Picture,
    Profile(String),
    /// All of them, when the page has no room for them.
    Profiles,
    Play(usize),
    /// Where this play can go.
    Move(usize),
}

/// A question in front of the page.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Dialog {
    /// The country, and what is typed to find another.
    Flag(String, String),
    Speedrun(String),
    Archive(String),
    /// Another profile than the one in use, and its new name.
    Name(String, String),
}

/// The name being written.
#[derive(Clone, Debug)]
pub(super) struct Naming {
    pub id: String,
    pub text: String,
    pub fresh: bool,
}

/// Flags offered at once. Any other country is written.
/// Flags on a line of the choice, and lines without scrolling.
const ACROSS: usize = 9;
const DOWN: usize = 5;

fn owner() -> Id {
    Id::new("profile-menu")
}

/// Selects all of a field that has just opened.
pub(super) fn take_all(ctx: &Context, id: Id, text: &str) {
    ctx.memory_mut(|m| m.request_focus(id));
    let mut state = TextEditState::load(ctx, id).unwrap_or_default();
    let end = CCursor::new(text.chars().count());
    let range = CCursorRange::two(CCursor::new(0), end);
    state.cursor.set_char_range(Some(range));
    state.store(ctx, id);
}

/// "New profile", then "New profile 2", among these names.
fn free_name(cards: &[Card], base: &str, first: bool) -> String {
    let taken = |name: &str| {
        cards
            .iter()
            .any(|card| card.name.to_lowercase() == name.to_lowercase())
    };
    if first && !taken(base) {
        return base.into();
    }
    let from = if first { 2 } else { 1 };
    (from..)
        .map(|n| format!("{base} {n}"))
        .find(|name| !taken(name))
        .unwrap_or_default()
}

impl Dialog {
    pub(super) fn flag(country: &str) -> Self {
        Self::Flag(flags::code(country), String::new())
    }
}

/// The flags whose country has this in its name, or these two letters.
fn found(search: &str) -> Vec<&'static str> {
    let fold = |text: &str| crate::finder::words::fold(text.trim());
    let search = fold(search);
    let mut all: Vec<_> = flags::all()
        .map(|key| (fold(tr(key)), key))
        .filter(|(name, key)| {
            name.contains(&search) || flags::letters(key).eq_ignore_ascii_case(&search)
        })
        .collect();
    // The one with these letters, then the names that start like this.
    all.sort_by_cached_key(|(name, key)| {
        let exact = flags::letters(key).eq_ignore_ascii_case(&search);
        (!exact, !name.starts_with(&search), name.clone())
    });
    all.into_iter()
        .map(|(_, key)| flags::letters(key))
        .collect()
}

fn choose(ui: &mut Ui, id: Id, area: Rect, facts: &Facts<'_>, code: &mut String, search: &str) {
    let u = facts.u;
    let mut all: Vec<String> = found(search).into_iter().map(String::from).collect();
    // A country without a flag here keeps its two letters.
    let typed = flags::code(search);
    if all.is_empty() && search.trim().len() == 2 && typed.len() == 2 {
        all.push(typed);
    }
    if all.is_empty() {
        let label = Label::new(1.6 * u, SECONDARY);
        let cell = Region::new(area);
        let text = tr("prof.ask.no_country");
        label.paint(ui.painter(), cell, Align2::CENTER_CENTER, text);
        return;
    }
    let step = vec2((area.width() - 1.2 * u) / ACROSS as f32, 5. * u);
    let content = all.len().div_ceil(ACROSS) as f32 * step.y;
    let id = id.with("flags");
    let mut scroll = Scroll::load(ui, id);
    if ui.data_mut(|d| {
        let last = d.get_temp_mut_or_default::<String>(id);
        std::mem::replace(last, search.into()) != search
    }) {
        scroll.set(0.);
    }
    scroll.update(ui, id, area, content, u);
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(area));
    inside.set_clip_rect(area.intersect(ui.clip_rect()));
    let ui = &inside;
    for (i, country) in all.iter().enumerate() {
        let place = vec2((i % ACROSS) as f32, (i / ACROSS) as f32) * step;
        let min = area.min + place - vec2(0., scroll.offset());
        let cell = Rect::from_min_size(min, step - vec2(0.6, 0.6) * u);
        if !cell.intersects(area) {
            continue;
        }
        let shape = Panel::new(CONTROL).rounded(0.8 * u);
        let hit = press_with(ui, id.with(country), &shape, cell, Sense::click());
        let fill = CONTROL.lerp_to_gamma(HOVER, hit.hover);
        let mut back = Panel::new(fill).rounded(0.8 * u);
        if code == country {
            back = back.border(0.25 * u, facts.tone.accent);
        }
        back.paint(ui.painter(), Region::new(cell));
        let flag = Rect::from_center_size(cell.center(), vec2(3.9, 2.6) * u);
        flags::paint(ui.painter(), flag, country);
        hit.ring(ui.painter(), shape, cell, u);
        kit::tip(ui, &hit, u, flags::name(country).unwrap_or(country));
        if hit.clicked {
            code.clone_from(country);
        }
    }
    scroll.save(ui, id);
}

impl Page {
    pub(super) fn ask(&mut self, ctx: &Context, subject: Subject) {
        let at = ctx.input(|i| i.pointer.latest_pos()).unwrap_or_default();
        self.menu = Some(subject);
        Menu::open(ctx, owner(), at);
    }

    pub(super) fn start_naming(&mut self, card: &Card) {
        self.naming = Some(Naming {
            id: card.id.clone(),
            text: card.name.clone(),
            fresh: true,
        });
    }
    pub(super) fn rename(&mut self, facts: &Facts<'_>) {
        let Some(naming) = self.naming.take() else {
            return;
        };
        let name = naming.text.trim().to_owned();
        let same = |card: &&Card| card.id == naming.id;
        let old = facts.cards.iter().find(same).map(|card| card.name.as_str());
        if name.is_empty() || old == Some(name.as_str()) {
            return;
        }
        let other = facts.cards.iter().filter(|card| card.id != naming.id);
        let mut other = other.map(|card| card.name.to_lowercase());
        if other.any(|known| known == name.to_lowercase()) {
            self.push(Do::Say(tr("prof.name_taken").into()));
            return;
        }
        self.push(Do::Ask(Ask::Rename(naming.id, name)));
    }

    /// The five kinds of a new profile, next to the button that asked.
    pub(super) fn create(&mut self, ctx: &Context, facts: &Facts<'_>) {
        if !self.creating {
            return;
        }
        let u = facts.u;
        let anchor = if self.plus.is_positive() {
            self.plus
        } else {
            footer::place(ctx.screen_rect(), u, 1, 3)
        };
        let row = 6.6 * u;
        let size = vec2(56. * u, row * Kind::ALL.len() as f32 + 1.6 * u);
        let mut chosen = None;
        let id = Id::new("profile-kinds");
        let close = Bubble::show(ctx, id, anchor, size, u, |ui, panel| {
            for (i, of) in Kind::ALL.into_iter().enumerate() {
                let rect = Rect::from_min_size(
                    panel.min + vec2(0.8 * u, 0.8 * u + i as f32 * row),
                    vec2(panel.width() - 1.6 * u, row),
                );
                let shape = Panel::new(CONTROL).rounded(0.8 * u);
                let hit = press_with(ui, id.with(i), &shape, rect, Sense::click());
                let p = ui.painter();
                Panel::new(CONTROL.gamma_multiply(hit.hover))
                    .rounded(0.8 * u)
                    .paint(p, Region::new(rect));
                let at = pos2(rect.left() + 3.8 * u, rect.center().y);
                let mut card = Card::default();
                match of {
                    Kind::Normal => drawing::USER.paint(p, at, 2.4 * u, TEXT, 0.),
                    Kind::Ruled => drawing::MODS.paint(p, at, 2.4 * u, TEXT, 0.),
                    Kind::Speedrun => drawing::CLOCK.paint(p, at, 2.4 * u, TEXT, 0.),
                    Kind::Sudden => card.sheet.death = Death::Sudden,
                    Kind::Perfect => card.sheet.death = Death::Perfect,
                }
                kind(p, at, 1.2 * u, &card);
                let (name, more) = words::kind(of);
                let x = rect.left() + 7.6 * u;
                let right = rect.right() - u;
                let bold = Label::new(1.7 * u, TEXT).bold();
                line(p, pos2(x, rect.center().y - 1.1 * u), right, bold, name);
                let small = Label::new(1.45 * u, SECONDARY);
                line(p, pos2(x, rect.center().y + 1.2 * u), right, small, more);
                hit.ring(p, shape, rect, u);
                if hit.clicked {
                    chosen = Some(of);
                }
            }
        });
        if close {
            self.creating = false;
        }
        let Some(of) = chosen else { return };
        self.creating = false;
        let (base, first) = match of {
            Kind::Normal | Kind::Ruled => (tr("prof.new"), true),
            Kind::Sudden => (tr("prof.kind.sudden"), false),
            Kind::Perfect => (tr("prof.kind.perfect"), false),
            Kind::Speedrun => {
                self.dialog = Some(Dialog::Speedrun(String::new()));
                return;
            }
        };
        let name = free_name(facts.cards, base, first);
        self.push(Do::Ask(Ask::Create(of, name)));
    }

    /// `asked` before this frame: the click that opens it does not close it.
    pub(super) fn dialogs(&mut self, ui: &mut Ui, screen: Rect, facts: &Facts<'_>, asked: bool) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let u = facts.u;
        let ctx = ui.ctx().clone();
        let id = Id::new("profile-dialog");
        ui.interact(screen, id.with("under"), Sense::click_and_drag());
        ui.painter()
            .rect_filled(screen, 0., Color32::from_rgba_unmultiplied(11, 10, 18, 179));
        let (title, text) = match &dialog {
            Dialog::Flag(..) => (
                tr("prof.ask.flag").to_owned(),
                tr("prof.ask.flag_more").to_owned(),
            ),
            Dialog::Speedrun(_) => (
                tr("prof.ask.speedrun").to_owned(),
                fill(
                    "prof.ask.speedrun_more",
                    &[("mode", &words::mode(facts.mode))],
                ),
            ),
            Dialog::Name(..) => (tr("prof.rename").to_owned(), String::new()),
            Dialog::Archive(id) => {
                let card = facts.cards.iter().find(|card| card.id == *id);
                let name = card.map_or("", |card| &card.name);
                (
                    fill("prof.ask.archive", &[("name", &name)]),
                    tr("prof.ask.archive_more").to_owned(),
                )
            }
        };
        let width = (64. * u).min(screen.width() - 4. * u);
        let label = Label::new(1.65 * u, SECONDARY);
        let lines = label.lines(&ctx, &text, width - 6.4 * u);
        let extra = match dialog {
            Dialog::Flag(..) => 5.8 + DOWN as f32 * 5.,
            Dialog::Speedrun(_) | Dialog::Name(..) => 5.8,
            Dialog::Archive(_) => 0.,
        };
        let tall = (7.4 + lines.len() as f32 * 2.4 + extra + 8.2) * u;
        let panel = Rect::from_center_size(screen.center(), vec2(width, tall));
        Panel::new(RAISED)
            .rounded(1.4 * u)
            .shadow(vec2(0., 1.2 * u), 4. * u, Color32::from_black_alpha(187))
            .paint(ui.painter(), Region::new(panel));
        let area = panel.shrink2(vec2(3.2 * u, 2.8 * u));
        let bold = Label::new(2.4 * u, TEXT).bold();
        let at = pos2(area.left(), area.top() + 1.4 * u);
        line(ui.painter(), at, area.right(), bold, &title);
        let mut y = area.top() + 5. * u;
        for text in &lines {
            label.at(
                ui.painter(),
                pos2(area.left(), y),
                Align2::LEFT_CENTER,
                text,
            );
            y += 2.4 * u;
        }
        y += 0.4 * u;
        let mut done = false;
        let mut ready = true;
        match &mut dialog {
            Dialog::Archive(_) => {}
            Dialog::Name(_, name) => {
                let field = Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), 4.2 * u));
                let input = id.with("field");
                let edit = Field::new(tr("prof.name")).most(32);
                edit.show(ui, input, field, u, name);
                if ctx.memory(|m| m.focused()).is_none() {
                    take_all(&ctx, input, name);
                }
                ready = !name.trim().is_empty();
            }
            Dialog::Flag(code, search) => {
                let row = Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), 4.2 * u));
                let field = row.with_max_x(row.right() - 16. * u);
                let edit = Field::new(tr("prof.ask.search")).most(24);
                edit.show(ui, id.with("field"), field, u, search);
                let clear = row.with_min_x(field.right() + u);
                let button = Button::new(tr("prof.no_flag"), Look9::Normal);
                if button.show(ui, id.with("clear"), clear, u).clicked {
                    code.clear();
                }
                let place = Rect::from_min_size(
                    pos2(area.left(), row.bottom() + 1.2 * u),
                    vec2(area.width(), DOWN as f32 * 5. * u),
                );
                choose(ui, id, place, facts, code, search);
            }
            Dialog::Speedrun(text) => {
                let field = Rect::from_min_size(pos2(area.left(), y), vec2(24., 4.2) * u);
                let edit = Field::new("1000").most(11);
                let input = id.with("field");
                edit.show(ui, input, field, u, text);
                if ctx.memory(|m| m.focused()).is_none() {
                    ctx.memory_mut(|m| m.request_focus(input));
                }
                ready = goal(text).is_some();
                let said = match goal(text) {
                    Some((true, rank)) => {
                        let rank = words::thousands(rank.into());
                        fill("prof.ask.goal_rank", &[("rank", &rank)])
                    }
                    Some((false, pp)) => match facts.report.rank(f64::from(pp)) {
                        Some(rank) => {
                            let rank = words::thousands(rank.into());
                            fill("prof.goal_rank", &[("rank", &rank)])
                        }
                        None => String::new(),
                    },
                    None => tr("prof.ask.goal_hint").into(),
                };
                let at = pos2(field.right() + 1.6 * u, field.center().y);
                line(ui.painter(), at, area.right(), label, &said);
            }
        }
        let foot = area.bottom() - 4.4 * u;
        let (go, look) = match dialog {
            Dialog::Flag(..) | Dialog::Name(..) => (tr("prof.save"), Look9::Primary),
            Dialog::Speedrun(_) => (tr("prof.ask.start"), Look9::Primary),
            Dialog::Archive(_) => (tr("prof.ask.archive_go"), Look9::Danger),
        };
        let cell = Rect::from_min_size(pos2(area.left(), foot), vec2(24., 4.4) * u);
        let button = Button::new(go, look).enabled(ready);
        done |= button.show(ui, id.with("go"), cell, u).clicked;
        let cell = Rect::from_min_size(pos2(cell.right() + u, foot), vec2(14., 4.4) * u);
        let button = Button::new(tr("set.cancel"), Look9::Normal);
        let mut leave = button.show(ui, id.with("cancel"), cell, u).clicked;
        let enter = ctx.input(|i| i.key_pressed(Key::Enter));
        done |= enter && ready && !matches!(dialog, Dialog::Archive(_)) && !leave;
        leave |= escape(&ctx, id);
        let outside = ctx.input(|i| {
            let at = i.pointer.interact_pos();
            i.pointer.primary_clicked() && at.is_some_and(|at| !panel.contains(at))
        });
        if leave || outside && asked {
            return;
        }
        if !done {
            self.dialog = Some(dialog);
            return;
        }
        match dialog {
            Dialog::Flag(code, _) => self.push(Do::Country(flags::code(&code))),
            Dialog::Speedrun(goal) => self.push(Do::Ask(Ask::Create(Kind::Speedrun, goal))),
            Dialog::Archive(id) => self.push(Do::Ask(Ask::Archive(id))),
            Dialog::Name(id, text) => {
                self.naming = Some(Naming {
                    id,
                    text,
                    fresh: false,
                });
                self.rename(facts);
            }
        }
    }

    pub(super) fn menus(&mut self, ui: &Ui, facts: &Facts<'_>) {
        let Some(subject) = self.menu.clone() else {
            return;
        };
        if !Menu::is_open(ui.ctx()) {
            self.menu = None;
            return;
        }
        let u = facts.u;
        // One name, drawing and action after the other.
        let mut all: Vec<(Entry<'_>, Vec<Do>)> = vec![];
        let mut next = None;
        let mut then = Then::Nothing;
        match &subject {
            Subject::Counting => {
                let now = facts.report.counting;
                let standard = facts.mode == Ruleset::Osu;
                let mut add = |name, on, to| {
                    let entry = Entry::new(name, drawing::DOTS).checked(on);
                    all.push((entry, vec![Do::Ask(Ask::Rules(to))]));
                };
                let to = Counting {
                    assist: !now.assist,
                    ..now
                };
                if standard {
                    add(tr("prof.set.assist"), now.assist, to);
                }
                if standard && !now.every_map {
                    let to = Counting {
                        unranked_mods: !now.unranked_mods,
                        ..now
                    };
                    add(tr("prof.set.mods"), now.unranked_mods, to);
                }
                let to = Counting {
                    every_map: !now.every_map,
                    ..now
                };
                add(tr("prof.set.every"), now.every_map, to);
            }
            Subject::Banner => {
                all.push((
                    Entry::new(tr("prof.banner_change"), drawing::MONITOR),
                    vec![],
                ));
                if self.banner.is_some() {
                    all.push((Entry::new(tr("prof.banner_frame"), drawing::LAYOUT), vec![]));
                    let entry = Entry::new(tr("prof.banner_remove"), drawing::TRASH).danger();
                    all.push((entry, vec![Do::Ask(Ask::Banner(Banner::Remove))]));
                }
                then = Then::Banner;
            }
            Subject::Picture => {
                all.push((Entry::new(tr("prof.picture_change"), drawing::USER), vec![]));
                if self.faces.contains_key(facts.active) {
                    let entry = Entry::new(tr("prof.picture_remove"), drawing::TRASH).danger();
                    all.push((entry, vec![Do::Ask(Ask::Picture(None))]));
                }
                then = Then::Picture;
            }
            Subject::Profiles => {
                for card in facts.cards {
                    let on = card.id == facts.active;
                    let entry = Entry::new(&card.name, drawing::USER).checked(on);
                    let act = (!on).then(|| Do::Switch(card.id.clone()));
                    all.push((entry, act.into_iter().collect()));
                }
            }
            Subject::Profile(id) => {
                let on = id == facts.active;
                if !on {
                    let entry = Entry::new(tr("prof.play_as_it"), drawing::PLAY);
                    all.push((entry, vec![Do::Switch(id.clone())]));
                }
                all.push((Entry::new(tr("prof.rename"), drawing::PENCIL), vec![]));
                then = Then::Rename(all.len() - 1, id.clone());
                if on {
                    all.push((Entry::new(tr("prof.settings"), drawing::GEAR), vec![]));
                }
                if facts.cards.len() > 1 && id != "local-001" {
                    let entry = Entry::new(tr("prof.set.archive"), drawing::TRASH).danger();
                    all.push((entry, vec![]));
                }
            }
            Subject::Play(index) => {
                let Some(entry) = facts.report.entries.get(*index) else {
                    self.menu = None;
                    return;
                };
                let row = self.info(facts, &entry.map).map(|(row, _)| row);
                all = play_menu(facts, entry, row);
                if facts.mode == Ruleset::Osu && facts.cards.len() > 1 {
                    let entry = Entry::new(tr("prof.move"), drawing::USER).apart();
                    all.push((entry, vec![]));
                    next = Some((all.len() - 1, Subject::Move(*index)));
                }
            }
            Subject::Move(index) => {
                let play = facts.report.entries.get(*index).map(|entry| entry.play);
                for card in facts.cards.iter().filter(|card| card.id != facts.active) {
                    let act = play.map(|play| Do::Ask(Ask::Transfer(play, card.id.clone())));
                    all.push((
                        Entry::new(&card.name, drawing::USER),
                        act.into_iter().collect(),
                    ));
                }
            }
        }
        let title = if matches!(subject, Subject::Move(_)) {
            tr("prof.move_to")
        } else {
            ""
        };
        let entries: Vec<_> = all.iter().map(|one| one.0).collect();
        let Some(chosen) = Menu::titled(ui, owner(), u, title, &entries) else {
            return;
        };
        self.menu = None;
        self.done.append(&mut all[chosen].1);
        if let Some((row, subject)) = next
            && row == chosen
        {
            self.ask(ui.ctx(), subject);
            return;
        }
        match then {
            Then::Nothing => {}
            Then::Banner if chosen == 0 => {
                if let Some(path) = crate::choose_profile_image() {
                    self.push(Do::Ask(Ask::Banner(Banner::Choose(path))));
                }
            }
            Then::Banner if chosen == 1 => {
                self.close_side();
                self.framing = self.banner.as_ref().map(|b| (b.focal, b.zoom));
            }
            Then::Picture if chosen == 0 => {
                if let Some(path) = crate::choose_profile_image() {
                    self.push(Do::Ask(Ask::Picture(Some(path))));
                }
            }
            Then::Rename(at, id) if chosen >= at => {
                let on = id == facts.active;
                let card = facts.cards.iter().find(|card| card.id == id);
                match (chosen - at, card) {
                    // The name is written on the page of the profile.
                    (0, Some(card)) if on => {
                        self.close_side();
                        self.start_naming(card);
                    }
                    (0, Some(card)) => {
                        self.dialog = Some(Dialog::Name(id, card.name.clone()));
                    }
                    (1, _) if on => self.toggle_drawer(Some(false)),
                    _ => self.dialog = Some(Dialog::Archive(id)),
                }
            }
            _ => {}
        }
    }
    fn close_side(&mut self) {
        if let Some(drawer) = &mut self.drawer {
            drawer.closing = true;
        }
    }
}

/// What a choice does beyond its action.
enum Then {
    Nothing,
    Banner,
    Picture,
    /// From this row: rename, the settings, archive.
    Rename(usize, String),
}

fn play_menu<'a>(facts: &Facts<'_>, entry: &Play, row: Option<usize>) -> Vec<(Entry<'a>, Vec<Do>)> {
    let mut all = vec![];
    let play = entry.play;
    if !entry.failed {
        // The results are made from the inputs.
        if entry.replay.is_some() {
            let results = Entry::new(tr("prof.open_play"), drawing::CHART);
            all.push((results, vec![Do::Open(play)]));
        }
        if facts.mode == Ruleset::Osu {
            let short = Entry::new(tr("prof.preview"), drawing::NOTE);
            all.push((short, vec![Do::Preview(play)]));
        }
        if entry.replay.is_some() {
            all.push((
                Entry::new(tr("prof.watch"), drawing::EYE),
                vec![Do::Watch(play)],
            ));
        }
    }
    if let Some(row) = row {
        all.push((
            Entry::new(tr("prof.show"), drawing::LIST),
            vec![Do::Show(row)],
        ));
    }
    if entry.replay.is_some() && !entry.failed {
        let export = Entry::new(tr("prof.export"), drawing::DOWNLOAD);
        all.push((export, vec![Do::Export(play)]));
    }
    if entry.failed {
        return all;
    }
    let map = entry.reason == Some("Difficulty excluded");
    let set = entry.reason == Some("Set excluded");
    let mut count = |out: bool, reach, on, off| {
        let name = if out { on } else { off };
        let icon = if out { drawing::PLUS } else { drawing::NOTHING };
        let mut item = Entry::new(name, icon);
        if reach == Reach::Play {
            item = item.apart();
        }
        all.push((item, vec![Do::Ask(Ask::Count(play, reach, out))]));
    };
    count(
        entry.excluded,
        Reach::Play,
        tr("prof.count_play"),
        tr("prof.skip_play"),
    );
    if !entry.excluded {
        count(
            map || set,
            Reach::Map,
            tr("prof.count_map"),
            tr("prof.skip_map"),
        );
        if entry.set {
            count(set, Reach::Set, tr("prof.count_set"), tr("prof.skip_set"));
        }
    }
    all
}

/// Whole pp, or a rank after "#". Whether it is a rank comes first.
fn goal(text: &str) -> Option<(bool, u32)> {
    let text = text.trim();
    let digits = text.strip_prefix('#');
    let value = digits.unwrap_or(text);
    if !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value = value.parse().ok().filter(|n| *n > 0)?;
    Some((digits.is_some(), value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_profile_never_takes_a_name_already_used() {
        let card = |name: &str| Card {
            name: name.into(),
            ..Default::default()
        };
        let cards = [card("new profile"), card("SD 1")];
        assert_eq!(free_name(&cards, "New profile", true), "New profile 2");
        assert_eq!(free_name(&cards, "SD", false), "SD 2");
        assert_eq!(free_name(&[], "New profile", true), "New profile");
    }
    #[test]
    fn a_goal_is_pp_or_a_rank() {
        assert_eq!(goal(" 1000 "), Some((false, 1000)));
        assert_eq!(goal("#10000"), Some((true, 10000)));
        assert!(
            ["", "#", "0", "1.5", "-3", "ten"]
                .iter()
                .all(|t| goal(t).is_none())
        );
    }
    #[test]
    fn a_country_is_found_by_its_letters_or_its_name() {
        assert_eq!(found("fr")[0], "FR");
        assert_eq!(found("DE")[0], "DE");
        assert_eq!(found("germ"), ["DE"]);
        assert_eq!(found("united s"), ["US"]);
        assert!(found("atlantis").is_empty());
        assert!(found("").len() > 140);
        ritsu_lang::with("fr", || assert_eq!(found("alle"), ["DE"]));
    }
}
