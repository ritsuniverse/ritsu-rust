//! A play, a change, a goal or a beatmap, each on its line.
use super::{blocks::*, *};
use egui::Align2;
use ritsu_contracts::profiles::{
    mastery,
    report::{Event, GRADES, Goal, News},
};
use ritsu_framework::ui::Press;

/// Heights in units.
pub(super) const DETAILED: f32 = 6.2;
pub(super) const COMPACT: f32 = 3.8;
pub(super) const EVENT: f32 = 4.8;
pub(super) const BEATMAP: f32 = 5.4;
pub(super) const GAP: f32 = 0.4;

/// Colour of the pp.
const PP: Color32 = LILAC;

impl Page {
    /// Title and difficulty of a play, from the library when it has it.
    fn title(&self, facts: &Facts<'_>, entry: &Entry) -> (String, String, String) {
        match self.info(facts, &entry.map) {
            Some((_, map)) => (map.title.clone(), map.artist.clone(), map.version.clone()),
            None => (entry.title.clone(), String::new(), String::new()),
        }
    }
    /// "Title [Difficulty]"
    pub(super) fn named(&self, facts: &Facts<'_>, entry: &Entry) -> String {
        let (title, _, version) = self.title(facts, entry);
        if version.is_empty() {
            title
        } else {
            format!("{title} [{version}]")
        }
    }

    /// A line of a list of plays. `place` is the one among the best.
    pub(super) fn score(
        &mut self,
        ui: &Ui,
        id: Id,
        rect: Rect,
        facts: &Facts<'_>,
        index: usize,
        place: Option<usize>,
    ) {
        let u = facts.u;
        let entry = &facts.report.entries[index];
        let hit = row(ui, id, rect, facts);
        let compact = rect.height() < 5. * u;
        let mut p = ui.painter().clone();
        if entry.pp.is_none() && !entry.failed {
            p.multiply_opacity(0.6);
        }
        let y = rect.center().y;
        let mut x = rect.left();
        if let Some(place) = place {
            let label = Label::new(1.65 * u, SECONDARY).bold().tabular();
            let at = pos2(x + 3.6 * u, y);
            label.at(&p, at, Align2::RIGHT_CENTER, &place.to_string());
            x += 5. * u;
        } else if compact {
            x += 1.4 * u;
        }
        if !compact {
            let art_rect = Rect::from_min_size(pos2(x, rect.top()), vec2(9. * u, rect.height()));
            let cover = self.cover(ui.ctx(), facts, &entry.map);
            art(ui.painter(), art_rect, u, cover);
            x = art_rect.right() + 1.4 * u;
        }
        crate::map_panel::grade_pill(&p, pos2(x, y), u, GRADES[entry.place()]);
        x += 5. * u;
        let mut right = rect.right() - 1.7 * u;
        let slim = rect.width() < 90. * u;
        // The pp, then the accuracy, then the mods, from the right.
        let pp = entry
            .pp
            .map_or("-".to_owned(), |pp| format!("{}pp", words::whole(pp)));
        let strong = Label::new(if compact { 1.75 } else { 1.9 } * u, PP).bold();
        let small = Label::new(1.45 * u, SECONDARY);
        if compact {
            strong.at(&p, pos2(right, y), Align2::RIGHT_CENTER, &pp);
            right -= 8.2 * u;
            let when = words::since(entry.day, facts.report.today);
            if !slim {
                small.at(&p, pos2(right, y), Align2::RIGHT_CENTER, &when);
                right -= 12. * u;
            }
            let label = Label::new(1.65 * u, TEXT).bold().tabular();
            let text = words::percent(entry.accuracy);
            label.at(&p, pos2(right, y), Align2::RIGHT_CENTER, &text);
            right -= 8.6 * u;
        } else {
            let note = match (place, entry.pp, entry.reason) {
                (Some(place), Some(pp), _) if !slim => {
                    let share = Report::share(place - 1);
                    let percent = (share * 100.).round();
                    fill(
                        "prof.counts",
                        &[("percent", &percent), ("pp", &words::whole(pp * share))],
                    )
                }
                (_, None, Some(_)) if !entry.failed => tr("prof.no_pp").into(),
                _ => String::new(),
            };
            let (up, down) = if note.is_empty() {
                (0., 0.)
            } else {
                (-1.05 * u, 1.15 * u)
            };
            strong.at(&p, pos2(right, y + up), Align2::RIGHT_CENTER, &pp);
            small.at(&p, pos2(right, y + down), Align2::RIGHT_CENTER, &note);
            right -= if slim { 9. } else { 16.4 } * u;
            let label = Label::new(1.65 * u, TEXT).bold().tabular();
            let text = words::percent(entry.accuracy);
            label.at(&p, pos2(right, y - 1.05 * u), Align2::RIGHT_CENTER, &text);
            let text = if entry.failed {
                tr("prof.failed").to_owned()
            } else if entry.misses > 0 {
                ritsu_lang::count("prof.misses", entry.misses as usize)
            } else {
                tr("prof.full_combo").to_owned()
            };
            small.at(&p, pos2(right, y + 1.15 * u), Align2::RIGHT_CENTER, &text);
            right -= 11. * u;
        }
        let codes: Vec<_> = entry.mods.iter().filter(|c| *c != "NM").cloned().collect();
        let room = (right - x) * 0.45;
        let chips = crate::chips::Chips::new(ui.ctx(), u, &codes, room, 6);
        let left = right - chips.width(ui.ctx());
        chips.paint(&p, left, y);
        if !codes.is_empty() {
            right = left - 1.4 * u;
        }
        let (title, artist, version) = self.title(facts, entry);
        let label = Label::new(1.65 * u, TEXT).bold();
        let gap = 0.7 * u;
        if compact {
            let all = [(label, title.as_str()), (small, version.as_str())];
            super::blocks::words(&p, pos2(x, y), right, gap, &all);
        } else {
            let by = if artist.is_empty() {
                String::new()
            } else {
                fill("prof.by", &[("artist", &artist)])
            };
            let at = pos2(x, y - 1.05 * u);
            super::blocks::words(&p, at, right, gap, &[(label, &title), (small, &by)]);
            let y = y + 1.15 * u;
            let stars = self.info(facts, &entry.map).and_then(|(_, map)| stars(map));
            if let Some(stars) = stars {
                x = star(&p, pos2(x, y), u, stars) + 0.8 * u;
            }
            let when = words::since(entry.day, facts.report.today);
            let text = if version.is_empty() {
                when
            } else {
                format!("{version} · {when}")
            };
            line(&p, pos2(x, y), right, small, &text);
        }
        self.play_hit(ui, &hit, rect, facts, index);
    }

    /// The gestures on a play, wherever it is listed.
    fn play_hit(&mut self, ui: &Ui, hit: &Press, rect: Rect, facts: &Facts<'_>, index: usize) {
        let u = facts.u;
        let entry = &facts.report.entries[index];
        hit.ring(ui.painter(), Panel::new(SURFACE).rounded(0.8 * u), rect, u);
        let combo = fill("prof.combo", &[("n", &words::whole(entry.combo.into()))]);
        let mut said = combo;
        if let Some([a, b, c, miss]) = entry.hits {
            said = format!("{said} · {a} / {b} / {c} / {miss}");
        }
        if let Some(reason) = entry.reason {
            said = format!("{said}\n{}", words::reason(reason));
        }
        tip(ui, hit, u, &said);
        if hit.clicked {
            self.open_play(facts, index);
        }
        if hit.secondary {
            self.ask(ui.ctx(), menus::Subject::Play(index));
        }
    }
    /// Its results, or its beatmap when it failed.
    pub(super) fn open_play(&mut self, facts: &Facts<'_>, index: usize) {
        let entry = &facts.report.entries[index];
        if !entry.failed {
            self.push(Do::Open(entry.play));
        } else if let Some((row, _)) = self.info(facts, &entry.map) {
            self.push(Do::Say(tr("prof.failed_open").into()));
            self.push(Do::Show(row));
        } else {
            self.push(Do::Say(tr("prof.not_here").into()));
        }
    }

    pub(super) fn event(&mut self, ui: &Ui, id: Id, rect: Rect, facts: &Facts<'_>, event: &Event) {
        let u = facts.u;
        let report = facts.report;
        let entry = &report.entries[event.entry];
        let hit = row(ui, id, rect, facts);
        let p = ui.painter();
        let y = rect.center().y;
        let icon = pos2(rect.left() + 4.8 * u, y);
        match event.news {
            News::Mastery { key, tier } => {
                self.badges
                    .paint(p, icon, 4.6 * u, key, mastery::STEPS[tier]);
            }
            News::Milestone(_) => drawing::TROPHY.paint(p, icon, 2.4 * u, GOLD, 0.),
            _ => {
                let at = pos2(icon.x - 1.8 * u, y);
                crate::map_panel::grade_pill(p, at, u, GRADES[entry.place()]);
            }
        }
        let small = Label::new(1.5 * u, SECONDARY);
        let when = words::since(event.day, report.today);
        let mut right = rect.right() - 1.6 * u;
        right = small
            .at(p, pos2(right, y), Align2::RIGHT_CENTER, &when)
            .left()
            - 1.4 * u;
        match event.news {
            News::Top { gain, .. } => {
                let text = format!("+{}pp", words::whole(gain.max(1.)));
                let label = Label::new(1.65 * u, LIME).bold();
                right = label
                    .at(p, pos2(right, y), Align2::RIGHT_CENTER, &text)
                    .left();
            }
            News::Hardest(stars) => {
                let width = star_width(ui.ctx(), u, stars);
                star(p, pos2(right - width, y), u, stars);
                right -= width;
            }
            _ => {}
        }
        let (title, text) = words::news(entry, facts, self, event.news);
        let bold = Label::new(1.65 * u, TEXT).bold();
        let at = pos2(rect.left() + 9. * u, y);
        words(
            p,
            at,
            right - 1.4 * u,
            0.7 * u,
            &[(bold, &title), (small, &text)],
        );
        let place = report.events.iter().position(|e| e == event);
        if place.is_some() && place == self.picked {
            Panel::new(SURFACE)
                .rounded(0.8 * u)
                .ring(0.2 * u, GOLD)
                .paint(p, Region::new(rect));
        }
        hit.ring(p, Panel::new(SURFACE).rounded(0.8 * u), rect, u);
        if hit.clicked {
            match event.news {
                News::Mastery { .. } => self.go(Tab::Of(Section::Mastery)),
                _ => self.open_play(facts, event.entry),
            }
        }
        if hit.secondary && !matches!(event.news, News::Mastery { .. }) {
            self.ask(ui.ctx(), menus::Subject::Play(event.entry));
        }
    }

    pub(super) fn goal(&mut self, ui: &Ui, id: Id, rect: Rect, facts: &Facts<'_>, goal: Goal) {
        let u = facts.u;
        let report = facts.report;
        let hit = row(ui, id, rect, facts);
        let p = ui.painter();
        let y = rect.center().y;
        let icon = pos2(rect.left() + 4.8 * u, y);
        let (title, text, value) = match goal {
            Goal::Combo { entry, gain } => {
                let play = &report.entries[entry];
                let at = pos2(icon.x - 1.8 * u, y);
                crate::map_panel::grade_pill(p, at, u, GRADES[play.place()]);
                let misses = ritsu_lang::count("prof.goal_misses", play.misses as usize);
                (
                    tr("prof.full_combo").to_owned(),
                    format!("{} · {misses}", self.named(facts, play)),
                    format!("+{}pp", words::whole(gain)),
                )
            }
            Goal::Badge { key, plays, tier } => {
                self.badges.paint(p, icon, 4.6 * u, key, plays);
                let step = mastery::STEPS[tier];
                (
                    words::badge(key, tier),
                    ritsu_lang::count("prof.goal_plays", (step - plays) as usize),
                    format!("{plays} / {}", words::thousands(step.into())),
                )
            }
            Goal::Total { pp, rank } => {
                drawing::TROPHY.paint(p, icon, 2.4 * u, GOLD, 0.);
                let left = words::whole((f64::from(pp) - report.pp).max(1.));
                (
                    format!("{}pp", words::thousands(pp.into())),
                    rank.map_or_else(String::new, |rank| {
                        let rank = words::thousands(rank.into());
                        fill("prof.goal_rank", &[("rank", &rank)])
                    }),
                    fill("prof.goal_left", &[("n", &left)]),
                )
            }
        };
        let label = Label::new(1.65 * u, LIME).bold();
        let right = pos2(rect.right() - 1.6 * u, y);
        let right = label.at(p, right, Align2::RIGHT_CENTER, &value).left() - 1.4 * u;
        let bold = Label::new(1.65 * u, TEXT).bold();
        let small = Label::new(1.5 * u, SECONDARY);
        let at = pos2(rect.left() + 9. * u, y);
        words(p, at, right, 0.7 * u, &[(bold, &title), (small, &text)]);
        hit.ring(p, Panel::new(SURFACE).rounded(0.8 * u), rect, u);
        if hit.clicked {
            match goal {
                Goal::Combo { entry, .. } => match self.info(facts, &report.entries[entry].map) {
                    Some((row, _)) => self.push(Do::Show(row)),
                    None => self.push(Do::Say(tr("prof.not_here").into())),
                },
                Goal::Badge { .. } => self.go(Tab::Of(Section::Mastery)),
                Goal::Total { .. } => self.go(Tab::Of(Section::Scores)),
            }
        }
    }

    /// A beatmap and a number, for the most played ones.
    pub(super) fn beatmap(
        &mut self,
        ui: &Ui,
        id: Id,
        rect: Rect,
        facts: &Facts<'_>,
        index: usize,
        plays: usize,
    ) {
        let u = facts.u;
        let entry = &facts.report.entries[index];
        let hit = row(ui, id, rect, facts);
        let p = ui.painter();
        let picture = rect.with_max_x(rect.left() + 8. * u);
        let cover = self.cover(ui.ctx(), facts, &entry.map);
        art(p, picture, u, cover);
        let y = rect.center().y;
        let label = Label::new(2. * u, TEXT).bold().tabular();
        let at = pos2(rect.right() - 1.8 * u, y);
        let text = words::whole(plays as f64);
        let right = label.at(p, at, Align2::RIGHT_CENTER, &text).left() - 1.4 * u;
        let x = picture.right() + 1.4 * u;
        let (title, _, version) = self.title(facts, entry);
        let info = self.info(facts, &entry.map);
        let mapper = info.map_or_else(String::new, |(_, map)| {
            fill("select.mapped", &[("name", &map.creator)])
        });
        let bold = Label::new(1.65 * u, TEXT).bold();
        let small = Label::new(1.45 * u, SECONDARY);
        if version.is_empty() {
            line(p, pos2(x, y), right, bold, &title);
        } else {
            line(p, pos2(x, y - 1. * u), right, bold, &title);
            let text = format!("{version} · {mapper}");
            line(p, pos2(x, y + 1.1 * u), right, small, &text);
        }
        hit.ring(p, Panel::new(SURFACE).rounded(0.8 * u), rect, u);
        tip(ui, &hit, u, tr("prof.show"));
        if hit.clicked {
            match info {
                Some((row, _)) => self.push(Do::Show(row)),
                None => self.push(Do::Say(tr("prof.not_here").into())),
            }
        }
    }
}

fn stars(map: &MapInfo) -> Option<f64> {
    map.difficulty.as_ref().map(|d| d.stars).filter(|s| *s > 0.)
}
fn star_width(ctx: &Context, u: f32, stars: f64) -> f32 {
    crate::map_panel::pill_width(ctx, u, &format!("★ {stars:.2}"), 1.3)
}
/// From the middle of its left side. Returns its right side.
fn star(p: &egui::Painter, at: Pos2, u: f32, stars: f64) -> f32 {
    let fill = crate::carousel::star_color(stars);
    let ink = lazer::star_ink(stars);
    crate::map_panel::pill(p, at, u, &format!("★ {stars:.2}"), 1.3, fill, ink)
}
