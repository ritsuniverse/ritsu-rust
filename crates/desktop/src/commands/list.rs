//! Every command of the search, and why some cannot run here.
use super::{reports::pp, *};
use ritsu_client::finder::{Group, Icon, Takes};
use ritsu_framework::ui::drawing::*;
use Takes::{Choice as One, Map, Nothing, Value};

/// What is typed after the slash, what it does, its icon, what it takes, and
/// other words that find it.
type Line = (
    &'static str,
    fn() -> &'static str,
    Drawing,
    Takes,
    &'static str,
);
#[rustfmt::skip]
const COMMANDS: &[Line] = &[
    ("map", || tr("command.map"), TARGET, Nothing, "attributes attributs pp"),
    ("map find", || tr("command.map_find"), SEARCH, Map, "chercher"),
    ("strains", || tr("command.strains"), CHART, One, "graph courbe"),
    ("simulate", || tr("command.simulate"), CALCULATOR, Nothing, "visualize calculer pp"),
    ("simulate map", || tr("command.simulate_map"), CALCULATOR, Map, "calculer"),
    ("favorite", || tr("command.favorite"), HEART, Nothing, "favourite favoris coeur"),
    ("recent", || tr("command.recent"), CLOCK, Nothing, "last dernier"),
    ("top", || tr("command.top"), TROPHY, One, "best meilleurs performance"),
    ("history", || tr("command.history"), CLOCK, One, "historique"),
    ("scores", || tr("command.scores"), LIST, One, ""),
    ("pinned", || tr("command.pinned"), STAR, One, "marked epingle"),
    ("mapper top", || tr("command.mapper_top"), USER, Value, "createur"),
    ("mostplayed", || tr("command.mostplayed"), RETRY, One, "plus jouees"),
    ("recommend", || tr("command.recommend"), SMART, One, "conseil suggestion"),
    ("nochoke", || tr("command.nochoke"), SMART, One, "full combo fc"),
    ("whatif", || tr("command.whatif"), CALCULATOR, Value, "projection"),
    ("reach", || tr("command.reach"), DOWN, Value, "atteindre goal"),
    ("profile", || tr("command.profile"), USER, Nothing, "statistics statistiques"),
    ("skillcard", || tr("command.skillcard"), TARGET, Nothing, "skill card skills carte competences niveau level aim speed"),
    ("compare score", || tr("command.compare_score"), CHART, Nothing, "comparer"),
    ("compare profile", || tr("command.compare_profile"), USER, One, "comparer"),
    ("compare top", || tr("command.compare_top"), TROPHY, Value, "comparer"),
    ("scores manage", || tr("command.scores_manage"), LIST, Nothing, "gerer pp rules exclude"),
    ("import replay", || tr("command.import_replay"), DOWNLOAD, Nothing, "importer"),
    ("watch replay", || tr("command.watch_replay"), PLAY, Nothing, "regarder osr orr open"),
    ("speedrun", || tr("command.speedrun"), CLOCK, Nothing, "goal"),
    ("hide", || tr("command.hide"), CROSS, Nothing, "cacher masquer"),
    ("restore maps", || tr("command.restore_maps"), UNDO, Nothing, "hidden cachees"),
    ("queue add", || tr("command.queue_add"), PLUS, Nothing, "file ajouter"),
    ("queue next", || tr("command.queue_next"), NEXT, Nothing, "file suivant"),
    ("queue remove", || tr("command.queue_remove"), CROSS, One, "file retirer"),
    ("queue up", || tr("command.queue_up"), UP, One, "file monter"),
    ("queue down", || tr("command.queue_down"), DOWN, One, "file descendre"),
    ("mods", || tr("command.mods"), MODS, One, "preset"),
    ("mods save", || tr("command.mods_save"), CHECK, Value, "preset enregistrer"),
    ("mods load", || tr("command.mods_load"), FOLDER, One, "preset charger"),
    ("mods delete", || tr("command.mods_delete"), TRASH, One, "preset supprimer"),
    ("mods import", || tr("command.mods_import"), DOWNLOAD, Nothing, "preset importer"),
    ("mods export", || tr("command.mods_export"), UP, Nothing, "preset exporter"),
    ("rate", || tr("command.rate"), METRONOME, Value, "vitesse speed"),
    ("bpm", || tr("command.bpm"), METRONOME, Value, "vitesse speed rate tempo"),
    ("session save", || tr("command.session_save"), CHECK, Value, "enregistrer"),
    ("session load", || tr("command.session_load"), FOLDER, One, "charger"),
    ("session delete", || tr("command.session_delete"), TRASH, One, "supprimer"),
    ("profiler start", || tr("command.profiler_start"), CLOCK, Nothing, "capture record"),
    ("profiler continuous", || tr("command.profiler_continuous"), CLOCK, Nothing, "capture record"),
    ("profiler spikes", || tr("command.profiler_spikes"), CLOCK, Nothing, "capture record"),
    ("profiler stop", || tr("command.profiler_stop"), CLOCK, Nothing, "capture record"),
];
/// Osu! has its own screens for these.
const OTHER_MODES: [&str; 6] = [
    "mods save",
    "mods load",
    "mods delete",
    "mods import",
    "mods export",
    "rate",
];

impl App {
    pub(super) fn command_rows(&self) -> Vec<Row> {
        let library = self.browser_library();
        let selected = library.maps.get(self.browser_selected());
        let native = self.modes.active();
        let mut rows: Vec<_> = COMMANDS
            .iter()
            .filter(|line| native || !OTHER_MODES.contains(&line.0))
            .map(|&(name, does, icon, takes, words)| Row {
                command: Some(name),
                takes: match name {
                    // The answer depends on what is typed.
                    "simulate" | "mods" if native => Value,
                    "compare score" if native => One,
                    _ => takes,
                },
                icon: Icon::Drawing(icon),
                words: words.into(),
                run: Run::Command(name, String::new()),
                keep: name == "queue add",
                hint: match name {
                    "map find" | "simulate map" => tr("command.hint_map"),
                    "mapper top" => tr("command.hint_mapper"),
                    "whatif" => tr("command.hint_score"),
                    "reach" => tr("command.hint_total"),
                    "bpm" => "<BPM> [--keep-ar]",
                    "rate" => "<0.50 – 2.00>",
                    "session save" | "mods save" => tr("command.hint_name"),
                    "simulate" if native => tr("command.hint_simulate"),
                    "mods" if native => "<HD DT>",
                    _ => "",
                },
                why: self.unavailable(name).unwrap_or_default().into(),
                ..Row::new(format!("/{name}"), does())
            })
            .collect();

        let book = self.ui.command_book();
        let title = selected.map_or("", |map| &map.title);
        for row in &mut rows {
            row.value = match row.command.unwrap_or_default() {
                "map" => selected
                    .and_then(|map| map.difficulty)
                    .map_or(String::new(), |d| {
                        let max = d
                            .max_pp
                            .map_or(String::new(), |max| format!("  {}", pp(max)));
                        format!("★ {:.2}{max}", d.stars)
                    }),
                "favorite" => title.into(),
                "queue add" => selected.map_or(String::new(), |map| {
                    format!("{} [{}]", map.title, map.version)
                }),
                "queue next" => {
                    let next = self.ui.command_queue().iter().find_map(|item| *item);
                    let map = next.and_then(|at| library.maps.get(at));
                    map.map_or(String::new(), |map| map.title.clone())
                }
                "recent" if !native => {
                    let last = book.plays.iter().max_by_key(|p| p.unix_seconds);
                    last.map_or(String::new(), |p| p.title.clone())
                }
                "profile" => self.ui.player_name(),
                _ => continue,
            };
        }

        let page = |id: &str, name, icon, command, words: &str| Row {
            group: Group::Places,
            icon: Icon::Drawing(icon),
            note: tr("bar.profile").into(),
            words: words.into(),
            run: Run::Command(command, String::new()),
            ..Row::new(id, name)
        };
        rows.extend([
            page(
                "go:mastery",
                tr("find.mastery"),
                STAR,
                "mastery",
                "mod mastery maitrise",
            ),
            page(
                "go:history",
                tr("find.history"),
                CLOCK,
                "timeline",
                "profile history historique",
            ),
            page(
                "go:ranking",
                tr("find.ranking"),
                TROPHY,
                "ranking",
                "ranking classement compare",
            ),
        ]);
        let mods = self.active_mods();
        if !mods.is_empty() {
            rows.push(Row {
                chips: mods,
                icon: Icon::Drawing(UNDO),
                words: "remove all mods reset enlever".into(),
                run: Run::Command("mods reset", String::new()),
                ..Row::new("do:reset", tr("find.remove_mods"))
            });
        }
        rows
    }

    pub(super) fn active_mods(&self) -> Vec<String> {
        match self.modes.mode {
            Some(mode) => modes::codes(mode, self.mode_bits()),
            None => ritsu_client::finder::codes(&self.config),
        }
    }

    /// Why this command cannot do anything for now.
    fn unavailable(&self, name: &str) -> Option<&'static str> {
        let library = self.browser_library();
        let book = self.ui.command_book();
        let osu = !self.modes.active();
        let why = match name {
            "bpm" | "session save" | "rate" if !self.ui.in_selection() => tr("command.only_select"),
            "map" | "strains" | "simulate" | "favorite" | "hide" | "queue add" | "bpm" | "rate"
                if library.maps.is_empty() =>
            {
                tr("command.no_map")
            }
            "queue next" | "queue remove" | "queue up" | "queue down"
                if self.ui.command_queue().is_empty() =>
            {
                tr("command.queue_empty")
            }
            "skillcard" if !osu => tr("command.only_osu"),
            // Reading the replays of another mode takes longer: it waits
            // until one of these is chosen.
            "recent" | "top" | "history" | "mapper top" | "mostplayed" | "nochoke"
            | "skillcard"
                if osu && book.plays.is_empty() =>
            {
                tr("command.no_score")
            }
            "scores" | "compare score" if osu => {
                let id = library.ids.get(self.selected).filter(|id| !id.is_empty());
                let id = id?;
                if book.plays.iter().any(|p| p.map == *id) {
                    return None;
                }
                tr("command.no_score_here")
            }
            "compare profile" | "compare top" if self.profile_count() < 2 => {
                tr("command.no_other_profile")
            }
            "session load" | "session delete"
                if self.session_choices().is_ok_and(|all| all.is_empty()) =>
            {
                tr("command.no_session")
            }
            "profiler stop" if !self.profiler.active() => tr("command.no_capture"),
            _ => return None,
        };
        Some(why)
    }
    fn profile_count(&self) -> usize {
        let root = self.lib.dir.parent();
        root.map_or(0, |root| crate::preferences::profiles(root).len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_command_is_there_once_and_belongs_to_its_modes() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let names = |app: &App| -> Vec<_> {
            let rows = app.command_rows();
            rows.iter().filter_map(|row| row.command).collect()
        };
        let osu = names(&app);
        assert_eq!(osu.len(), COMMANDS.len() - OTHER_MODES.len());
        let once: std::collections::BTreeSet<_> = osu.iter().collect();
        assert_eq!(once.len(), osu.len());
        assert!(!osu.contains(&"rate"));
        app.switch_mode(ritsu_contracts::profiles::Ruleset::Taiko)
            .unwrap();
        assert_eq!(names(&app).len(), COMMANDS.len());
    }

    #[test]
    fn a_new_profile_says_what_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::new(dir.path().into(), None).unwrap();
        let rows = app.command_rows();
        let why = |name| {
            let row = rows.iter().find(|row| row.command == Some(name)).unwrap();
            row.why.clone()
        };
        assert_eq!(why("top"), "No local score yet");
        assert_eq!(why("queue next"), "The queue is empty");
        assert_eq!(why("session load"), "No saved session");
        assert_eq!(why("map"), "");
    }
}
