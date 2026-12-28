//! Where the profile stands in each skill, on one card.
use crate::{Client, song_select::modern::details::skill_name, theme::*};
use egui::{Align2, Area, Color32, Context, Id, Order, Pos2, Rect, Sense, Shape, Stroke, Ui};
use egui::{pos2, vec2};
use ritsu_contracts::{
    Action,
    profiles::{
        Book,
        ranks::estimate,
        skills::{Level, SkillCard, Style},
    },
    song_select::Skill,
};
use ritsu_framework::ui::{Grid, Label, Panel, Region, drawing, escape, kit, motion, press_with};
use ritsu_lang::{count, fill, tr};

/// In units.
const WIDE: f32 = 104.;
const TALL: f32 = 60.;
const PAD: f32 = 3.;

impl Client {
    /// Opens the card, or shows what was read since.
    pub fn show_skills(&mut self, card: SkillCard) {
        self.skills = Some(card);
    }
    pub fn skills_open(&self) -> bool {
        self.skills.is_some()
    }
    pub fn close_skills(&mut self) {
        self.skills = None;
    }
    pub(super) fn skill_window(&mut self, ctx: &Context) -> Action {
        let Some(card) = &self.skills else {
            return Action::None;
        };
        let local = &self.settings.host.local;
        let sheet = Sheet {
            card,
            book: &local.book,
            who: local.profile_name(),
        };
        match sheet.show(ctx) {
            Asked::None => {}
            Asked::Close => self.skills = None,
            // The card is still there behind it.
            Asked::Play(play) => return self.open_score(play),
        }
        Action::None
    }
}

enum Asked {
    None,
    Close,
    Play(usize),
}

struct Sheet<'a> {
    card: &'a SkillCard,
    book: &'a Book,
    who: &'a str,
}

fn ink(skill: Skill) -> Color32 {
    match skill {
        Skill::Aim => PINK,
        Skill::Speed => CYAN,
        Skill::Accuracy => LIME,
        _ => LILAC,
    }
}

/// "Expert · Speed".
fn title(card: &SkillCard) -> String {
    let rung = [
        tr("skills.rung.newcomer"),
        tr("skills.rung.beginner"),
        tr("skills.rung.regular"),
        tr("skills.rung.skilled"),
        tr("skills.rung.expert"),
        tr("skills.rung.elite"),
        tr("skills.rung.master"),
        tr("skills.rung.legend"),
    ][card.rung()];
    let style = match card.style() {
        None => return tr("skills.none").into(),
        Some(Style::Balanced) => tr("skills.balanced"),
        Some(Style::Best(skill)) => skill_name(skill),
    };
    format!("{rung} · {style}")
}

impl Sheet<'_> {
    fn show(&self, ctx: &Context) -> Asked {
        let screen = ctx.screen_rect();
        let u = Grid::new(screen).unit;
        let window = Rect::from_center_size(screen.center(), vec2(WIDE, TALL) * u);
        let come = motion::pop(ctx, Id::new("skill-come"), 0);
        let layer = egui::LayerId::new(Order::Foreground, Id::new("skill-card"));
        let mut start = None;
        let mut asked = Asked::None;
        Area::new(Id::new("skill-card"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                let behind = ui.allocate_rect(screen, Sense::click());
                ui.multiply_opacity(come.shown);
                let p = ui.painter();
                p.rect_filled(screen, 0., Color32::from_rgba_unmultiplied(11, 10, 18, 166));
                start = Some(motion::mark(ctx, layer));
                Panel::new(BACKGROUND)
                    .rounded(1.4 * u)
                    .shadow(vec2(0., u), 4. * u, Color32::from_black_alpha(170))
                    .paint(p, Region::new(window));
                let outside = |at: Pos2| !window.contains(at);
                if behind.clicked() && behind.interact_pointer_pos().is_some_and(outside) {
                    asked = Asked::Close;
                }
                let inner = window.shrink(PAD * u);
                if self.head(ui, inner.with_max_y(inner.top() + 7. * u), u) {
                    asked = Asked::Close;
                }
                let body = inner
                    .with_min_y(inner.top() + 9. * u)
                    .with_max_y(inner.bottom() - 11.6 * u);
                let left = body.with_max_x(body.left() + body.height());
                self.shape(ui, left, u);
                let right = body.with_min_x(left.right() + 3. * u);
                if let Some(play) = self.levels(ui, right, u) {
                    asked = Asked::Play(play);
                }
                let foot = inner.with_min_y(inner.bottom() - 10. * u);
                self.numbers(ui, foot, u);
            });
        if let Some(start) = start {
            motion::place(ctx, layer, start, come.zoom(0.7, window.center()));
        }
        if escape(ctx, Id::new("skill-card")) {
            asked = Asked::Close;
        }
        asked
    }

    fn head(&self, ui: &Ui, rect: Rect, u: f32) -> bool {
        let p = ui.painter();
        let at = pos2(rect.right() - 1.8 * u, rect.top() + 1.8 * u);
        let id = Id::new("skills-close");
        let cross = drawing::CROSS;
        let tip = tr("prof.close");
        let closed = crate::queue::icon(ui, id, at, u, cross, TEXT, tip).clicked;
        let right = at.x - 3. * u;
        let line = |y: f32, label: Label, text: &str| {
            let at = pos2(rect.left(), rect.top() + y * u);
            crate::queue::line(p, at, right, label, text);
        };
        line(0.9, Label::new(1.5 * u, SECONDARY), self.who);
        line(3.9, Label::new(3. * u, TEXT).bold(), &title(self.card));
        let card = self.card;
        let text = if card.reading() {
            let done = card.read + card.missing;
            fill("skills.reading", &[("n", &done), ("all", &card.of)])
        } else if card.missing > 0 {
            let missing = count("skills.missing", card.missing);
            format!("{} · {missing}", count("skills.from", card.read))
        } else {
            count("skills.from", card.read)
        };
        line(7.1, Label::new(1.5 * u, SECONDARY), &text);
        closed
    }

    /// The four levels, one on each axis.
    fn shape(&self, ui: &Ui, rect: Rect, u: f32) {
        let p = ui.painter();
        Panel::new(SURFACE)
            .rounded(1.2 * u)
            .paint(p, Region::new(rect));
        let center = rect.center();
        let radius = rect.height() * 0.5 - 4.6 * u;
        let axes = [vec2(0., -1.), vec2(1., 0.), vec2(0., 1.), vec2(-1., 0.)];
        let thin = Stroke::new((0.12 * u).max(1.), Color32::from_white_alpha(28));
        for part in [0.25, 0.5, 0.75, 1.] {
            let points = axes.map(|axis| center + axis * radius * part);
            p.add(Shape::closed_line(points.into(), thin));
        }
        for axis in axes {
            p.line_segment([center, center + axis * radius], thin);
        }
        let levels = &self.card.levels;
        if levels.len() < axes.len() {
            return;
        }
        let points: Vec<_> = levels
            .iter()
            .zip(axes)
            .map(|(l, axis)| center + axis * radius * (l.level as f32 / 100.).max(0.02))
            .collect();
        let edge = Stroke::new(0.3 * u, PINK);
        let within = PINK.gamma_multiply(0.28);
        p.add(Shape::convex_polygon(points.clone(), within, edge));
        for ((level, axis), point) in levels.iter().zip(axes).zip(points) {
            p.circle_filled(point, 0.65 * u, ink(level.skill));
            let name = Label::new(1.5 * u, ink(level.skill)).bold();
            let text = skill_name(level.skill);
            // Beside the top and the bottom, over the ends of the sides.
            let (at, align) = match (axis.x, axis.y) {
                (_, y) if y != 0. => {
                    let at = center + axis * (radius + 2.2 * u);
                    (at, Align2::CENTER_CENTER)
                }
                (x, _) if x > 0. => {
                    let at = pos2(rect.right() - 1.2 * u, center.y - 2. * u);
                    (at, Align2::RIGHT_CENTER)
                }
                _ => {
                    let at = pos2(rect.left() + 1.2 * u, center.y - 2. * u);
                    (at, Align2::LEFT_CENTER)
                }
            };
            name.at(p, at, align, text);
        }
        let text = format!("{:.0}", self.card.level);
        for (down, ink) in [(0.25 * u, Color32::from_black_alpha(150)), (0., TEXT)] {
            let whole = Label::new(4.2 * u, ink).bold().tabular();
            whole.at(p, center + vec2(0., down), Align2::CENTER_CENTER, &text);
        }
    }

    /// Each skill with its level and its best play. Returns the play to open.
    fn levels(&self, ui: &Ui, rect: Rect, u: f32) -> Option<usize> {
        let p = ui.painter();
        let mut asked = None;
        if self.card.levels.is_empty() {
            let label = Label::new(1.7 * u, SECONDARY);
            let text = if self.card.reading() {
                tr("skills.wait")
            } else {
                tr("skills.empty")
            };
            let mut y = rect.top() + 1.4 * u;
            for text in label.lines(ui.ctx(), text, rect.width()) {
                label.at(p, pos2(rect.left(), y), Align2::LEFT_CENTER, &text);
                y += 2.4 * u;
            }
            return None;
        }
        let gap = u;
        let tall = (rect.height() - 3. * gap) / 4.;
        for (i, level) in self.card.levels.iter().enumerate() {
            let min = pos2(rect.left(), rect.top() + i as f32 * (tall + gap));
            let row = Rect::from_min_size(min, vec2(rect.width(), tall));
            if self.level(ui, row, u, level) {
                asked = Some(level.best);
            }
        }
        asked
    }

    fn level(&self, ui: &Ui, row: Rect, u: f32, level: &Level) -> bool {
        let p = ui.painter();
        let shape = Panel::new(SURFACE).rounded(u);
        let id = Id::new("skill-level").with(level.skill as u8);
        let hit = press_with(ui, id, &shape, row, Sense::click());
        Panel::new(SURFACE.lerp_to_gamma(CONTROL, hit.hover))
            .rounded(u)
            .paint(p, Region::new(row));
        hit.ring(p, shape, row, u);
        let ink = ink(level.skill);
        let (left, right) = (row.left() + 1.6 * u, row.right() - 1.6 * u);
        let y = row.top() + 0.24 * row.height();
        let bold = Label::new(1.75 * u, TEXT).bold();
        bold.at(
            p,
            pos2(left, y),
            Align2::LEFT_CENTER,
            skill_name(level.skill),
        );
        let large = Label::new(2.2 * u, ink).bold().tabular();
        let text = format!("{:.0}", level.level);
        large.at(p, pos2(right, y), Align2::RIGHT_CENTER, &text);

        let y = row.top() + 0.5 * row.height();
        let bar = Rect::from_min_max(pos2(left, y - 0.45 * u), pos2(right, y + 0.45 * u));
        Panel::new(Color32::from_white_alpha(24))
            .rounded(0.45 * u)
            .paint(p, Region::new(bar));
        let part = (level.level as f32 / 100.).clamp(0.02, 1.);
        Panel::new(ink).rounded(0.45 * u).paint(
            p,
            Region::new(bar.with_max_x(bar.left() + bar.width() * part)),
        );

        let y = row.top() + 0.76 * row.height();
        let small = Label::new(1.4 * u, SECONDARY).tabular();
        let text = fill("skills.mean", &[("pp", &format!("{:.0}", level.pp))]);
        let end = small
            .at(p, pos2(right, y), Align2::RIGHT_CENTER, &text)
            .left();
        if let Some(play) = self.book.plays.get(level.best) {
            let text = fill("skills.best", &[("title", &play.title)]);
            crate::queue::line(p, pos2(left, y), end - u, small, &text);
        }
        kit::tip(ui, &hit, u, tr("skills.open"));
        hit.clicked
    }

    fn numbers(&self, ui: &Ui, rect: Rect, u: f32) {
        let p = ui.painter();
        let summary = self.book.summary();
        let card = self.card;
        let thousands = |n: u64| crate::song_select::stats::thousands(n);
        let none = || "—".to_owned();
        let known = |on: bool, text: String| if on { text } else { none() };
        let read = card.read > 0;
        let rank = estimate("osu", summary.pp);
        let seconds = card.seconds.round() as u64;
        let all = [
            (
                tr("skills.total"),
                thousands(summary.pp.round() as u64) + " pp",
            ),
            (
                tr("skills.rank"),
                rank.map_or_else(none, |n| format!("#{}", thousands(n.into()))),
            ),
            (tr("results.accuracy"), format!("{:.2}%", summary.accuracy)),
            (
                tr("skills.stars"),
                known(read, format!("{:.2}★", card.stars)),
            ),
            ("BPM", known(read, format!("{:.0}", card.bpm))),
            (
                tr("select.length"),
                known(read, format!("{}:{:02}", seconds / 60, seconds % 60)),
            ),
        ];
        let step = rect.width() / all.len() as f32;
        let name = Label::new(1.4 * u, SECONDARY);
        let value = Label::new(2.1 * u, TEXT).bold().tabular();
        for (i, (title, text)) in all.iter().enumerate() {
            let x = rect.left() + i as f32 * step;
            let cell = |y: f32, tall: f32| {
                let min = pos2(x, rect.top() + y * u);
                Region::new(Rect::from_min_size(min, vec2(step - u, tall * u)))
            };
            name.paint(p, cell(0., 2.4), Align2::LEFT_CENTER, title);
            value.paint(p, cell(2.4, 2.8), Align2::LEFT_CENTER, text);
        }
        let mut text = tr("skills.estimate").to_owned();
        if let Some(weakest) = card.weakest().filter(|_| !card.reading()) {
            let name = skill_name(weakest.skill);
            text = format!("{} {text}", fill("skills.work_on", &[("skill", &name)]));
        }
        let at = pos2(rect.left(), rect.top() + 8. * u);
        crate::queue::line(p, at, rect.right(), name, &text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_contracts::profiles::{Play, skills::Worth};
    use ritsu_framework::ui::painted;

    #[test]
    fn the_card_fits_in_every_language() {
        let play = Play {
            title: "A title that goes on and on, much longer than the line it is on".into(),
            pp: Some(812.),
            accuracy: 98.76,
            ..Default::default()
        };
        let book = Book {
            plays: vec![play],
            ..Default::default()
        };
        let worth = Worth {
            pp: 812.,
            parts: [420., 180., 130., 210.],
            stars: 7.42,
            bpm: 212.,
            seconds: 184.,
            ..Default::default()
        };
        let cards = [
            SkillCard::new(&[worth; 100], 0, 100),
            SkillCard::new(&[worth; 12], 3, 100),
            SkillCard::new(&[], 0, 100),
        ];
        for (code, _) in ritsu_lang::all() {
            for card in &cards {
                let ctx = Context::default();
                let screen = Rect::from_min_size(Pos2::ZERO, vec2(1920., 1080.));
                let sheet = Sheet {
                    card,
                    book: &book,
                    who: "Somebody",
                };
                ritsu_lang::with(code, || {
                    for _ in 0..2 {
                        painted(&ctx);
                        let input = egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        };
                        let _ = ctx.run(input, |ctx| {
                            sheet.show(ctx);
                        });
                    }
                });
                let texts = painted(&ctx);
                assert!(texts.len() > 12);
                for (i, a) in texts.iter().enumerate() {
                    // Only the titles of beatmaps are cut.
                    assert!(!a.cut || a.text.contains("title"), "{code} {}", a.text);
                    for b in &texts[i + 1..] {
                        let shared = a.rect.shrink(1.5).intersect(b.rect.shrink(1.5));
                        let same = a.text == b.text;
                        assert!(
                            same || !shared.is_positive(),
                            "{code} {} {}",
                            a.text,
                            b.text
                        );
                    }
                }
            }
        }
    }
}
