//! Pause, failure and return to the play. GameplayMenuOverlay, FailOverlay and
//! OsuResumeOverlay, adapted from osu! / Ritsu.
//! Copyright (c) ppy Pty Ltd <contact@ppy.sh>. MIT licence.
use crate::{
    Client,
    gameplay::extras::{Back, UP, progress_graph, signed},
    quick::{Offset, Quick},
    song_select::modern::{
        draw::{SOFT, white},
        stats,
    },
};
use egui::{
    Align2, Color32, Context, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, UiBuilder, Vec2,
    pos2, vec2,
};
use ritsu_contracts::{
    Action, Settings, View,
    run::{Cause, Live, Pace, Resume, Run},
};
use ritsu_framework::ui::{
    Grid, Label, Panel, Region,
    colors::*,
    kit::{Button, Kind},
    motion, press_with,
};
use ritsu_lang::tr;

/// Earlier attempts shown over the graph.
const PAST: usize = 8;
const RED_TEXT: Color32 = Color32::from_rgb(255, 125, 140);
const TRY: Color32 = Color32::from_rgb(203, 184, 255);

#[derive(Clone, Copy, PartialEq, Debug)]
enum Choice {
    Continue,
    Retry,
    Quit,
    Settings,
}

fn options(failed: bool, over: bool) -> &'static [Choice] {
    use Choice::*;
    if over {
        &[Quit, Settings]
    } else if failed {
        &[Retry, Quit, Settings]
    } else {
        &[Continue, Retry, Quit, Settings]
    }
}

#[derive(Clone, Default)]
struct Menu {
    pass: u64,
    selected: Option<usize>,
    armed: Option<(Choice, f64)>,
}

impl Menu {
    fn confirm(&mut self, choice: Choice, elapsed: f64, now: f64) -> bool {
        if elapsed < 60000.
            || !matches!(choice, Choice::Retry | Choice::Quit)
            || self
                .armed
                .is_some_and(|(previous, until)| previous == choice && now < until)
        {
            self.armed = None;
            true
        } else {
            self.armed = Some((choice, now + 5.));
            false
        }
    }
    fn navigate(&mut self, count: usize, forward: bool) {
        self.selected = Some(if forward {
            self.selected.map_or(0, |i| (i + 1) % count)
        } else {
            (self.selected.unwrap_or(0) + count - 1) % count
        });
    }
}

/// Where the play is among its objects, in per cent.
fn progress(now: f64, start: f64, end: f64) -> u32 {
    if end <= start {
        return 0;
    }
    ((now - start) * 100. / (end - start)).clamp(0., 100.) as u32
}

/// A name, its value and a precision.
struct Fact {
    name: &'static str,
    value: String,
    note: String,
    ink: Color32,
}
impl Fact {
    fn new(name: &'static str, value: impl Into<String>) -> Self {
        Self {
            name,
            value: value.into(),
            note: String::new(),
            ink: TEXT,
        }
    }
    fn note(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }
    fn ink(mut self, ink: Color32) -> Self {
        self.ink = ink;
        self
    }
}

/// What the menu says under its buttons.
struct Report<'a> {
    reason: Option<&'static str>,
    facts: Vec<Fact>,
    /// The beatmap, where this attempt and the earlier ones stopped, and misses.
    graph: Option<Track<'a>>,
    /// The inputs of the attempt can be kept.
    save: bool,
    /// The profile ends with this play.
    over: bool,
}
struct Track<'a> {
    insight: &'a ritsu_contracts::song_select::Insight,
    seconds: f64,
    at: f32,
    past: Vec<f32>,
    misses: Vec<f32>,
}

fn report<'a>(view: &View<'_>, run: &'a Run, live: Live) -> Report<'a> {
    let map = view.maps.get(view.selected);
    let end = map.map_or(0., |map| map.duration_ms).max(1.);
    let part = |ms: f64| (ms / end).clamp(0., 1.) as f32;
    let at = part(view.time_ms);
    let whole = |part: f32| format!("{:.0}%", (part * 100.).floor());
    let rate = view.config.rate();
    let time = stats::time(view.time_ms.max(0.) / rate);
    let accuracy = stats::percent(view.stats.accuracy().into());
    let accuracy = Fact::new(tr("select.accuracy"), accuracy);
    let retries = Fact::new(tr("pause.retries"), run.past.len().to_string());
    let look = view.settings.play;
    let facts = if view.failed {
        let furthest = run.furthest();
        let far = if at >= furthest {
            Fact::new(tr("pause.furthest"), tr("pause.this")).ink(UP)
        } else {
            Fact::new(tr("pause.furthest"), whole(furthest))
        };
        vec![
            Fact::new(tr("pause.failed_at"), whole(at))
                .note(time)
                .ink(RED_TEXT),
            accuracy,
            Fact::new(tr("play.misses"), view.stats.misses.to_string()),
            Fact::new(tr("pause.combo"), format!("{}x", view.stats.max_combo)),
            retries,
            far,
        ]
    } else {
        let mut facts = vec![
            retries,
            Fact::new(tr("pause.progress"), whole(at)).note(time),
            accuracy,
        ];
        if !view.replay {
            let lost = 100. * (1. - look.kept(run.pauses));
            let pauses = Fact::new(tr("pause.pauses"), run.pauses.to_string());
            facts.push(if lost > 0. {
                pauses.note(format!("−{} pp", short(lost)))
            } else {
                pauses
            });
        }
        if let Some(ahead) = live.ahead.filter(|_| look.pace != Pace::Never) {
            let (text, ink) = signed(ahead);
            facts.push(Fact::new(tr("play.pace"), text).ink(ink));
        }
        facts
    };
    let insight = run.song.insight.as_deref();
    let graph = insight.filter(|_| look.pause_details).map(|insight| {
        let past = run.past.iter().rev().take(PAST).map(|p| p.at);
        let misses = run.marks.iter().filter(|m| m.grade == 0);
        Track {
            insight,
            seconds: end / 1000. / rate,
            at,
            past: past.filter(|_| view.failed).collect(),
            misses: misses.filter(|_| view.failed).map(|m| part(m.ms)).collect(),
        }
    });
    Report {
        over: view.failed && run.over,
        reason: view.failed.then(|| match run.cause {
            _ if run.over => tr("prof.over"),
            Cause::Health => tr("pause.health"),
            Cause::Miss => tr("pause.miss"),
            Cause::Perfect => tr("pause.perfect"),
            Cause::Rule => tr("pause.rule"),
        }),
        facts,
        graph,
        save: view.failed && !view.replay,
    }
}

/// 7%, 13.5%
fn short(percent: f64) -> String {
    let text = format!("{percent:.1}");
    format!("{}%", text.trim_end_matches(".0"))
}

impl Client {
    /// Desktop handles the bound pause and retry keys, even before the menu is
    /// visible. True opens the settings.
    pub(super) fn pause_screen(
        &mut self,
        ctx: &Context,
        view: &View<'_>,
        action: &mut Action,
    ) -> bool {
        let end = view.maps.get(view.selected).map_or(0., |m| m.duration_ms);
        let run = self.run.clone();
        let mut report = report(view, &run, self.live);
        if !view.settings.play.pause_details {
            let percent = progress(view.time_ms, view.first_hit_ms, end);
            report.facts.retain(|f| f.name == tr("select.accuracy"));
            let retries = Fact::new(tr("pause.retries"), self.run.past.len().to_string());
            report.facts.insert(0, retries);
            let done = Fact::new(tr("pause.progress"), format!("{percent}%"));
            report.facts.insert(1, done);
        }
        let elapsed = if view.replay {
            0.
        } else {
            view.time_ms - view.first_hit_ms
        };
        let side = (!view.failed && !view.replay && !self.settings_open()).then_some(self);
        menu(
            ctx,
            view.settings,
            view.failed,
            elapsed,
            report,
            side,
            action,
        )
    }

    /// Before the play goes on, at the place of the cursor. True once the
    /// player is ready.
    pub fn resume(
        &mut self,
        ctx: &Context,
        settings: &Settings,
        back: [f32; 2],
        cursor: [f32; 2],
        elapsed: f32,
    ) -> bool {
        ctx.request_repaint();
        self.back = Some(Back { at: back, elapsed });
        if settings.play.resume == Resume::Countdown {
            return elapsed >= COUNTDOWN;
        }
        // The cursor of the game, which moves faster or slower than the pointer.
        let (at, radius, field) = target(ctx.screen_rect(), settings, back);
        let cursor = field.min + Vec2::from(cursor) * field.width() / 512.;
        cursor.distance(at) <= radius
            && ctx.input(|i| i.pointer.primary_pressed() || tapped(i, settings.keys))
    }
}

/// Middle and size of the place to click, inside the window, and the playfield.
fn target(screen: Rect, settings: &Settings, back: [f32; 2]) -> (Pos2, f32, Rect) {
    let u = Grid::new(screen).unit;
    let field = crate::game_field(screen, settings);
    let scale = field.width() / 512.;
    let at = field.min + Vec2::from(back) * scale;
    let edge = Vec2::splat(2. * u);
    let at = at.clamp(screen.min + edge, screen.max - edge);
    (
        at,
        (14. * scale * settings.cursor_scale).max(1.6 * u),
        field,
    )
}

impl Back {
    /// Under the cursor of the game.
    pub fn draw(self, p: &Painter, screen: Rect, settings: &Settings, cursor: [f32; 2]) {
        let u = Grid::new(screen).unit;
        if settings.play.resume == Resume::Countdown {
            return countdown(p, screen, u, self.elapsed);
        }
        let (at, radius, field) = target(screen, settings, self.at);
        let cursor = field.min + Vec2::from(cursor) * field.width() / 512.;
        let beat = if ritsu_framework::ui::motion::reduced(p.ctx()) {
            0.5
        } else {
            0.5 + 0.5 * (self.elapsed * 5.).sin()
        };
        let orange = Color32::from_rgb(255, 153, 51);
        let halo = radius * (1.25 + 0.3 * beat);
        p.circle_filled(at, halo, orange.gamma_multiply(0.28));
        let face = if cursor.distance(at) <= radius {
            orange.lerp_to_gamma(Color32::WHITE, 0.3)
        } else {
            orange
        };
        p.circle(at, radius, face, Stroke::new(0.3 * u, Color32::WHITE));
        let top = pos2(screen.center().x, screen.top() + 26. * u);
        let label = Label::new(2.6 * u, TEXT)
            .bold()
            .shadow(vec2(0., 0.2 * u), Color32::from_black_alpha(160));
        label.at(p, top, Align2::CENTER_CENTER, tr("pause.resume"));
    }
}

/// One of the keys of the play, given as in Windows: letters and digits only.
fn tapped(input: &egui::InputState, keys: [u16; 2]) -> bool {
    input.events.iter().any(|event| {
        let egui::Event::Key {
            key,
            pressed: true,
            repeat: false,
            ..
        } = event
        else {
            return false;
        };
        let name = key.name().as_bytes();
        name.len() == 1 && keys.contains(&name[0].into())
    })
}

const COUNTDOWN: f32 = 2.2;

/// Three, two, one, as in DelayedResumeOverlay.
fn countdown(p: &Painter, screen: Rect, u: f32, elapsed: f32) {
    let at = ((elapsed - 0.2) / (COUNTDOWN - 0.2)).max(0.);
    let left = 3 - (at * 3.) as i32;
    if at >= 1. {
        return;
    }
    let c = screen.center();
    p.circle_filled(c, 9. * u, BACKGROUND.gamma_multiply(0.7));
    let ring: Vec<Pos2> = (0..=(96. * at) as usize)
        .map(|i| {
            c + 8.
                * u
                * Vec2::angled(i as f32 / 96. * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2)
        })
        .collect();
    p.circle_stroke(c, 8. * u, Stroke::new(0.8 * u, white(30)));
    p.add(Shape::line(ring, Stroke::new(0.8 * u, PINK)));
    let label = Label::new(8. * u, TEXT).bold().tabular();
    label.at(p, c, Align2::CENTER_CENTER, &left.to_string());
}

/// For the modes that keep their own numbers: `info` is one line for each.
pub fn pause_menu(
    ctx: &Context,
    settings: &Settings,
    failed: bool,
    elapsed: f64,
    facts: &[(&'static str, String)],
    action: &mut Action,
) -> bool {
    let facts = facts.iter().map(|(name, value)| Fact::new(name, value));
    let report = Report {
        reason: None,
        facts: facts.collect(),
        graph: None,
        save: false,
        over: false,
    };
    menu(ctx, settings, failed, elapsed, report, None, action)
}

fn menu(
    ctx: &Context,
    settings: &Settings,
    failed: bool,
    elapsed: f64,
    report: Report<'_>,
    side: Option<&mut Client>,
    action: &mut Action,
) -> bool {
    let id = Id::new(("intermission", failed));
    let now = ctx.input(|i| i.time);
    let pass = ctx.cumulative_pass_nr();
    let mut state = ctx
        .data(|d| d.get_temp::<Menu>(id))
        .filter(|m| m.pass + 1 == pass)
        .unwrap_or_default();
    state.pass = pass;
    state.armed = state
        .armed
        .filter(|&(_, until)| settings.confirm_long_attempts && now < until);
    let mut picked = None;
    let screen = ctx.screen_rect();
    let u = Grid::new(screen).unit;
    let area = egui::Area::new(id)
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .constrain(false)
        .fade_in(false);
    area.show(ctx, |ui| {
        ui.set_clip_rect(screen);
        // Nothing under the menu reacts.
        ui.allocate_rect(screen, Sense::click_and_drag());
        let shown = motion::animate(ctx, id.with("shown"), 1., 0., 0.2, motion::out_quint);
        ui.multiply_opacity(shown);
        let veil = Color32::from_rgba_unmultiplied(11, 10, 18, if failed { 214 } else { 199 });
        ui.painter().rect_filled(screen, 0., veil);
        if let Some(client) = side {
            let right = screen.right_top();
            let place = Rect::from_min_max(
                right + vec2(-36.6, 2.3) * u,
                pos2(right.x - 2.3 * u, screen.bottom() - 2.3 * u),
            );
            client.pause_settings(ui, id, place, u, settings, action);
        }
        picked = column(
            ui, id, screen, u, failed, &report, &mut state, settings, action,
        );
    });
    let picked = picked
        .filter(|&choice| !settings.confirm_long_attempts || state.confirm(choice, elapsed, now));
    if state.armed.is_some() {
        ctx.request_repaint();
    }
    ctx.data_mut(|d| d.insert_temp(id, state));
    match picked {
        Some(Choice::Continue) => *action = Action::Resume,
        Some(Choice::Retry) => *action = Action::Retry,
        Some(Choice::Quit) => *action = Action::Back,
        Some(Choice::Settings) => return true,
        None => {}
    }
    false
}

/// Title, buttons and numbers, one under the other around the middle.
#[allow(clippy::too_many_arguments)]
fn column(
    ui: &mut Ui,
    id: Id,
    screen: Rect,
    u: f32,
    failed: bool,
    report: &Report<'_>,
    state: &mut Menu,
    settings: &Settings,
    action: &mut Action,
) -> Option<Choice> {
    let ctx = &ui.ctx().clone();
    let choices = options(failed, report.over);
    let buttons = choices.len() - 1;
    let graph = match &report.graph {
        Some(_) if failed => 14.4,
        Some(_) => 10.4,
        None => 0.,
    };
    let reason = if report.reason.is_some() { 4.9 } else { 0. };
    let height =
        8. + reason + 6.65 * buttons as f32 + 9.4 + graph + 4. + if report.save { 5.6 } else { 0. };
    let x = screen.center().x;
    let mut y = screen.center().y - 0.5 * height * u;

    let title = tr(if failed {
        "pause.failed"
    } else {
        "pause.paused"
    });
    let label = Label::new(5.6 * u, GOLD).weight(800);
    spaced(ui.painter(), pos2(x, y + 2. * u), label, title, 0.35 * u);
    y += 4.8 * u;
    if let Some(reason) = report.reason {
        let label = Label::new(1.8 * u, TEXT);
        label.at(
            ui.painter(),
            pos2(x, y + 2.2 * u),
            Align2::CENTER_CENTER,
            reason,
        );
        y += 4.9 * u;
    }
    y += 3. * u;

    let typing = ctx.memory(|m| m.focused()).is_some();
    let mut chosen = None;
    if !typing && ui.is_enabled() {
        use crate::shortcuts::Command::*;
        let (below, above, choose) = ctx.input(|i| {
            (
                Below.binding(settings).pressed(i),
                Above.binding(settings).pressed(i),
                Choose.binding(settings).pressed(i),
            )
        });
        if below || above {
            state.navigate(choices.len(), below);
        } else if choose {
            chosen = state.selected;
        }
    }
    if ctx.input(|i| i.pointer.delta() != Vec2::ZERO || i.pointer.any_pressed()) {
        state.selected = None;
    }
    let mut picked = chosen.map(|i| choices[i]);
    for (i, &choice) in choices[..buttons].iter().enumerate() {
        let (name, again, face) = match choice {
            Choice::Continue => ("pause.continue", "", Color32::from_rgb(111, 191, 58)),
            Choice::Retry => (
                "pause.again",
                "pause.retry",
                Color32::from_rgb(224, 160, 32),
            ),
            _ => (
                "pause.quit",
                "pause.quit_again",
                Color32::from_rgb(170, 27, 39),
            ),
        };
        let armed = state.armed.is_some_and(|(kept, _)| kept == choice);
        let rect = Rect::from_center_size(pos2(x, y + 3.2 * u), vec2(57.8, 6.4) * u);
        let shape = Panel::new(face).slanted();
        let hit = press_with(ui, id.with(name), &shape, rect, Sense::CLICK);
        let selected = state.selected == Some(i);
        let light = hit.hover.max(f32::from(selected));
        let wide = rect.expand2(vec2((3. * light - 0.8 * hit.held) * u, 0.));
        let shape = Panel::new(face.lerp_to_gamma(Color32::WHITE, 0.12 * light)).slanted();
        let shape = if selected {
            shape.ring(0.3 * u, TEXT)
        } else {
            shape
        };
        shape.paint(ui.painter(), Region::new(wide));
        let text = tr(if armed { again } else { name });
        let label = Label::new(2.2 * u, Color32::WHITE).bold();
        label.at(ui.painter(), rect.center(), Align2::CENTER_CENTER, text);
        if hit.clicked {
            picked = Some(choice);
        }
        y += 6.65 * u;
    }

    let p = &ui.painter().clone();
    facts(
        p,
        pos2(x, y + 3.1 * u),
        u,
        screen.width() - 4. * u,
        &report.facts,
    );
    y += 9.4 * u;
    if let Some(track) = &report.graph {
        let size = if failed {
            vec2(56.6, 7.3)
        } else {
            vec2(40.2, 6.4)
        };
        let top = if failed { y - 0.1 * u } else { y - 0.6 * u };
        let area = Rect::from_min_size(pos2(x - size.x * 0.5 * u, top), size * u);
        track.paint(p, area, u, failed);
        y += graph * u;
    }
    let settings_row = buttons;
    if report.save {
        // The attempt is not a score: only its replay can be kept.
        let rect = Rect::from_center_size(pos2(x, y + 1.6 * u), vec2(24., 4.6) * u);
        let save = Button::new(tr("pause.save"), Kind::Normal);
        let key = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F1));
        if save.show(ui, id.with("save"), rect, u).clicked || key && ui.is_enabled() {
            *action = Action::ExportReplay(None);
        }
        y += 5.6 * u;
    }
    let label = Label::new(1.6 * u, LILAC);
    let name = tr("pause.settings");
    let size = label.measure(ctx, name);
    let rect = Rect::from_center_size(pos2(x, y + 1.1 * u), size + vec2(2., 1.) * u);
    let shape = Panel::new(Color32::TRANSPARENT).rounded(0.6 * u);
    let hit = press_with(ui, id.with("settings"), &shape, rect, Sense::CLICK);
    let light = hit
        .hover
        .max(f32::from(state.selected == Some(settings_row)));
    let label = label.ink(LILAC.lerp_to_gamma(Color32::WHITE, light));
    label.at(p, rect.center(), Align2::CENTER_CENTER, name);
    let line = Stroke::new((0.12 * u).max(1.), LILAC);
    p.hline(rect.shrink(u).x_range(), rect.bottom() - 0.5 * u, line);
    if hit.clicked {
        picked = Some(Choice::Settings);
    }
    picked
}

/// Letters a little further apart.
fn spaced(p: &Painter, center: Pos2, label: Label, text: &str, gap: f32) {
    let count = text.chars().count();
    let columns = label.columns(p.ctx(), text);
    let width = columns[count] + gap * count.saturating_sub(1) as f32;
    let left = center.x - width * 0.5;
    for (i, letter) in text.chars().enumerate() {
        let at = pos2(left + columns[i] + gap * i as f32, center.y);
        label.at(p, at, Align2::LEFT_CENTER, letter.encode_utf8(&mut [0; 4]));
    }
}

/// Side by side, smaller when there is no room.
fn facts(p: &Painter, top: Pos2, unit: f32, room: f32, facts: &[Fact]) {
    let ctx = p.ctx();
    let measure = |u: f32| {
        let name = Label::new(1.45 * u, SOFT);
        let value = Label::new(2.4 * u, TEXT).bold().tabular();
        let note = Label::new(1.45 * u, SOFT).tabular();
        let widths: Vec<_> = facts
            .iter()
            .map(|f| {
                let mut wide = value.measure(ctx, &f.value).x;
                if !f.note.is_empty() {
                    wide += 0.9 * u + note.measure(ctx, &f.note).x;
                }
                (name.measure(ctx, f.name).x.max(wide), wide)
            })
            .collect();
        let gaps = 3. * u * facts.len().saturating_sub(1) as f32;
        let all = widths.iter().map(|w| w.0).sum::<f32>() + gaps;
        (name, value, note, widths, all)
    };
    let (.., all) = measure(unit);
    let u = unit * (room / all.max(1.)).min(1.);
    let (name, value, note, widths, all) = measure(u);
    let mut x = top.x - all * 0.5;
    for (fact, (wide, line)) in facts.iter().zip(widths) {
        let middle = x + wide * 0.5;
        name.at(p, pos2(middle, top.y), Align2::CENTER_CENTER, fact.name);
        let at = pos2(middle - line * 0.5, top.y + 2.4 * u);
        let shown = value
            .ink(fact.ink)
            .at(p, at, Align2::LEFT_CENTER, &fact.value);
        let at = pos2(shown.right() + 0.9 * u, at.y + 0.25 * u);
        note.at(p, at, Align2::LEFT_CENTER, &fact.note);
        x += wide + 3. * u;
    }
}

impl Track<'_> {
    fn paint(&self, p: &Painter, area: Rect, u: f32, failed: bool) {
        if !failed {
            progress_graph(p, area, u, self.insight, self.seconds, self.at, true);
            return;
        }
        // What was reached stays bright here.
        progress_graph(p, area, u, self.insight, self.seconds, self.at, false);
        let x = |part: f32| area.left() + area.width() * part;
        for &at in &self.past {
            down(p, pos2(x(at), area.top() - 0.5 * u), u);
        }
        let pen = Stroke::new((0.3 * u).max(1.), RED_TEXT);
        for &at in &self.misses {
            p.vline(
                x(at),
                area.bottom() + 0.4 * u..=area.bottom() + 1.6 * u,
                pen,
            );
        }
        let label = Label::new(1.3 * u, SOFT);
        let names = [tr("pause.earlier"), tr("pause.attempt"), tr("play.misses")];
        let widths = names.map(|name| label.measure(p.ctx(), name).x + 1.4 * u);
        let all = widths.iter().sum::<f32>() + 2.4 * u * 2.;
        let mut left = area.center().x - all * 0.5;
        let y = area.bottom() + 3.5 * u;
        for (i, name) in names.into_iter().enumerate() {
            let mark = pos2(left + 0.4 * u, y);
            match i {
                0 => down(p, mark, u),
                1 => {
                    _ = p.vline(
                        mark.x,
                        y - 0.6 * u..=y + 0.6 * u,
                        Stroke::new(0.3 * u, PINK),
                    )
                }
                _ => _ = p.vline(mark.x, y - 0.4 * u..=y + 0.4 * u, pen),
            }
            let at = pos2(left + 1.4 * u, y);
            label.at(p, at, Align2::LEFT_CENTER, name);
            left += widths[i] + 2.4 * u;
        }
    }
}

/// Points to an earlier attempt.
fn down(p: &Painter, at: Pos2, u: f32) {
    let points = [vec2(-0.5, -0.4), vec2(0.5, -0.4), vec2(0., 0.4)];
    let points = points.map(|v| at + v * u).to_vec();
    p.add(Shape::convex_polygon(points, TRY, Stroke::NONE));
}

impl Client {
    fn pause_settings(
        &mut self,
        ui: &mut Ui,
        id: Id,
        place: Rect,
        u: f32,
        settings: &Settings,
        action: &mut Action,
    ) {
        let mut draft = settings.clone();
        let mut offset = settings.map_offset_ms;
        let mut side = ui.new_child(UiBuilder::new().max_rect(place));
        let quick = Quick {
            settings: &mut draft,
            offset: Some(Offset {
                value: &mut offset,
                clicks: self.clicks.as_ref(),
                most: settings.map_offset_ms.abs().max(50),
                locked: true,
            }),
            input: true,
        };
        quick.show(&mut side, id.with("quick"), place, u);
        if draft != *settings {
            *action = Action::Quick(draft);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_cannot_resume_and_navigation_wraps() {
        let failed = options(true, false);
        // The profile ended with the play: nothing to try again with.
        assert!(!options(true, true).contains(&Choice::Retry));
        assert!(!failed.contains(&Choice::Continue));
        let mut menu = Menu::default();
        menu.navigate(failed.len(), true);
        assert_eq!(failed[menu.selected.unwrap()], Choice::Retry);
        menu.navigate(failed.len(), false);
        assert_eq!(failed[menu.selected.unwrap()], Choice::Settings);
        assert_eq!(options(false, false)[0], Choice::Continue);
    }

    struct Player {
        ctx: Context,
        client: Client,
        settings: Settings,
        failed: bool,
        size: Vec2,
        time: f64,
        texts: Vec<ritsu_framework::ui::Painted>,
    }
    impl Player {
        fn new(size: Vec2) -> Self {
            let mut client = Client::default();
            let score = |ms: f64, grade| ritsu_contracts::run::Mark { ms, grade };
            let past = |at| ritsu_contracts::run::Past {
                at,
                score: 0,
                accuracy: 0.,
                combo: 0,
                misses: 0,
                pp: None,
            };
            client.set_run(Run {
                past: vec![past(0.2), past(0.8)],
                pauses: 2,
                marks: vec![score(100., 0), score(200., 300)],
                song: ritsu_contracts::song_select::Song {
                    insight: Some(std::sync::Arc::new(ritsu_contracts::song_select::Insight {
                        curve: vec![0.4; 160],
                        plain_curve: vec![0.4; 160],
                        ..Default::default()
                    })),
                    ..Default::default()
                },
                ..Default::default()
            });
            client.set_live(Live {
                pp: None,
                ahead: Some(45),
                stars: None,
            });
            let mut player = Self {
                ctx: Context::default(),
                client,
                settings: Settings::default(),
                failed: false,
                size,
                time: 0.,
                texts: vec![],
            };
            // An area only measures itself the first time.
            player.frame(vec![]);
            player
        }
        fn frame(&mut self, events: Vec<egui::Event>) -> (Action, bool) {
            self.time += 0.1;
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let maps = [ritsu_contracts::MapInfo {
                duration_ms: 1000.,
                ..crate::song_select::tests::fixture_map()
            }];
            let stats = ritsu_contracts::Stats::default();
            let mut answer = (Action::None, false);
            let _ = self.ctx.run(input, |ctx| {
                motion::set_reduced(ctx, true);
                let view = View {
                    screen: ritsu_contracts::Screen::Paused,
                    maps: &maps,
                    failed: self.failed,
                    replay: false,
                    time_ms: 740.,
                    first_hit_ms: 0.,
                    selected: 0,
                    ..crate::song_select::tests::select_view(&maps, &self.settings, &stats)
                };
                answer.1 = self.client.pause_screen(ctx, &view, &mut answer.0);
            });
            self.texts = ritsu_framework::ui::painted(&self.ctx);
            answer
        }
        fn says(&self, text: &str) -> bool {
            self.texts.iter().any(|t| t.text == text)
        }
        fn click(&mut self, text: &str) -> (Action, bool) {
            let at = self.texts.iter().find(|t| t.text == text).unwrap();
            let pos = at.rect.center();
            self.frame(vec![egui::Event::PointerMoved(pos)]);
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            self.frame(vec![button(true)]);
            self.frame(vec![button(false)])
        }
    }

    #[test]
    fn a_pause_says_where_the_play_is_and_what_it_costs() {
        let mut player = Player::new(vec2(1920., 1080.));
        player.frame(vec![]);
        for text in ["74%", "2", "+45", "Audio offset (this beatmap)"] {
            assert!(player.says(text), "{text} {:?}", player.texts);
        }
        assert!(!player.texts.iter().any(|t| t.text.contains("% pp")));
        player.settings.play.pause_penalty = true;
        player.frame(vec![]);
        assert!(player.says("−13.5% pp"));
        assert!(matches!(player.click("Continue").0, Action::Resume));
        player.frame(vec![]);
        assert!(player.click("All settings").1);
        player.frame(vec![]);
        let (action, _) = player.click("Beatmap hitsounds");
        assert!(matches!(action, Action::Quick(new) if !new.beatmap_hitsounds));
        player.settings.play.pause_details = false;
        player.settings.play.pace = Pace::Never;
        player.frame(vec![]);
        assert!(!player.says("+45") && player.says("74%"));
    }

    #[test]
    fn a_failure_cannot_go_on_but_its_replay_can_be_kept() {
        let mut player = Player::new(vec2(1920., 1080.));
        player.failed = true;
        player.frame(vec![]);
        player.frame(vec![]);
        assert!(!player.says("Continue"));
        for text in [
            "Your health ran out",
            "Failed at",
            "80%",
            "Earlier attempts",
        ] {
            assert!(player.says(text), "{text} {:?}", player.texts);
        }
        let save = player.click("Save replay (F1)").0;
        assert!(matches!(save, Action::ExportReplay(None)));
        player.frame(vec![]);
        assert!(matches!(player.click("Retry").0, Action::Retry));
    }

    #[test]
    fn it_fits_in_every_window_and_language() {
        for (lang, _) in ritsu_lang::all() {
            ritsu_lang::with(lang, || {
                for size in [
                    vec2(1024., 768.),
                    vec2(1280., 720.),
                    vec2(1920., 1080.),
                    vec2(3440., 1440.),
                ] {
                    for failed in [false, true] {
                        let mut player = Player::new(size);
                        player.failed = failed;
                        player.frame(vec![]);
                        player.frame(vec![]);
                        assert!(!player.texts.is_empty());
                        let screen = Rect::from_min_size(Pos2::ZERO, size);
                        let limit = size.x - 36.6 * Grid::new(screen).unit;
                        for text in &player.texts {
                            assert!(!text.cut, "{text:?}");
                            assert!(screen.contains_rect(text.rect.intersect(text.clip)));
                            let middle = text.rect.left() < limit;
                            assert!(failed || !middle || text.rect.right() <= limit, "{text:?}");
                        }
                    }
                }
            });
        }
    }

    #[test]
    fn the_play_goes_on_from_the_place_of_the_cursor() {
        let ctx = Context::default();
        let mut client = Client::default();
        let mut settings = Settings::default();
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1920., 1080.));
        let field = crate::game_field(screen, &settings);
        let place = field.min + vec2(100., 200.) * field.width() / 512.;
        let mut press = |settings: &Settings, pos: Pos2, elapsed| {
            let mut ready = false;
            let cursor = ((pos - field.min) * 512. / field.width()).into();
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            for events in [
                vec![egui::Event::PointerMoved(pos)],
                vec![button(true)],
                vec![button(false)],
            ] {
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    ready |= client.resume(ctx, settings, [100., 200.], cursor, elapsed);
                });
            }
            ready
        };
        assert!(!press(&settings, place + vec2(200., 0.), 9.));
        assert!(press(&settings, place, 9.));
        settings.play.resume = Resume::Countdown;
        assert!(!press(&settings, place, 1.));
        assert!(press(&settings, place, 2.3));
    }

    #[test]
    fn progress_uses_playable_bounds() {
        assert_eq!(progress(-10., 50., 150.), 0);
        assert_eq!(progress(100., 50., 150.), 50);
        assert_eq!(progress(160., 50., 150.), 100);
        assert_eq!(progress(150., 50., 50.), 0);
    }
}

#[test]
fn long_attempt_needs_same_action_inside_window() {
    let mut m = Menu::default();
    assert!(m.confirm(Choice::Retry, 59999., 1.));
    assert!(!m.confirm(Choice::Retry, 60000., 2.));
    assert!(!m.confirm(Choice::Quit, 60000., 3.));
    assert!(!m.confirm(Choice::Quit, 60000., 8.));
    assert!(m.confirm(Choice::Quit, 60000., 9.));
    assert!(!m.confirm(Choice::Retry, 60000., 10.));
    assert!(m.confirm(Choice::Continue, 60000., 11.));
    assert!(!m.confirm(Choice::Retry, 60000., 12.));
}
