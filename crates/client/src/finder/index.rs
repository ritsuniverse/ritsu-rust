//! What the client can find by itself: beatmaps, screens and simple actions.
use super::{Group, Icon, MOST, Query, Row, Run, fold, rank};
use crate::{
    Client,
    shortcuts::Command as Cmd,
    topbar::{self, Destination, Popup},
};
use egui::Context;
use ritsu_contracts::{Action, LocalAction, MapInfo, Settings, View, profiles::Ruleset};
use ritsu_framework::ui::drawing::{self, Drawing};
use ritsu_lang::{count, fill, tr};
use std::collections::HashMap;

/// The library, one row per beatmap with all its difficulties.
#[derive(Default)]
pub(super) struct Maps {
    made: Option<(u64, Ruleset, usize)>,
    pub sets: Vec<Row>,
    /// Library rows of each set, easiest first.
    rows: Vec<Vec<usize>>,
    /// The set of each library row.
    of: Vec<usize>,
}

fn known(set: Option<&str>) -> Option<&str> {
    set.filter(|id| !matches!(*id, "" | "0" | "-1"))
}
fn stars(map: &MapInfo) -> Option<f64> {
    let stars = map.difficulty.map(|d| d.stars)?;
    (stars.is_finite() && stars > 0.).then_some(stars)
}
/// The number of a beatmap inside its address, or the text itself.
fn address(typed: &str) -> &str {
    let after = ["/beatmapsets/", "/s/"].iter().find_map(|part| {
        let (_, after) = typed.split_once(part)?;
        after.split(|c: char| !c.is_ascii_digit()).next()
    });
    after.filter(|id| !id.is_empty()).unwrap_or(typed)
}

impl Maps {
    pub fn sync(&mut self, maps: &[MapInfo], revision: u64, mode: Ruleset) {
        let made = Some((revision, mode, maps.len()));
        if self.made == made {
            return;
        }
        self.made = made;
        self.rows.clear();
        self.of.clear();
        let mut seen = HashMap::new();
        for (at, map) in maps.iter().enumerate() {
            let key = match known(map.catalogue.set_id.as_deref()) {
                Some(id) => (id, "", ""),
                None => (&map.artist[..], &map.title[..], &map.creator[..]),
            };
            let set = *seen.entry(key).or_insert_with(|| {
                self.rows.push(vec![]);
                self.rows.len() - 1
            });
            self.rows[set].push(at);
            self.of.push(set);
        }
        for rows in &mut self.rows {
            let rating = |row: &usize| stars(&maps[*row]).unwrap_or_default();
            rows.sort_by(|a, b| rating(a).total_cmp(&rating(b)));
        }
        let row = |rows: &Vec<usize>| set(maps, rows);
        self.sets = self.rows.iter().map(row).collect();
    }

    /// The row to show, with the difficulty that choosing it selects: the one
    /// named by the words that say nothing about the beatmap itself.
    pub fn choose(&self, row: &Row, query: &Query, maps: &[MapInfo]) -> Row {
        let mut row = row.clone();
        if let Run::Map(first) = row.run
            && let Some(named) = self.named(first, query, maps).first()
        {
            row.run = Run::Map(*named);
        }
        row
    }
    /// Difficulties of the set of this row that fit the words left over.
    fn named(&self, row: usize, query: &Query, maps: &[MapInfo]) -> Vec<usize> {
        let Some(rows) = self.of.get(row).and_then(|set| self.rows.get(*set)) else {
            return vec![];
        };
        let map = &maps[row];
        let own = fold(&format!("{} {} {}", map.title, map.artist, map.creator));
        let left = query.words.iter().filter(|word| !own.contains(*word));
        let left: Vec<_> = left.collect();
        let fits = |row: &&usize| {
            let name = fold(&maps[**row].version);
            left.iter().all(|word| name.contains(*word))
        };
        let named: Vec<_> = rows.iter().filter(fits).copied().collect();
        // A number or a mistyped word names none of them.
        if named.is_empty() {
            rows.clone()
        } else {
            named
        }
    }

    /// Single difficulties, for the commands that need one.
    pub fn difficulties(
        &self,
        typed: &str,
        query: &Query,
        maps: &[MapInfo],
        run: impl Fn(usize) -> Run,
    ) -> Vec<Row> {
        let number = address(typed);
        let named = (number != typed).then(|| Query::new(number));
        let query = named.as_ref().unwrap_or(query);
        let sets: Vec<_> = if query.is_empty() {
            self.sets.iter().take(MOST).collect()
        } else {
            rank::find(self.sets.iter(), query)
        };
        let first = |row: &&Row| match row.run {
            Run::Map(first) => Some(first),
            _ => None,
        };
        let firsts = sets.iter().filter_map(first);
        let rows = firsts.flat_map(|first| self.named(first, query, maps));
        rows.take(MOST)
            .map(|row| Row {
                run: run(row),
                ..difficulty(maps, row)
            })
            .collect()
    }
}

/// One difficulty, to select it.
pub fn difficulty(maps: &[MapInfo], row: usize) -> Row {
    let map = &maps[row];
    Row {
        group: Group::Maps,
        note: format!("{} · {}", map.version, map.artist),
        words: map.creator.clone(),
        icon: Icon::Map(row),
        stars: stars(map).map(|stars| [stars; 2]),
        run: Run::Map(row),
        ..Row::new(format!("row:{row}"), &map.title)
    }
}

fn set(maps: &[MapInfo], rows: &[usize]) -> Row {
    let map = &maps[rows[0]];
    let id = known(map.catalogue.set_id.as_deref());
    let mut words: Vec<_> = rows.iter().map(|&row| &maps[row].version[..]).collect();
    words.extend(id);
    let rated = rows.iter().filter_map(|&row| stars(&maps[row]));
    let range = rated.fold(None, |range: Option<[f64; 2]>, stars| {
        let [low, high] = range.unwrap_or([stars; 2]);
        Some([low.min(stars), high.max(stars)])
    });
    let name = id.map_or_else(
        || format!("map:{}/{}/{}", map.artist, map.title, map.creator),
        |id| format!("map:{id}"),
    );
    Row {
        group: Group::Maps,
        note: format!("{} · {}", map.artist, map.creator),
        words: words.join(" "),
        icon: Icon::Map(rows[0]),
        stars: range,
        run: Run::Map(rows[0]),
        ..Row::new(name, &map.title)
    }
    .ready()
}

/// Something of the client, for `Client::follow_found`.
#[derive(Clone, Debug, PartialEq)]
pub struct Do(Deed);
#[derive(Clone, Debug, PartialEq)]
enum Deed {
    Go(Destination),
    Collection(u64),
    Requests,
    Open(Popup),
    Bar,
    Guide,
    Mods,
    Random,
    Play,
    Music,
    NextSong,
    Mute,
    Profile(String),
    Editor,
    Generator,
    Exit,
}

struct Build<'a> {
    ctx: &'a Context,
    rows: Vec<Row>,
}
impl Build<'_> {
    fn add(&mut self, id: &str, name: &str, icon: Drawing, deed: Deed) -> &mut Row {
        let group = if id.starts_with("do:") {
            Group::Commands
        } else {
            Group::Places
        };
        self.rows.push(Row {
            group,
            icon: Icon::Drawing(icon),
            run: Run::Client(Do(deed)),
            ..Row::new(id, name)
        });
        self.rows.last_mut().unwrap()
    }
    fn key(&self, command: Cmd) -> String {
        key(self.ctx, command)
    }
}
/// Its keys as the top bar writes them.
fn key(ctx: &Context, command: Cmd) -> String {
    command.active(ctx).label().replace('+', " ")
}

impl Client {
    /// Everything the client can open or do, without the beatmaps.
    pub fn find_rows(
        &self,
        ctx: &Context,
        settings: &Settings,
        playing: Option<&MapInfo>,
    ) -> Vec<Row> {
        let mut all = Build { ctx, rows: vec![] };
        self.find_places(&mut all);
        self.find_actions(&mut all, playing);
        all.rows.extend(crate::settings::find_rows(settings));
        all.rows
    }

    /// The settings alone, for a paused play.
    pub fn find_settings(settings: &Settings) -> Vec<Row> {
        crate::settings::find_rows(settings)
    }

    fn find_places(&self, all: &mut Build<'_>) {
        use Destination as To;
        let go = |to| Deed::Go(to);

        let k = all.key(Cmd::MainMenu);
        let row = all.add("go:home", tr("bar.home"), drawing::HOUSE, go(To::Home));
        row.key = k;
        row.words = "home accueil".into();
        row.here = self.home;

        let row = all.add("go:select", "Song Select", drawing::LIST, go(To::Select));
        row.words = "play solo jouer selection beatmaps".into();
        row.here = !self.home;

        let library = tr("bar.library");
        let row = all.add("go:library", library, drawing::FOLDER, go(To::Collections));
        row.words = "library bibliotheque collections installed beatmaps".into();

        let k = all.key(Cmd::GetBeatmaps);
        let get = tr("bar.get");
        let row = all.add("go:get", get, drawing::DOWNLOAD, go(To::Catalogue));
        row.key = k;
        row.words = "get download telecharger catalogue torii hinai".into();

        let queued = self.queue.items.len();
        let row = all.add("go:queue", tr("queue.title"), drawing::QUEUE, go(To::Queue));
        row.value = if queued == 0 {
            tr("find.empty").into()
        } else {
            count("queue.beatmaps", queued)
        };
        row.words = "play queue file attente".into();

        let twitch = &self.settings.host.twitch;
        if !twitch.connection.is_empty() {
            let row = all.add(
                "go:requests",
                tr("find.requests"),
                drawing::CHAT,
                Deed::Requests,
            );
            row.note = tr("find.from_twitch").into();
            row.words = "requests demandes".into();
            if !twitch.requests.is_empty() {
                row.value = twitch.requests.len().to_string();
            }
        }

        for collection in &self.search_index.named {
            let icon = if collection.query.is_some() {
                drawing::SMART
            } else {
                drawing::NOTE
            };
            let id = format!("collection:{}", collection.id);
            let row = all.add(&id, &collection.name, icon, Deed::Collection(collection.id));
            row.note = tr("find.collection").into();
            row.words = "collection".into();
            row.value = count("find.difficulties", collection.maps.len());
        }

        let k = all.key(Cmd::Profile);
        let row = all.add(
            "go:profile",
            tr("bar.profile"),
            drawing::USER,
            go(To::Profiles),
        );
        row.key = k;
        row.value = self.player_name();
        row.words = "profile profil scores statistics".into();

        let row = all.add(
            "go:ranked",
            tr("bar.ranked"),
            drawing::GLOBE,
            go(To::Ranked),
        );
        row.note = tr("bar.profile").into();
        row.words = "ranked classement leaderboard".into();

        let k = all.key(Cmd::Mods);
        let row = all.add("go:mods", "Mod Select", drawing::MODS, Deed::Mods);
        row.key = k;
        row.words = "mods".into();

        let k = all.key(Cmd::Settings);
        let settings = tr("bar.settings");
        let row = all.add("go:settings", settings, drawing::GEAR, go(To::Settings));
        row.key = k;
        row.words = "settings reglages options parametres preferences".into();

        let k = all.key(Cmd::Notifications);
        let row = all.add(
            "go:notices",
            tr("bar.notices"),
            drawing::BELL,
            Deed::Open(Popup::Notices),
        );
        row.key = k;
        row.words = "notifications alertes downloads telechargements".into();
        let new = self.notices.unread();
        if new > 0 {
            row.value = count("find.new", new);
        }

        let k = all.key(Cmd::Music);
        let row = all.add(
            "go:music",
            tr("find.music"),
            drawing::NOTE,
            Deed::Open(Popup::Music),
        );
        row.key = k;
        row.words = "music player musique now playing playlist".into();

        for (id, name, icon, to, words) in [
            (
                "go:skin",
                "Skin Workshop",
                drawing::BRUSH,
                go(To::Workshop),
                "atelier skins editor hud gameplay",
            ),
            (
                "go:interface",
                "Interface Workshop",
                drawing::WINDOW,
                go(To::InterfaceEditor),
                "atelier interface editor modifier",
            ),
            (
                "go:editor",
                tr("find.editor"),
                drawing::PENCIL,
                Deed::Editor,
                "beatmap editor editeur map create creer",
            ),
            (
                "go:generator",
                "Mapperatorinator",
                drawing::WAND,
                Deed::Generator,
                "generator generateur ia ai create creer",
            ),
        ] {
            all.add(id, name, icon, to).words = words.into();
        }
    }

    fn find_actions(&self, all: &mut Build<'_>, playing: Option<&MapInfo>) {
        if let Some(map) = playing {
            let name = fill("find.play", &[("title", &map.title)]);
            let row = all.add("do:play", &name, drawing::PLAY, Deed::Play);
            row.note.clone_from(&map.version);
            row.words = "play jouer start".into();
            row.lift = Some(60.);

            let k = all.key(Cmd::Random);
            let name = tr("find.random");
            let row = all.add("do:random", name, drawing::SHUFFLE, Deed::Random);
            row.key = k;
            row.words = "random hasard aleatoire".into();
        }

        let (active, profiles) = self.player_list();
        for (id, name) in profiles.iter().filter(|(id, _)| id != active) {
            let row = all.add(
                &format!("do:profile/{id}"),
                &fill("find.play_as", &[("name", name)]),
                drawing::USER,
                Deed::Profile(id.clone()),
            );
            row.note = tr("find.local_profile").into();
            row.words = "switch changer profil profile play as".into();
        }
        let new = tr("bar.new_profile");
        let to = Deed::Go(Destination::NewProfile);
        all.add("do:new_profile", new, drawing::PLUS, to).words =
            "new profile nouveau profil create".into();

        if playing.is_some() {
            let (name, icon) = if self.media.still() {
                (tr("find.play_music"), drawing::PLAY)
            } else {
                (tr("find.pause_music"), drawing::PAUSE)
            };
            let k = all.key(Cmd::PauseTrack);
            let row = all.add("do:music", name, icon, Deed::Music);
            row.key = k;
            row.words = "play pause music musique lecture".into();

            let k = all.key(Cmd::NextTrack);
            let name = tr("find.next_song");
            let row = all.add("do:next_song", name, drawing::NEXT, Deed::NextSong);
            row.key = k;
            row.words = "next track song musique suivante".into();
        }
        let (name, icon) = if self.media.muted {
            (tr("music.unmute"), drawing::SOUND)
        } else {
            (tr("music.mute"), drawing::MUTE)
        };
        let k = all.key(Cmd::Mute);
        let row = all.add("do:mute", name, icon, Deed::Mute);
        row.key = k;
        row.words = "mute unmute son couper volume".into();

        let name = if topbar::is_gone(all.ctx) {
            tr("find.show_bar")
        } else {
            tr("find.hide_bar")
        };
        let k = all.key(Cmd::ToggleBar);
        let row = all.add("do:bar", name, drawing::WINDOW, Deed::Bar);
        row.key = k;
        row.words = "top bar toolbar barre haut".into();

        let k = all.key(Cmd::Guide);
        let row = all.add("do:guide", tr("guide.show"), drawing::HELP, Deed::Guide);
        row.key = k;
        row.words = "guide help tutorial visit aide tutoriel visite".into();

        let row = all.add("do:exit", tr("find.exit"), drawing::CROSS, Deed::Exit);
        row.words = "exit quit quitter fermer".into();
    }

    /// Does what was chosen with the next frame, once the search is gone.
    pub fn follow_found(&mut self, what: Do) {
        self.found = Some(what);
    }
    /// Shows this text in the search of Song Select.
    pub fn search_here(&mut self, text: String) {
        self.reveal_map();
        self.search = text;
    }

    pub(crate) fn run_found(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        let Some(Do(deed)) = self.found.take() else {
            return;
        };
        let select = matches!(deed, Deed::Mods | Deed::Random | Deed::Play);
        if select {
            self.home = false;
            self.close_library();
        }
        match deed {
            Deed::Go(to) => self.go(to, view, action),
            Deed::Collection(id) => {
                self.reveal_map();
                self.search_index.filter(Some(id));
            }
            Deed::Requests => self.open_queue(),
            Deed::Open(popup) => topbar::open(ctx, popup),
            Deed::Guide => crate::guide::ask(ctx),
            Deed::Bar => {
                let said = topbar::toggle(ctx);
                self.notices.say(said);
            }
            Deed::Mods => self.song.open_mods(),
            Deed::Random => self.song.ask_random(),
            Deed::Play => *action = Action::PlayRow(view.selected),
            Deed::Music => self.media.request(crate::Transport::Toggle),
            Deed::NextSong => self.change_song(view, false, action),
            Deed::Mute => self.media.volume = Some(crate::Volume::Mute),
            Deed::Profile(id) => *action = Action::Local(LocalAction::Switch(id)),
            Deed::Editor => *action = Action::BeatmapEditor,
            Deed::Generator => *action = Action::Mapperatorinator,
            Deed::Exit => {
                self.open_menu();
                self.menu.ask_exit();
            }
        }
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song_select::tests::fixture_map;

    fn map(set: Option<&str>, title: &str, version: &str, stars: f64) -> MapInfo {
        let mut map = MapInfo {
            title: title.into(),
            artist: "Ritsu".into(),
            creator: "Nora".into(),
            version: version.into(),
            ..fixture_map()
        };
        map.catalogue.set_id = set.map(Into::into);
        map.difficulty = Some(ritsu_contracts::Difficulty {
            stars,
            ..Default::default()
        });
        map
    }
    fn library() -> (Maps, Vec<MapInfo>) {
        let maps = vec![
            map(Some("7"), "Violet", "Insane", 5.),
            map(Some("7"), "Violet", "Easy", 1.5),
            map(None, "Amber", "Hard", 3.),
            map(Some("7"), "Violet", "Insane Plus", 5.5),
            map(None, "Amber", "Normal", 0.),
        ];
        let mut index = Maps::default();
        index.sync(&maps, 1, Ruleset::Osu);
        (index, maps)
    }
    fn chosen(typed: &str) -> Vec<Run> {
        let (index, maps) = library();
        let query = Query::new(typed);
        let found = rank::find(index.sets.iter(), &query);
        found
            .into_iter()
            .map(|row| index.choose(row, &query, &maps).run)
            .collect()
    }

    #[test]
    fn a_beatmap_is_one_row_with_the_range_of_its_difficulties() {
        let (index, _) = library();
        assert_eq!(index.sets.len(), 2);
        assert_eq!(index.sets[0].stars, Some([1.5, 5.5]));
        // The unknown rating is not a zero.
        assert_eq!(index.sets[1].stars, Some([3.; 2]));
        assert_eq!(index.sets[1].note, "Ritsu · Nora");
    }

    #[test]
    fn other_words_choose_the_difficulty() {
        assert_eq!(chosen("violet"), [Run::Map(1)]);
        assert_eq!(chosen("violet insane"), [Run::Map(0)]);
        assert_eq!(chosen("violet plus"), [Run::Map(3)]);
        assert_eq!(chosen("violet nora"), [Run::Map(1)]);
        assert!(chosen("violet nothing").is_empty());
    }

    #[test]
    fn single_difficulties_are_found_by_name_number_or_address() {
        let (index, maps) = library();
        let find = |typed: &str| {
            let rows = index.difficulties(typed, &Query::new(typed), &maps, Run::Map);
            rows.into_iter().map(|row| row.run).collect::<Vec<_>>()
        };
        let whole = [1, 0, 3].map(Run::Map);
        assert_eq!(find("violet"), whole);
        assert_eq!(find("7"), whole);
        assert_eq!(find("https://osu.ppy.sh/beatmapsets/7#osu/12"), whole);
        assert_eq!(find("hard"), [Run::Map(2)]);
        assert_eq!(find("").len(), 5);
    }

    #[test]
    fn the_library_is_read_again_when_it_changes() {
        let (mut index, mut maps) = library();
        maps.push(map(Some("9"), "Coral", "Easy", 1.));
        index.sync(&maps, 1, Ruleset::Osu);
        assert_eq!(index.sets.len(), 3);
        maps[5].title = "Dune".into();
        index.sync(&maps, 1, Ruleset::Osu);
        assert_eq!(index.sets[2].name, "Coral");
        index.sync(&maps, 2, Ruleset::Osu);
        assert_eq!(index.sets[2].name, "Dune");
    }
}
