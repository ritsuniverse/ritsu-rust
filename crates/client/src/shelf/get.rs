//! The filters of the catalogues.
use super::*;
use egui::Align2;
use head::{Flow, select_width, toggle, toggle_width};
use ritsu_contracts::catalogue::STATUSES;
use ritsu_framework::ui::{Label, Panel, Region, press};

/// Their numbers in both catalogues.
const GENRES: [u8; 13] = [0, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14];
const LANGUAGES: [u8; 14] = [0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14];
const MODES: [Option<Ruleset>; 5] = [
    None,
    Some(Ruleset::Osu),
    Some(Ruleset::Taiko),
    Some(Ruleset::Catch),
    Some(Ruleset::Mania),
];

pub(super) fn sorts() -> Vec<&'static str> {
    vec![
        tr("get.by_ranked"),
        tr("get.by_relevance"),
        tr("get.by_updated"),
        tr("get.by_plays"),
        tr("get.by_favourites"),
        tr("get.by_rating"),
        tr("lib.by_difficulty"),
        tr("lib.by_title"),
        tr("lib.by_artist"),
    ]
}
fn statuses() -> [&'static str; 7] {
    [
        tr("get.leaderboard"),
        tr("get.any"),
        tr("get.ranked"),
        tr("get.qualified"),
        tr("get.loved"),
        tr("get.pending"),
        tr("get.graveyard"),
    ]
}
fn genre(id: u8) -> &'static str {
    match id {
        2 => tr("genre.game"),
        3 => tr("genre.anime"),
        4 => tr("genre.rock"),
        5 => tr("genre.pop"),
        6 => tr("genre.rest"),
        7 => tr("genre.novelty"),
        9 => tr("genre.hip_hop"),
        10 => tr("genre.electronic"),
        11 => tr("genre.metal"),
        12 => tr("genre.classical"),
        13 => tr("genre.folk"),
        14 => tr("genre.jazz"),
        _ => tr("genre.any"),
    }
}
fn language(id: u8) -> &'static str {
    match id {
        2 => tr("spoken.english"),
        3 => tr("spoken.japanese"),
        4 => tr("spoken.chinese"),
        5 => tr("spoken.instrumental"),
        6 => tr("spoken.korean"),
        7 => tr("spoken.french"),
        8 => tr("spoken.german"),
        9 => tr("spoken.swedish"),
        10 => tr("spoken.spanish"),
        11 => tr("spoken.italian"),
        12 => tr("spoken.russian"),
        13 => tr("spoken.polish"),
        14 => tr("spoken.rest"),
        _ => tr("spoken.any"),
    }
}

impl Shelf {
    /// Returns where they end.
    pub(super) fn filters(&mut self, ui: &Ui, area: Rect, u: f32, facts: &Facts<'_>) -> f32 {
        let ctx = ui.ctx();
        let mut flow = Flow::new(area, 3.6 * u, u);
        let modes = [
            tr("get.modes"),
            "osu!",
            "osu!taiko",
            "osu!catch",
            "osu!mania",
        ];
        choose(
            ui,
            &mut flow,
            u,
            "mode",
            &modes,
            &MODES,
            &mut self.shop.query.ruleset,
        );
        let names = statuses();
        choose(
            ui,
            &mut flow,
            u,
            "status",
            &names,
            &STATUSES,
            &mut self.shop.query.status,
        );
        let name = tr("get.hide");
        let rect = flow.next(toggle_width(ctx, u, name));
        toggle(
            ui,
            Id::new("get-hide"),
            rect,
            u,
            name,
            "",
            &mut self.shop.hide,
        );

        let extras = self.shop.extras();
        let mut name = tr("get.filters").to_owned();
        if extras > 0 {
            name += &format!(" · {extras}");
        }
        let label = Label::new(1.45 * u, TEXT).bold();
        let rect = flow.next(label.measure(ctx, &name).x + 2.6 * u);
        let rect = rect.shrink2(vec2(0., 0.2 * u));
        let more = self.shop.more;
        let shape = Panel::new(CONTROL).rounded(0.7 * u);
        let hit = press(ui, Id::new("get-more"), &shape, rect);
        let rest = if more { RAISED } else { CONTROL };
        let p = ui.painter();
        Panel::new(rest.lerp_to_gamma(HOVER, hit.hover))
            .rounded(0.7 * u)
            .paint(p, Region::new(rect));
        let ink = if more { PINK } else { TEXT };
        label
            .ink(ink)
            .at(p, rect.center(), Align2::CENTER_CENTER, &name);
        hit.ring(p, shape, rect, u);
        self.shop.more ^= hit.clicked;

        // Where the downloads go, with the folders of each collection.
        let nodes = facts.nodes.iter().filter(|node| node.query.is_none());
        let nodes: Vec<_> = nodes.collect();
        let paths: Vec<String> = nodes.iter().map(|node| facts.path(node)).collect();
        let mut names = vec![tr("get.no_collection")];
        names.extend(paths.iter().map(String::as_str));
        let mut ids = vec![None];
        ids.extend(nodes.iter().map(|node| Some(node.id)));
        let label = Label::new(1.5 * u, SECONDARY);
        let text = tr("get.into");
        let before = label.measure(ctx, text).x + 0.7 * u;
        let wide = select_width(ctx, u, &names).clamp(16. * u, 26. * u);
        let rect = flow.last(before + wide);
        label.at(ui.painter(), rect.left_center(), Align2::LEFT_CENTER, text);
        spot::mark(ctx, "get.into", rect, Form::Upright);
        let rect = rect.with_min_x(rect.left() + before);
        let mut at = ids.iter().position(|id| *id == self.shop.into).unwrap_or(0);
        let mut select = Select::new(&names).fill(RAISED);
        if names.len() > 12 {
            select = select.search(tr("get.find_collection"), tr("get.no_match"));
        }
        if select.show(ui, Id::new("get-into"), rect, u, &mut at) {
            self.shop.into = ids[at];
        }
        if !self.shop.more {
            return flow.bottom();
        }
        let mut flow = Flow::new(area.with_min_y(flow.bottom() + 0.9 * u), 3.6 * u, u);
        let query = &mut self.shop.query;
        choose(
            ui,
            &mut flow,
            u,
            "genre",
            &GENRES.map(genre),
            &GENRES,
            &mut query.genre,
        );
        let names = LANGUAGES.map(language);
        choose(
            ui,
            &mut flow,
            u,
            "language",
            &names,
            &LANGUAGES,
            &mut query.language,
        );
        // Only Torii can leave these out.
        let only = tr("get.only_torii");
        for (key, name, tip, value) in [
            ("video", tr("get.video"), "", &mut query.video),
            (
                "storyboard",
                tr("get.storyboard"),
                "",
                &mut query.storyboard,
            ),
            (
                "converts",
                tr("get.converts"),
                tr("get.converts_tip"),
                &mut query.converts,
            ),
            ("torii", tr("get.torii"), only, &mut query.torii),
            ("ai", tr("get.ai"), only, &mut query.ai),
            ("explicit", tr("get.explicit"), "", &mut query.explicit),
        ] {
            let rect = flow.next(toggle_width(ctx, u, name));
            toggle(ui, Id::new(("get", key)), rect, u, name, tip, value);
        }
        flow.bottom()
    }
}

fn choose<T: PartialEq + Copy>(
    ui: &Ui,
    flow: &mut Flow,
    u: f32,
    key: &str,
    names: &[&str],
    values: &[T],
    value: &mut T,
) {
    let rect = flow.next(select_width(ui.ctx(), u, names));
    let mut at = values.iter().position(|v| v == value).unwrap_or(0);
    let select = Select::new(names).fill(RAISED);
    if select.show(ui, Id::new(("get", key)), rect, u, &mut at) {
        *value = values[at];
    }
}
