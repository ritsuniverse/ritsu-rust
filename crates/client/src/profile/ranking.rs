//! The profiles of this computer against each other. Nothing here is online.
use super::{blocks::*, sections::*, *};
use egui::{Align2, Sense};
use ritsu_contracts::ranked::{Player, Score};
use ritsu_framework::ui::press_with;

const ROW: f32 = 5.4;
const GAP: f32 = 0.4;

/// A line of the right column.
struct Line<'a> {
    /// Whose play it is.
    player: &'a Player,
    score: &'a Score,
    title: String,
    note: String,
    value: String,
    ink: Color32,
}

impl Page {
    pub(super) fn ranking(&mut self, ui: &Ui, area: Rect, y: f32, facts: &Facts<'_>) -> f32 {
        let u = facts.u;
        let (left, right) = halves(area, u);
        let head = y + 1.7 * u;
        let at = pos2(left.left(), head);
        heading(ui.painter(), at, u, tr("prof.on_this_pc"), "");
        let mut cards: Vec<_> = facts.cards.iter().collect();
        cards.sort_by(|a, b| b.pp.total_cmp(&a.pp));
        let mut top = y + 4.4 * u;
        for (i, card) in cards.iter().enumerate() {
            let rect = left.with_min_y(top).with_max_y(top + ROW * u);
            top = rect.bottom() + GAP * u;
            if near(ui, rect) {
                self.rival_row(ui, rect, facts, card, i + 1);
            }
        }
        let first = top;
        let y = if left == right { top + 2. * u } else { y };
        let head = y + 1.7 * u;
        let at = pos2(right.left(), head);
        heading(ui.painter(), at, u, tr("prof.everyone"), "");
        if facts.cards.len() < 2 {
            // The same plays are already above.
            return nothing(ui, right, y + 3.2 * u, u, tr("prof.alone")).max(first);
        }
        let names = [tr("prof.top_plays"), tr("prof.top_maps"), tr("prof.versus")];
        let all = [Rivals::Plays, Rivals::Maps, Rivals::Versus];
        let now = all.iter().position(|r| *r == self.rivals).unwrap_or(0);
        let id = Id::new("profile-rivals");
        let at = pos2(right.right(), head);
        if let Some(to) = segments(ui, id, at, facts, &names, now) {
            self.rivals = all[to];
            self.more.remove(&List::Plays);
        }
        let y = y + 4.4 * u;
        let Some(board) = facts.board else {
            return nothing(ui, right, y - 1.2 * u, u, tr("prof.reading")).max(first);
        };
        let bottom = match self.rivals {
            Rivals::Plays => self.top_plays(ui, right, y, facts, board),
            Rivals::Maps => self.top_maps(ui, right, y, facts, board),
            Rivals::Versus => self.versus(ui, right, y, facts, board),
        };
        let bottom = if board.skipped > 0 {
            let text = ritsu_lang::count("prof.skipped", board.skipped);
            nothing(ui, right, bottom, u, &text)
        } else {
            bottom
        };
        bottom.max(first)
    }

    /// A profile, its place and its numbers. A click plays as it.
    fn rival_row(&mut self, ui: &Ui, rect: Rect, facts: &Facts<'_>, card: &Card, place: usize) {
        let u = facts.u;
        let hit = row(ui, Id::new("profile-rival").with(&card.id), rect, facts);
        let p = ui.painter();
        let y = rect.center().y;
        let grey = Label::new(1.65 * u, SECONDARY).tabular();
        let place = if card.pp > 0. {
            place.to_string()
        } else {
            "-".into()
        };
        let at = pos2(rect.left() + 4. * u, y);
        grey.bold().at(p, at, Align2::RIGHT_CENTER, &place);
        let picture = Rect::from_center_size(pos2(rect.left() + 7. * u, y), Vec2::splat(3. * u));
        face(p, picture, 0.8 * u, card, self.faces.get(&card.id));
        let mut x = rect.right() - 1.8 * u;
        let known = |text: String| if card.known { text } else { "…".into() };
        let pp = known(format!("{}pp", words::whole(card.pp)));
        let label = grey.bold().ink(LILAC);
        label.at(p, pos2(x, y), Align2::RIGHT_CENTER, &pp);
        x -= 9.4 * u;
        let plays = known(ritsu_lang::count("prof.plays_n", card.plays));
        grey.at(p, pos2(x, y), Align2::RIGHT_CENTER, &plays);
        x -= 10.4 * u;
        let accuracy = if card.plays > 0 {
            words::percent(card.accuracy)
        } else {
            "-".into()
        };
        grey.at(p, pos2(x, y), Align2::RIGHT_CENTER, &known(accuracy));
        x -= 8.4 * u;
        let name = Label::new(1.65 * u, TEXT).bold();
        let at = pos2(picture.right() + 1.4 * u, y);
        line(p, at, x, name, &card.name);
        let on = card.id == facts.active;
        let shape = Panel::new(SURFACE).rounded(0.8 * u);
        if on {
            shape
                .ring(0.2 * u, facts.tone.accent)
                .paint(p, Region::new(rect));
        }
        hit.ring(p, shape, rect, u);
        let said = if on {
            tr("prof.chip_active").to_owned()
        } else {
            fill("prof.play_as", &[("name", &card.name)])
        };
        tip(ui, &hit, u, &said);
        if hit.clicked && !on {
            self.push(Do::Switch(card.id.clone()));
        }
        if hit.secondary {
            self.ask(ui.ctx(), menus::Subject::Profile(card.id.clone()));
        }
    }

    fn top_plays(&mut self, ui: &Ui, area: Rect, y: f32, facts: &Facts<'_>, board: &Board) -> f32 {
        // One for each beatmap and profile, the most pp first.
        let mut all: Vec<_> = board
            .players
            .iter()
            .flat_map(|player| player.scores.iter().map(move |score| (player, score)))
            .filter(|(_, score)| score.place.is_some())
            .collect();
        all.sort_by(|a, b| {
            let value = |s: &Score| (s.pp.unwrap_or(-1.), s.points as f64);
            value(b.1)
                .partial_cmp(&value(a.1))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let lines = all.into_iter().map(|(player, score)| Line {
            player,
            score,
            title: score.title.clone(),
            note: format!(
                "{} · {} · {}",
                player.name,
                words::percent(score.accuracy),
                mods(score)
            ),
            value: score
                .pp
                .map_or_else(|| "-".into(), |pp| format!("{}pp", words::whole(pp))),
            ink: LILAC,
        });
        self.lines(ui, area, y, facts, board, List::Plays, lines.collect())
    }

    fn top_maps(&mut self, ui: &Ui, area: Rect, y: f32, facts: &Facts<'_>, board: &Board) -> f32 {
        let lines = board.maps.iter().filter_map(|map| {
            let &(player, score) = map.best.first()?;
            let player = &board.players[player];
            let score = &player.scores[score];
            Some(Line {
                player,
                score,
                title: map.title.clone(),
                note: format!(
                    "{} · {}",
                    fill("prof.held_by", &[("name", &player.name)]),
                    ritsu_lang::count("prof.profiles_n", map.best.len())
                ),
                value: words::thousands(score.points),
                ink: TEXT,
            })
        });
        self.lines(ui, area, y, facts, board, List::Maps, lines.collect())
    }

    /// The profile in use against another one, on the beatmaps they share.
    fn versus(&mut self, ui: &Ui, area: Rect, y: f32, facts: &Facts<'_>, board: &Board) -> f32 {
        let u = facts.u;
        let me = board.active;
        let others: Vec<_> = (0..board.players.len()).filter(|i| *i != me).collect();
        let Some(&first) = others.first() else {
            return nothing(ui, area, y - 1.2 * u, u, tr("prof.no_rival"));
        };
        let chosen = self.rival.as_deref();
        let chosen = others
            .iter()
            .position(|i| Some(board.players[*i].id.as_str()) == chosen);
        let mut at = chosen.unwrap_or(0);
        let names: Vec<_> = others
            .iter()
            .map(|i| board.players[*i].name.as_str())
            .collect();
        let rect = Rect::from_min_size(pos2(area.left(), y), vec2(28., 3.8) * u);
        let select = Select::new(&names).fill(facts.tone.control);
        if select.show(ui, Id::new("profile-versus"), rect, u, &mut at) {
            self.rival = Some(board.players[others[at]].id.clone());
            self.more.remove(&List::Shared);
        }
        let it = others.get(at).copied().unwrap_or(first);
        let (mut won, mut lost) = (0, 0);
        let mut lines = vec![];
        for map in &board.maps {
            let of = |player: usize| {
                let found = map.best.iter().find(|best| best.0 == player)?;
                Some(&board.players[player].scores[found.1])
            };
            let (Some(mine), Some(other)) = (of(me), of(it)) else {
                continue;
            };
            let gap = mine.points as i128 - other.points as i128;
            won += usize::from(gap > 0);
            lost += usize::from(gap < 0);
            let sign = if gap < 0 { "-" } else { "+" };
            lines.push(Line {
                player: &board.players[me],
                score: mine,
                title: map.title.clone(),
                note: format!(
                    "{} / {}",
                    words::thousands(mine.points),
                    words::thousands(other.points)
                ),
                value: format!("{sign}{}", words::large(gap.unsigned_abs())),
                ink: if gap < 0 {
                    Color32::from_rgb(255, 157, 157)
                } else {
                    LIME
                },
            });
        }
        let text = if lines.is_empty() {
            tr("prof.no_shared").to_owned()
        } else {
            fill(
                "prof.shared",
                &[
                    ("won", &won),
                    ("lost", &lost),
                    ("all", &ritsu_lang::count("prof.beatmaps_n", lines.len())),
                ],
            )
        };
        let label = Label::new(1.6 * u, SECONDARY);
        let at = pos2(rect.right() + 1.6 * u, rect.center().y);
        line(ui.painter(), at, area.right(), label, &text);
        let y = rect.bottom() + 1.2 * u;
        if lines.is_empty() {
            return y;
        }
        self.lines(ui, area, y, facts, board, List::Shared, lines)
    }

    #[allow(clippy::too_many_arguments)]
    fn lines(
        &mut self,
        ui: &Ui,
        area: Rect,
        y: f32,
        facts: &Facts<'_>,
        board: &Board,
        list: List,
        lines: Vec<Line<'_>>,
    ) -> f32 {
        let u = facts.u;
        if lines.is_empty() {
            return nothing(ui, area, y - 1.2 * u, u, tr("prof.no_board"));
        }
        let shown = self.count(list, 8).min(lines.len());
        let mut top = y;
        for (i, one) in lines[..shown].iter().enumerate() {
            let rect = area.with_min_y(top).with_max_y(top + ROW * u);
            top = rect.bottom() + GAP * u;
            if near(ui, rect) {
                self.board_line(
                    ui,
                    Id::new(list).with(("board", i)),
                    rect,
                    facts,
                    board,
                    one,
                );
            }
        }
        let bottom = top - GAP * u;
        if shown == lines.len() {
            return bottom;
        }
        let id = Id::new("profile-more").with(list);
        let left = lines.len() - shown;
        let (clicked, end) = more(ui, id, area, bottom, facts, tr("prof.more"), left);
        if clicked {
            self.more.insert(list, shown + 30);
        }
        end
    }

    fn board_line(
        &mut self,
        ui: &Ui,
        id: Id,
        rect: Rect,
        facts: &Facts<'_>,
        board: &Board,
        one: &Line<'_>,
    ) {
        let u = facts.u;
        let mine = one.player.id == board.players[board.active].id;
        let shape = Panel::new(facts.tone.surface).rounded(0.8 * u);
        let hit = press_with(ui, id, &shape, rect, Sense::click());
        let fill_ink = facts
            .tone
            .surface
            .lerp_to_gamma(facts.tone.raised, hit.hover);
        let p = ui.painter();
        Panel::new(fill_ink)
            .rounded(0.8 * u)
            .paint(p, Region::new(rect));
        let picture = rect.with_max_x(rect.left() + 8. * u);
        let cover = self.cover(ui.ctx(), facts, &one.score.map);
        art(p, picture, u, cover);
        let y = rect.center().y;
        crate::map_panel::grade_pill(p, pos2(picture.right() + 1.2 * u, y), u, grade(one.score));
        let label = Label::new(1.75 * u, one.ink).bold().tabular();
        let at = pos2(rect.right() - 1.8 * u, y);
        let right = label.at(p, at, Align2::RIGHT_CENTER, &one.value).left() - 1.4 * u;
        let x = picture.right() + 6. * u;
        let bold = Label::new(1.65 * u, TEXT).bold();
        line(p, pos2(x, y - 1. * u), right, bold, &one.title);
        let small = Label::new(1.45 * u, SECONDARY).tabular();
        line(p, pos2(x, y + 1.1 * u), right, small, &one.note);
        hit.ring(p, shape, rect, u);
        let own = one.score.index.filter(|_| mine);
        let file = one.score.native_file.as_ref().filter(|_| mine);
        let entries = &facts.report.entries;
        let entry = match (own, file) {
            (Some(play), _) => entries.iter().position(|e| e.play == play),
            (_, Some(file)) => entries
                .iter()
                .position(|e| e.map == one.score.map && e.replay.as_ref() == Some(file)),
            _ => None,
        };
        let text = if entry.is_some() {
            tr("prof.open_play")
        } else {
            tr("prof.show")
        };
        tip(ui, &hit, u, text);
        if hit.clicked {
            match (entry, self.info(facts, &one.score.map)) {
                (Some(entry), _) => self.open_play(facts, entry),
                (None, Some((row, _))) => self.push(Do::Show(row)),
                _ => self.push(Do::Say(tr("prof.not_here").into())),
            }
        }
        if hit.secondary
            && let Some(entry) = entry
        {
            self.ask(ui.ctx(), menus::Subject::Play(entry));
        }
    }
}

/// The same grade in gold letters with Hidden, as everywhere on the page.
fn grade(score: &Score) -> &'static str {
    let hidden = score.mods & ritsu_contracts::mods::HD != 0;
    match score.grade {
        "S" if hidden => "SH",
        "SS" if hidden => "SSH",
        plain => plain,
    }
}
fn mods(score: &Score) -> String {
    let label = score.mods_label.trim();
    if label.is_empty() {
        "NM".into()
    } else {
        label.into()
    }
}
