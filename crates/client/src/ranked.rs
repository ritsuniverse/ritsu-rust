use super::{Client, theme::*};
use egui::{Align2, Context, Key, RichText, Ui, vec2};
use ritsu_contracts::{
    Action, MapInfo, View, mods,
    profiles::Ruleset,
    ranked::{Board, Player},
};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Default, Hash)]
enum Tab {
    #[default]
    Players,
    Scores(usize),
    Maps,
    Standings(usize),
}
#[derive(Clone, Copy)]
enum Row {
    Player(usize),
    Score(usize, usize),
    Map(usize),
}
#[derive(Default, PartialEq, Clone)]
struct Filter {
    tab: Tab,
    search: String,
    recent: bool,
    country: bool,
    played: bool,
    installed: bool,
    mods: Option<u32>,
}
#[derive(Default)]
pub(super) struct Panel {
    open: bool,
    mode: Option<Ruleset>,
    options: &'static [(u32, &'static str)],
    request: Option<Player>,
    board: Option<Board>,
    failed: bool,
    filter: Filter,
    cached: Option<Filter>,
    rows: Vec<Row>,
    installed: HashMap<String, usize>,
    standings: HashMap<usize, usize>,
    revision: Option<(u64, usize)>,
}
enum Click {
    Tab(Tab),
    Mode(Ruleset),
    Standings(usize, usize),
    Select(usize),
    Details(usize),
    Replay(usize),
    Native(usize, bool),
    Close,
}

impl Client {
    pub fn open_ranked(&mut self) {
        let local = &self.settings.host.local;
        self.ranked = Panel {
            open: true,
            mode: Some(self.mode.ruleset),
            options: self.mode.options,
            request: Some(if self.mode.ruleset == Ruleset::Osu {
                Player::from_book(
                    local.active.clone(),
                    local.profile_name().into(),
                    &local.book,
                )
            } else {
                Player {
                    id: local.active.clone(),
                    name: local.profile_name().into(),
                    country: local.book.country.clone(),
                    ..Default::default()
                }
            }),
            ..Default::default()
        };
    }
    pub fn all_profiles_selected(&self) -> bool {
        self.song.all_profiles
    }
    pub(super) fn request_song_scores(&mut self) {
        self.open_ranked();
        self.ranked.open = false;
    }
    pub(super) fn show_song_scores(&self, ui: &mut Ui, selected: usize) {
        let Some(board) = &self.ranked.board else {
            ui.label(if self.ranked.failed {
                "Could not load scores"
            } else {
                "Loading scores…"
            });
            return;
        };
        let Some(map) = self
            .ranked
            .standings
            .get(&selected)
            .and_then(|&i| board.maps.get(i))
        else {
            ui.label("No local scores yet");
            return;
        };
        egui::ScrollArea::vertical()
            .id_salt(selected)
            .show(ui, |ui| {
                for (rank, &(p, i)) in map.best.iter().enumerate() {
                    let player = &board.players[p];
                    let score = &player.scores[i];
                    ui.strong(format!(
                        "#{}   {}    ·    {}",
                        rank + 1,
                        player.name,
                        score.points
                    ));
                    ui.label(format!(
                        "{}    {:.2}%    {}×    {}",
                        score.grade, score.accuracy, score.combo, score.mods_label
                    ));
                    ui.separator();
                }
            });
    }
    pub(super) fn close_ranked(&mut self) {
        self.ranked.open = false;
    }
    pub fn ranked_open(&self) -> bool {
        self.ranked.open
    }
    pub fn take_ranked_player(&mut self) -> Option<Player> {
        if self.ranked.open && self.ranked.mode != Some(self.mode.ruleset) {
            // A new board invalidates all player, score and map indices.
            self.open_ranked();
        }
        if !self.ranked.open
            && self.song.all_profiles
            && self.ranked.mode != Some(self.mode.ruleset)
        {
            self.request_song_scores();
        }
        self.ranked.request.take()
    }
    pub fn ranked_result(&mut self, result: Option<Board>) {
        self.ranked.failed = result.is_none();
        self.ranked.board = result;
        self.ranked.revision = None;
        self.ranked.cached = None;
    }
    pub fn index_ranked_maps(&mut self, revision: u64, ids: &[String], maps: &[MapInfo]) {
        let panel = &mut self.ranked;
        let Some(board) = &mut panel.board else {
            return;
        };
        let key = (revision, ids.len());
        if panel.revision == Some(key) {
            return;
        }
        panel.revision = Some(key);
        panel.installed.clear();
        let wanted: std::collections::HashSet<_> =
            board.maps.iter().map(|m| m.hash.as_str()).collect();
        for (i, id) in ids.iter().enumerate() {
            if !id.is_empty() && wanted.contains(id.as_str()) {
                panel.installed.entry(id.clone()).or_insert(i);
            }
        }
        panel.standings = board
            .maps
            .iter()
            .enumerate()
            .filter_map(|(i, m)| Some((*panel.installed.get(&m.hash)?, i)))
            .collect();
        if panel.mode != Some(Ruleset::Osu) {
            let title = |hash: &str| {
                panel
                    .installed
                    .get(hash)
                    .and_then(|&i| maps.get(i))
                    .map_or_else(
                        || format!("Difficulty {}", &hash[..12]),
                        |m| format!("{} - {} [{}]", m.artist, m.title, m.version),
                    )
            };
            for map in &mut board.maps {
                map.title = title(&map.hash);
            }
            for score in board.players.iter_mut().flat_map(|p| &mut p.scores) {
                score.title = title(&score.map);
            }
        }
        panel.cached = None;
    }
    pub(super) fn show_ranked(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        let Some(click) = self.ranked.show(ctx, view.lazer_busy) else {
            return;
        };
        self.ranked_click(click, action);
    }

    fn ranked_click(&mut self, click: Click, action: &mut Action) {
        let click = match click {
            Click::Mode(mode) => {
                *action = Action::ChooseMode(mode);
                return;
            }
            Click::Native(j, export) => {
                let Some(b) = &self.ranked.board else { return };
                let s = &b.players[b.active].scores[j];
                if let (Some(mode), Some(file)) = (self.ranked.mode, &s.native_file) {
                    *action = Action::NativeReplay(mode, s.map.clone(), file.clone(), export);
                    if !export {
                        self.ranked = Panel::default();
                    }
                }
                return;
            }
            Click::Standings(i, j) => {
                let Some(b) = &self.ranked.board else {
                    return;
                };
                let hash = &b.players[i].scores[j].map;
                let Some(index) = b.maps.iter().position(|m| &m.hash == hash) else {
                    return;
                };
                Click::Tab(Tab::Standings(index))
            }
            other => other,
        };
        if let Click::Tab(tab) = click {
            self.ranked.filter = Filter {
                tab,
                ..Default::default()
            };
            return;
        }
        if !matches!(click, Click::Details(_)) {
            self.ranked = Panel::default();
        }
        match click {
            Click::Select(i) => {
                self.reveal_difficulty(i);
                *action = Action::Select(i);
            }
            Click::Details(i) => self.score_details(i),
            Click::Replay(i) => *action = Action::ReplayScore(i),
            _ => {}
        }
    }
}

impl Filter {
    fn rows(&self, board: &Board, installed: &HashMap<String, usize>) -> Vec<Row> {
        let query = self.search.trim().to_lowercase();
        let matches = |s: &str| query.is_empty() || s.to_lowercase().contains(&query);
        let me = &board.players[board.active];
        let mut rows = vec![];
        match self.tab {
            Tab::Players => {
                for (i, p) in board.players.iter().enumerate() {
                    if p.rank.is_some()
                        && (!self.country || p.country == me.country)
                        && (matches(&p.name) || matches(&p.country))
                    {
                        rows.push(Row::Player(i));
                    }
                }
            }
            Tab::Scores(i) => {
                let p = &board.players[i];
                for (j, s) in p.scores.iter().enumerate() {
                    if (s.place.is_some() || self.recent && i == board.active)
                        && self.mods.is_none_or(|m| {
                            if m == 0 {
                                s.mods == 0 && (s.index.is_none() || s.mods_label == mods::label(0))
                            } else {
                                mods::selected(s.mods, m)
                            }
                        })
                        && matches(&s.title)
                    {
                        rows.push(Row::Score(i, j));
                    }
                }
                if !self.recent {
                    rows.sort_by_key(|r| match r {
                        Row::Score(_, j) => std::cmp::Reverse(p.scores[*j].points),
                        _ => unreachable!(),
                    });
                }
            }
            Tab::Maps => {
                for (i, m) in board.maps.iter().enumerate() {
                    if (!self.played || m.best.iter().any(|&(p, _)| p == board.active))
                        && (!self.installed || installed.contains_key(&m.hash))
                        && matches(&m.title)
                    {
                        rows.push(Row::Map(i));
                    }
                }
            }
            Tab::Standings(i) => {
                for &(p, s) in &board.maps[i].best {
                    if matches(&board.players[p].name) {
                        rows.push(Row::Score(p, s));
                    }
                }
            }
        }
        rows
    }
}
fn place(rank: Option<usize>) -> String {
    rank.map_or_else(|| "—".into(), |r| format!("#{r}"))
}
fn points(score: u128) -> String {
    let digits = score.to_string();
    let mut result = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            result.push(',');
        }
        result.push(c);
    }
    result
}
fn ago(timestamp: u64) -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .saturating_sub(timestamp);
    match seconds {
        0..60 => "Just now".into(),
        60..3600 => format!("{}m ago", seconds / 60),
        3600..86400 => format!("{}h ago", seconds / 3600),
        _ => format!("{}d ago", seconds / 86400),
    }
}
impl Panel {
    fn show(&mut self, ctx: &Context, busy: bool) -> Option<Click> {
        let back = match self.filter.tab {
            Tab::Standings(_) => Click::Tab(Tab::Maps),
            Tab::Scores(i) if self.board.as_ref().is_some_and(|b| i != b.active) => {
                Click::Tab(Tab::Players)
            }
            _ => Click::Close,
        };
        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        let mut go_back = escape && !ctx.memory(|m| m.any_popup_open());
        let clicked = egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BACKGROUND).inner_margin(14))
            .show(ctx, |ui| self.contents(ui, busy, &mut go_back))
            .inner;
        if go_back { Some(back) } else { clicked }
    }

    fn contents(&mut self, ui: &mut Ui, busy: bool, go_back: &mut bool) -> Option<Click> {
        let mut clicked = None;
        ui.spacing_mut().button_padding = vec2(10., 6.);
        ui.horizontal_wrapped(|ui| {
            *go_back |= ui.button("Back").clicked();
            ui.heading(RichText::new("Ranked").color(PINK));
            ui.colored_label(SECONDARY, "Local");
            for (mode, label) in [
                (Ruleset::Osu, "osu!"),
                (Ruleset::Taiko, "taiko"),
                (Ruleset::Catch, "catch"),
                (Ruleset::Mania, "mania"),
            ] {
                let active = self.mode == Some(mode);
                if ui
                    .add_enabled(!busy, egui::Button::new(label).selected(active))
                    .clicked()
                    && !active
                {
                    clicked = Some(Click::Mode(mode));
                }
            }
            if let Some(b) = &self.board {
                ui.separator();
                for (tab, label) in [
                    (Tab::Players, "Players"),
                    (Tab::Scores(b.active), "My scores"),
                    (Tab::Maps, "Beatmaps"),
                ] {
                    if ui.selectable_label(tab == self.filter.tab, label).clicked() {
                        clicked = Some(Click::Tab(tab));
                    }
                }
            }
        });
        let Some(b) = &self.board else {
            if self.failed {
                ui.colored_label(
                    RED,
                    "Couldn't read the local standings. Close and reopen Ranked to try again.",
                );
            } else {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Reading local scores…");
                });
                ui.ctx().request_repaint();
            }
            return clicked;
        };
        let me = &b.players[b.active];
        let f = &mut self.filter;
        let player = if let Tab::Scores(i) = f.tab {
            &b.players[i]
        } else {
            me
        };
        egui::Frame::new().fill(RAISED).inner_margin(10).show(ui,|ui|{
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui|{
                    ui.heading(RichText::new(place(player.rank)).color(PINK));
                    ui.strong(&player.name);
                    if !player.country.is_empty(){ui.colored_label(SECONDARY,&player.country);}
                    ui.separator();
                    ui.label(format!("{} ranked score",points(player.total)))
                        .on_hover_text("Sum of the highest eligible score on each difficulty in this mode. PP is independent.");
                    ui.label(format!("{:.2}% accuracy",player.accuracy));
                    ui.label(format!("{} plays",player.scores.len()));
                    let [ss,s,a]=player.grades;
                    ui.colored_label(SECONDARY,format!("{ss} SS  ·  {s} S  ·  {a} A"));
                });
            });
        if b.skipped > 0 {
            ui.colored_label(
                RED,
                format!("Unreadable local profiles skipped · {}", b.skipped),
            );
        }
        if let Tab::Standings(index) = f.tab {
            let map = &b.maps[index];
            ui.horizontal_wrapped(|ui| {
                ui.strong(&map.title);
                if let Some(&i) = self.installed.get(&map.hash) {
                    if ui
                        .add_enabled(!busy, egui::Button::new("Song Select"))
                        .clicked()
                    {
                        clicked = Some(Click::Select(i));
                    }
                } else {
                    ui.weak("Not indexed in this library");
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            let players = matches!(f.tab, Tab::Players | Tab::Standings(_));
            ui.add(
                egui::TextEdit::singleline(&mut f.search)
                    .desired_width(190.)
                    .char_limit(128)
                    .hint_text(if players {
                        "Find a player…"
                    } else {
                        "Find a beatmap…"
                    }),
            );
            match f.tab {
                Tab::Players if !me.country.is_empty() => {
                    ritsu_framework::ui::controls::checkbox(
                        ui,
                        &mut f.country,
                        format!("Only {}", me.country),
                    );
                }
                Tab::Scores(p) => {
                    if p == b.active {
                        ui.selectable_value(&mut f.recent, false, "Best");
                        ui.selectable_value(&mut f.recent, true, "Recent");
                    }
                    egui::ComboBox::from_id_salt("ranked-mods")
                        .selected_text(f.mods.map_or_else(
                            || "All mods".into(),
                            |bits| {
                                self.options
                                    .iter()
                                    .find(|(b, _)| *b == bits)
                                    .map_or_else(|| mods::label(bits), |(_, name)| name.to_string())
                            },
                        ))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut f.mods, None, "All mods");
                            ui.selectable_value(&mut f.mods, Some(0), "No mods");
                            if self.mode == Some(Ruleset::Osu) {
                                for &(bits, _, label) in mods::ALL {
                                    ui.selectable_value(&mut f.mods, Some(bits), label);
                                }
                            } else {
                                for &(bits, label) in self.options {
                                    ui.selectable_value(&mut f.mods, Some(bits), label);
                                }
                            }
                        });
                }
                Tab::Maps => {
                    ritsu_framework::ui::controls::checkbox(ui, &mut f.played, "My plays");
                    ritsu_framework::ui::controls::checkbox(ui, &mut f.installed, "Indexed here");
                }
                _ => {}
            }
        });
        let changed = self.cached.as_ref() != Some(f);
        if changed {
            self.rows = f.rows(b, &self.installed);
            self.cached = Some(f.clone());
        }
        if self.rows.is_empty() {
            ui.label(if b.maps.is_empty() {
                "No local scores yet. Pass a difficulty in this mode to enter the board."
            } else if matches!(f.tab, Tab::Scores(_)) && player.scores.is_empty() {
                "No eligible scores on this profile."
            } else {
                "No matches. Try another filter."
            });
            return clicked;
        }
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("ranked-rows")
            .auto_shrink([false, false]);
        if changed {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        scroll.show_rows(ui, 52., self.rows.len(), |ui, range| {
            for i in range {
                if let Some(event) = draw_row(ui, b, self.rows[i], f, busy) {
                    clicked = Some(event);
                }
            }
        });
        clicked
    }
}

fn draw_row(ui: &mut Ui, b: &Board, row: Row, f: &Filter, busy: bool) -> Option<Click> {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 52.), egui::Sense::click());
    let mut actions = None;
    let mut native = None;
    let (rank, title, subtitle, value, mine, click) = match row {
        Row::Player(i) => {
            let p = &b.players[i];
            let [ss, s, a] = p.grades;
            (
                place(p.rank),
                format!("{}  {}", p.name, p.country),
                format!(
                    "{:.2}%  ·  {} plays  ·  {ss} SS  ·  {s} S  ·  {a} A",
                    p.accuracy,
                    p.scores.len()
                ),
                points(p.total),
                i == b.active,
                Some(Click::Tab(Tab::Scores(i))),
            )
        }
        Row::Map(i) => {
            let m = &b.maps[i];
            let position = m
                .best
                .iter()
                .find(|p| p.0 == b.active)
                .and_then(|&(p, j)| b.players[p].scores[j].place);
            (
                place(position),
                m.title.clone(),
                format!("{} players  ·  {}", m.best.len(), ago(m.last_played)),
                "Standings".into(),
                position.is_some(),
                Some(Click::Tab(Tab::Standings(i))),
            )
        }
        Row::Score(i, j) => {
            let p = &b.players[i];
            let s = &p.scores[j];
            if i == b.active {
                actions = s.index.filter(|_| s.replay).map(Click::Replay);
                if s.native_file.is_some() {
                    native = Some(j);
                    actions = Some(Click::Native(j, false));
                }
            }
            let title = if matches!(f.tab, Tab::Standings(_)) {
                &p.name
            } else {
                &s.title
            };
            let badge = if f.recent && s.new_best {
                "  ·  New best"
            } else {
                ""
            };
            (
                place(s.place),
                title.clone(),
                format!(
                    "{}  ·  {:.2}%  ·  {}×  ·  {}  ·  {}{}{}",
                    s.grade,
                    s.accuracy,
                    s.combo,
                    s.mods_label,
                    s.pp.filter(|pp| pp.is_finite() && *pp >= 0.)
                        .map_or_else(String::new, |pp| format!("{pp:.1} pp  ·  ")),
                    ago(s.time),
                    badge
                ),
                points(s.points.into()),
                i == b.active,
                Some(match s.index {
                    Some(index) if i == b.active => Click::Details(index),
                    None if matches!(f.tab, Tab::Scores(_)) => Click::Standings(i, j),
                    _ => Click::Tab(Tab::Scores(i)),
                }),
            )
        }
    };
    let painter = ui.painter();
    sheared(
        painter,
        rect,
        if response.hovered() {
            CONTROL
        } else if mine {
            RAISED
        } else {
            SURFACE
        },
        7.,
    );
    let accent = if mine { PINK } else { TEXT };
    text(
        painter,
        rect.left_center() + vec2(14., 0.),
        Align2::LEFT_CENTER,
        &rank,
        16.,
        accent,
    );
    let mut right = rect.right() - 16.;
    let separate_export = native.is_some() && rect.width() >= 560.;
    if actions.is_some() {
        right -= if separate_export { 160. } else { 80. };
    }
    text(
        painter,
        egui::pos2(right, rect.center().y),
        Align2::RIGHT_CENTER,
        &value,
        16.,
        accent,
    );
    let mut clip = rect;
    clip.min.x += 60.;
    clip.max.x = (right - 115.).max(clip.min.x);
    let p = painter.with_clip_rect(clip);
    text(
        &p,
        clip.left_center() - vec2(0., 10.),
        Align2::LEFT_CENTER,
        &title,
        16.,
        TEXT,
    );
    text(
        &p,
        clip.left_center() + vec2(0., 11.),
        Align2::LEFT_CENTER,
        &subtitle,
        13.,
        SECONDARY,
    );
    let mut event = None;
    if let Some(replay) = actions.filter(|_| !busy) {
        let mut button =
            egui::Rect::from_center_size(rect.right_center() - vec2(51., 0.), vec2(70., 32.));
        if let Some(j) = native.filter(|_| separate_export) {
            if ui.put(button, egui::Button::new("Export")).clicked() {
                event = Some(Click::Native(j, true));
            }
            button = button.translate(vec2(-80., 0.));
        }
        let watch = ui.put(button, egui::Button::new("Replay"));
        if watch.clicked() {
            event = Some(replay);
        }
        if let Some(j) = native.filter(|_| !separate_export) {
            watch
                .on_hover_text("Right-click to export")
                .context_menu(|ui| {
                    if ui.button("Export replay").clicked() {
                        event = Some(Click::Native(j, true));
                        ui.close_menu();
                    }
                });
        }
    }
    let response = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("{title}\n{subtitle}"));
    if event.is_none() && response.clicked() {
        event = click;
    }
    event
}
#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_contracts::profiles::{Book, Play};

    fn book() -> Book {
        let mut book = Book {
            country: "FR".into(),
            ..Default::default()
        };
        for (score, mods) in [(321, 0), (420, mods::HD)] {
            book.plays.push(Play {
                title: "Test song [Normal]".into(),
                map: "a".repeat(64),
                accuracy: 96.,
                score,
                mods,
                replay: Some("local".into()),
                ..Default::default()
            });
        }
        book
    }

    #[test]
    fn ranked_displays_active_profile_and_filters_saved_scores_at_both_widths() {
        let mut client = Client::default();
        client.set_profiles("me".into(), vec![("me".into(), "Active".into())]);
        client.set_profile_book(book());
        client.open_ranked();
        let ctx = Context::default();
        let me = client.take_ranked_player().unwrap();
        let mut other = Player::from_book("other".into(), "Guest".into(), &book());
        other.country = "GB".into();
        client.ranked_result(Some(Board::new(me, vec![other], 0)));
        client.index_ranked_maps(0, &["a".repeat(64)], &[]);
        let panel = &mut client.ranked;
        for width in [460., 1280.] {
            for (filter, count, expected) in [
                (Filter::default(), 2, "Active"),
                (
                    Filter {
                        country: true,
                        ..Default::default()
                    },
                    1,
                    "Active",
                ),
                (
                    Filter {
                        tab: Tab::Maps,
                        installed: true,
                        ..Default::default()
                    },
                    1,
                    "Test song [Normal]",
                ),
                (
                    Filter {
                        tab: Tab::Scores(0),
                        ..Default::default()
                    },
                    1,
                    "Replay",
                ),
                (
                    Filter {
                        tab: Tab::Scores(0),
                        recent: true,
                        ..Default::default()
                    },
                    2,
                    "Replay",
                ),
                (
                    Filter {
                        tab: Tab::Scores(0),
                        recent: true,
                        mods: Some(0),
                        ..Default::default()
                    },
                    1,
                    "Replay",
                ),
                (
                    Filter {
                        tab: Tab::Scores(1),
                        recent: true,
                        ..Default::default()
                    },
                    1,
                    "Guest",
                ),
                (
                    Filter {
                        tab: Tab::Standings(0),
                        ..Default::default()
                    },
                    2,
                    "Guest",
                ),
                (
                    Filter {
                        search: "unmatched".into(),
                        ..Default::default()
                    },
                    0,
                    "No matches. Try another filter.",
                ),
            ] {
                panel.filter = filter;
                let output = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(width, 540.),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        assert!(panel.show(ctx, false).is_none());
                    },
                );
                assert_eq!(panel.rows.len(), count);
                let texts: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        egui::Shape::Text(t) => Some(t.galley.text()),
                        _ => None,
                    })
                    .collect();
                assert!(texts.contains(&expected), "{texts:?}");
                if panel.filter.tab == Tab::Scores(1) {
                    assert!(!texts.contains(&"Replay"));
                }
            }
        }
    }

    #[test]
    fn ranked_mode_change_discards_old_indices_and_resolves_converted_titles() {
        let mut client = Client::default();
        client.set_profiles("me".into(), vec![("me".into(), "Active".into())]);
        client.set_profile_book(book());
        client.open_ranked();
        let player = client.take_ranked_player().unwrap();
        assert_eq!(player.total, 420);
        client.ranked_result(Some(Board::new(player, vec![], 0)));
        client.ranked.filter.tab = Tab::Standings(0);
        let mut action = Action::None;
        client.ranked_click(Click::Mode(Ruleset::Mania), &mut action);
        assert!(client.ranked_open() && matches!(action, Action::ChooseMode(Ruleset::Mania)));
        client.select_ruleset(Ruleset::Mania, 0, &[(1 << 30, "MR")]);
        let mut me = client.take_ranked_player().unwrap();
        assert!(me.scores.is_empty() && client.ranked.board.is_none());
        assert!(client.ranked.filter.tab == Tab::Players);
        let id = "b".repeat(64);
        me = Player::from_scores(
            me.id,
            me.name,
            me.country,
            vec![ritsu_contracts::ranked::Score {
                map: id.clone(),
                title: String::new(),
                points: 500,
                accuracy: 99.,
                mods: 1 << 30,
                mods_label: "MR".into(),
                grade: "S",
                combo: 42,
                time: 1,
                new_best: false,
                place: None,
                index: None,
                replay: true,
                native_file: Some("example.rmn".into()),
                pp: Some(12.5),
            }],
        );
        client.ranked_result(Some(Board::new(me, vec![], 0)));
        let map = MapInfo {
            catalogue: Default::default(),
            source: String::new(),
            difficulty: None,
            favorite: false,
            title: "Song".into(),
            artist: "Artist".into(),
            version: "Converted".into(),
            creator: String::new(),
            duration_ms: 5000.,
            count: 3,
            best: 0,
        };
        client.index_ranked_maps(5, std::slice::from_ref(&id), &[map]);
        let panel = &mut client.ranked;
        let board = panel.board.as_ref().unwrap();
        assert_eq!(panel.installed[&id], 0);
        assert_eq!(board.maps[0].title, "Artist - Song [Converted]");
        panel.filter = Filter {
            tab: Tab::Scores(0),
            search: "converted".into(),
            mods: Some(1 << 30),
            ..Default::default()
        };
        assert_eq!(panel.filter.rows(board, &panel.installed).len(), 1);
        let ctx = Context::default();
        for width in [460., 1280.] {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(width, 540.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    assert!(panel.show(ctx, false).is_none());
                },
            );
            let texts: Vec<_> = output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Text(t) => Some(t.galley.text()),
                    _ => None,
                })
                .collect();
            assert!(
                texts.contains(&"mania")
                    && texts.contains(&"Replay")
                    && texts.contains(&"Export") == (width > 560.),
                "{texts:?}"
            );
        }
        let mut action = Action::None;
        client.ranked_click(Click::Native(0, true), &mut action);
        assert!(
            matches!(action, Action::NativeReplay(Ruleset::Mania, ref map, ref name, true) if map == &id && name == "example.rmn")
        );
        assert!(client.ranked_open());
        action = Action::None;
        client.ranked_click(Click::Standings(0, 0), &mut action);
        assert!(client.ranked.filter.tab == Tab::Standings(0) && matches!(action, Action::None));
        client.index_ranked_maps(6, &[], &[]);
        assert!(client.ranked.installed.is_empty());
        client.index_ranked_maps(7, &[String::new(), id.clone()], &[]);
        let row = client.ranked.installed[&id];
        client.ranked_click(Click::Select(row), &mut action);
        assert!(!client.ranked_open() && matches!(action, Action::Select(1)));
        assert_eq!(client.mode.ruleset, Ruleset::Mania);
        client.open_ranked();
        client.select_ruleset(Ruleset::Osu, 0, &[]);
        assert_eq!(client.take_ranked_player().unwrap().total, 420);
    }
}
