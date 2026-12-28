//! What fills a smart collection: blocks of conditions, as buttons. A click
//! adds or sets one, a right click does the opposite.
use super::*;
use crate::library::rule::{self, Block, Condition, FIELDS, Kind, OPS, Op, Part};
use egui::{Align2, Sense, UiBuilder, Vec2};
use head::Flow;
use ritsu_framework::ui::{
    Label, Panel, Region,
    kit::{self, Bubble, Button, Choice, Field, Kind as Look, Scroll, Slider},
    press_with,
};
use std::rc::Rc;

/// Enough for a small window.
const MOST: usize = 12;
const BLOCKS: usize = 6;
const WORDS: usize = 80;
/// Height of a button.
const KEY: f32 = 3.6;

/// The place of a condition: its block, then itself.
type At = (usize, usize);

pub(super) struct Rule {
    /// Of the collection, 0 for a new one.
    pub node: u64,
    blocks: Vec<Block>,
    /// The condition being set, and the block that gets a new one.
    edit: Option<At>,
    add: Option<usize>,
    more: bool,
    /// The words of a new condition take the keyboard once.
    fresh: bool,
    /// The collection as it would be, and what it was made from.
    live: Option<Rc<Row>>,
    made: Option<(Option<String>, u64)>,
    was: Option<String>,
    /// Mods of the plays that the usual list lacks.
    others: Vec<String>,
    /// Where the wheel moves the blocks.
    pub scrolls: Option<Rect>,
}

/// What a button of the panel does.
enum Act {
    Set(At, bool),
    Add(usize),
    Remove(usize),
    Block,
}

#[derive(Clone)]
enum Item {
    Mod(String),
    Field(usize),
    More,
}

impl Rule {
    pub fn new() -> Self {
        Self::edit(0, "")
    }
    pub fn edit(node: u64, query: &str) -> Self {
        let mut blocks = rule::read(query);
        let was = rule::write(&blocks);
        if blocks.is_empty() {
            blocks.push(vec![]);
        }
        Self {
            node,
            add: (node == 0).then_some(0),
            blocks,
            edit: None,
            more: false,
            fresh: false,
            live: None,
            made: None,
            was,
            others: vec![],
            scrolls: None,
        }
    }
    pub fn query(&self) -> Option<String> {
        rule::write(&self.blocks)
    }
    /// What to save when the player goes elsewhere.
    pub fn kept(&self) -> Option<Edit> {
        let query = self.query().filter(|_| self.node != 0)?;
        (self.was.as_ref() != Some(&query)).then_some(Edit::SetQuery(self.node, query))
    }
    /// The list follows every change.
    pub fn live(
        &mut self,
        maps: &[MapInfo],
        nodes: &[Row],
        index: &library::SearchIndex,
    ) -> Rc<Row> {
        let now = (self.query(), index.generation());
        if let Some(live) = self
            .live
            .as_ref()
            .filter(|_| self.made.as_ref() == Some(&now))
        {
            return live.clone();
        }
        let query = now.0.clone().unwrap_or_default();
        let found: std::collections::BTreeSet<usize> = if query.is_empty() {
            Default::default()
        } else {
            let found = index.finds(maps, &query).into_iter().enumerate();
            let found = found.filter(|(row, found)| *found && index.keeps(maps, *row));
            found.map(|(row, _)| row).collect()
        };
        let mut row = match nodes.iter().find(|row| row.id == self.node) {
            Some(row) => row.clone(),
            None => Row {
                name: items::free_name(nodes, None, tr("lib.new_smart_name")),
                ..Default::default()
            },
        };
        row.total = found.len();
        row.own = found.clone();
        row.maps = found;
        row.query = Some(query);
        let usual = |code: &str| ritsu_contracts::mods::ALL.iter().any(|m| m.1 == code);
        let others = index.other_mods().into_iter().filter(|code| !usual(code));
        self.others = others.map(Into::into).collect();
        self.made = Some(now);
        let live = Rc::new(row);
        self.live = Some(live.clone());
        live
    }

    fn act(&mut self, act: Act) {
        self.fresh = false;
        match act {
            Act::Set((block, at), back) => {
                let editing = self.edit.take();
                self.add = None;
                let one = &mut self.blocks[block][at];
                if back {
                    self.blocks[block].remove(at);
                } else if one.turns() {
                    one.op = if one.op == Op::Not { Op::Is } else { Op::Not };
                } else if editing != Some((block, at)) {
                    self.edit = Some((block, at));
                }
            }
            Act::Add(block) => {
                self.edit = None;
                self.add = (self.add != Some(block)).then_some(block);
            }
            Act::Remove(block) => {
                self.blocks.remove(block);
                (self.edit, self.add) = (None, None);
            }
            Act::Block => {
                self.blocks.push(vec![]);
                self.edit = None;
                self.add = Some(self.blocks.len() - 1);
            }
        }
    }
    /// A button of the list of conditions.
    fn pick(&mut self, block: usize, item: &Item, back: bool) {
        let list = &mut self.blocks[block];
        let new = match item {
            Item::More => {
                self.more = true;
                return;
            }
            Item::Mod(code) => Condition::a_mod(code, back),
            Item::Field(field) => Condition::of(*field),
        };
        let turns = new.turns();
        match found(list, item) {
            // The same gesture again takes it away, the other one turns it.
            Some(at) if turns => {
                if (list[at].op == Op::Not) == back {
                    list.remove(at);
                } else {
                    list[at].op = if back { Op::Not } else { Op::Is };
                }
            }
            Some(at) if back => {
                list.remove(at);
            }
            Some(at) => {
                self.edit = Some((block, at));
                self.add = None;
            }
            None if back && !turns => {}
            None if list.len() >= MOST => {}
            None => {
                let op = if back { Op::Not } else { new.op };
                list.push(Condition { op, ..new });
                self.add = None;
                self.edit = (!turns).then_some((block, list.len() - 1));
                self.fresh = true;
            }
        }
    }
}

fn found(block: &Block, item: &Item) -> Option<usize> {
    block.iter().position(|one| match item {
        Item::Mod(code) => one.field().key == "mod" && one.has(code),
        Item::Field(field) => one.field == *field,
        Item::More => false,
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Lit {
    Off,
    On,
    /// The opposite.
    No,
}
impl Lit {
    fn of(one: &Condition) -> Self {
        if one.op == Op::Not {
            Self::No
        } else {
            Self::On
        }
    }
}

fn mod_color(code: &str) -> Color32 {
    if code == "NM" {
        SECONDARY
    } else {
        crate::mods::family(code).color()
    }
}
fn words(u: f32, tint: Option<Color32>) -> Label {
    Label::new(1.5 * u, TEXT).weight(if tint.is_some() { 800 } else { 700 })
}
fn width(ctx: &Context, u: f32, text: &str, tint: Option<Color32>) -> f32 {
    let text = words(u, tint).measure(ctx, text).x;
    match tint {
        Some(_) => (text + 1.8 * u).max(5.2 * u),
        None => (text + 2.8 * u).max(5. * u),
    }
}

/// A condition or a choice. Mods have the colour of their family.
#[allow(clippy::too_many_arguments)]
fn key(
    ui: &Ui,
    id: Id,
    rect: Rect,
    u: f32,
    text: &str,
    tint: Option<Color32>,
    lit: Lit,
    tip: &str,
) -> ritsu_framework::ui::Press {
    let (off, over) = match tint {
        Some(tint) => (
            RAISED.lerp_to_gamma(tint, 0.16),
            RAISED.lerp_to_gamma(tint, 0.32),
        ),
        None => (CONTROL, HOVER),
    };
    let on = tint.unwrap_or(PINK);
    let shape = Panel::new(off).rounded(0.8 * u);
    let hit = press_with(ui, id, &shape, rect, Sense::click());
    let p = ui.painter();
    let fill = |fill| Panel::new(fill).rounded(0.8 * u);
    let (panel, ink) = match lit {
        Lit::Off => (
            fill(off.lerp_to_gamma(over, hit.hover)),
            tint.unwrap_or(TEXT),
        ),
        Lit::On => (fill(on.lerp_to_gamma(TEXT, 0.18 * hit.hover)), INK),
        Lit::No => {
            let under = RAISED.lerp_to_gamma(on, 0.14 * hit.hover);
            (fill(under).border(0.2 * u, on), on)
        }
    };
    panel.paint(p, Region::new(rect));
    let cell = Region::new(rect).pad_xy(0.7 * u, 0.);
    let place = words(u, tint)
        .ink(ink)
        .paint(p, cell, Align2::CENTER_CENTER, text);
    if lit == Lit::No && tint.is_some() {
        let line = Rect::from_center_size(place.center(), vec2(place.width() + 0.6 * u, 0.2 * u));
        p.rect_filled(line, 0., ink);
    }
    hit.ring(p, shape, rect, u);
    kit::tip(ui, &hit, u, tip);
    hit
}

fn condition_tint(one: &Condition) -> Option<Color32> {
    matches!(one.field().kind, Kind::Mods).then(|| mod_color(&one.words))
}

/// Where everything of the panel goes, from the top left of the blocks.
struct Laid {
    blocks: Vec<Boxed>,
    more: Option<Rect>,
    height: f32,
}
struct Boxed {
    rect: Rect,
    /// The word before it.
    or: Option<Pos2>,
    chips: Vec<Rect>,
    add: Rect,
}

fn lay(ctx: &Context, blocks: &[Block], room: f32, u: f32) -> Laid {
    let (pad, gap) = (u, 0.7 * u);
    let or = Label::new(1.5 * u, GOLD).bold().measure(ctx, or_word()).x + u;
    let nothing = Label::new(1.4 * u, SECONDARY).measure(ctx, tr("rule.nothing"));
    let close = if blocks.len() > 1 { 3.4 * u } else { 0. };
    let (mut x, mut y, mut line) = (0., 0., 0_f32);
    let mut placed = vec![];
    for (at, block) in blocks.iter().enumerate() {
        let before = if at > 0 { or } else { 0. };
        let most = room - before - 2. * pad - close;
        let mut widths: Vec<f32> = block
            .iter()
            .map(|one| width(ctx, u, &one.short(), condition_tint(one)).min(most))
            .collect();
        if block.is_empty() {
            widths.push(nothing.x + 0.4 * u);
        }
        widths.push(KEY * u);
        let whole = widths.iter().sum::<f32>() + gap * (widths.len() - 1) as f32;
        let wide = whole.min(most);
        let full = before + wide + 2. * pad + close;
        if x > 0. && x + full > room + 0.5 {
            (x, y, line) = (0., y + line + u, 0.);
        }
        let start = pos2(x + before, y);
        let area = Rect::from_min_size(start + Vec2::splat(pad), vec2(wide, KEY * u));
        let mut flow = Flow::new(area, KEY * u, gap);
        let mut chips: Vec<Rect> = widths.iter().map(|width| flow.next(*width)).collect();
        let size = vec2(wide + 2. * pad + close, flow.bottom() - start.y + pad);
        let add = chips.pop().unwrap_or(area);
        placed.push(Boxed {
            rect: Rect::from_min_size(start, size),
            or: (at > 0).then(|| pos2(x, y + pad + 0.5 * KEY * u)),
            chips,
            add,
        });
        x += full + u;
        line = line.max(size.y);
    }
    let more = (blocks.len() < BLOCKS).then(|| {
        let wide = Label::new(1.7 * u, TEXT)
            .bold()
            .measure(ctx, tr("rule.block"));
        let wide = wide.x + 3. * u;
        if x + wide > room + 0.5 {
            (x, y, line) = (0., y + line + u, KEY * u);
            return Rect::from_min_size(pos2(x, y), vec2(wide, KEY * u));
        }
        Rect::from_min_size(pos2(x, y + pad), vec2(wide, KEY * u))
    });
    Laid {
        blocks: placed,
        more,
        height: y + line,
    }
}
fn or_word() -> &'static str {
    tr("rule.or").trim()
}

/// The buttons that add a condition, by what they are about.
fn choices(rule: &Rule, block: &Block) -> Vec<(&'static str, Vec<Vec<Item>>)> {
    let part = |part: Part| {
        let fields = FIELDS.iter().enumerate();
        let fields = fields.filter(move |(_, f)| f.part == part && f.key != "mod");
        fields.map(|(at, _)| Item::Field(at)).collect::<Vec<_>>()
    };
    let usual = [
        "NM", "EZ", "HT", "NF", "HD", "HR", "DT", "NC", "FL", "SD", "PF", "SO",
    ];
    let usual = usual.into_iter().map(str::to_owned);
    let mods = usual.chain(rule.others.iter().cloned()).map(Item::Mod);
    let mut beatmap = part(Part::Beatmap);
    let used = |item: &Item| found(block, item).is_some();
    let more = part(Part::More);
    if rule.more || more.iter().any(used) {
        beatmap.extend(more);
    } else {
        beatmap.push(Item::More);
    }
    vec![
        ("rule.one_play", vec![mods.collect(), part(Part::Play)]),
        ("rule.history", vec![part(Part::History)]),
        ("rule.beatmap", vec![beatmap]),
    ]
}

impl Shelf {
    /// Under the title. Returns where it ends.
    pub(super) fn rule_panel(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        u: f32,
        facts: &Facts<'_>,
    ) -> (f32, Option<Ask>) {
        let Some(mut rule) = self.rule.take() else {
            return (area.top(), None);
        };
        let ctx = ui.ctx().clone();
        // Escape leaves everything as it was.
        let mut leave = ui.is_enabled() && escape(&ctx, Id::new("library-rule"));
        let pad = 1.2 * u;
        let room = area.width() - 2. * pad;
        let laid = lay(&ctx, &rule.blocks, room, u);
        // The list below stays in sight.
        let tall = laid.height.min((0.5 * area.height()).max(6. * u));
        let foot = 4.6 * u;
        let whole = area.with_max_y(area.top() + 2. * pad + tall + foot);
        Panel::new(SURFACE)
            .rounded(0.9 * u)
            .paint(ui.painter(), Region::new(whole));
        let view = Rect::from_min_size(whole.min + Vec2::splat(pad), vec2(room, tall));
        let id = Id::new("library-rule-scroll");
        let mut scroll = Scroll::load(ui, id);
        rule.scrolls = (laid.height > tall + 0.5).then_some(view);
        if rule.scrolls.is_some() {
            scroll.update(ui, id, view, laid.height, u);
        } else {
            scroll = Scroll::default();
        }
        let origin = view.min.to_vec2() - vec2(0., scroll.offset());
        scroll.save(ui, id);

        let mut act = None;
        let mut anchor = None;
        let clip = view.expand(0.4 * u).intersect(ui.clip_rect());
        ui.scope_builder(UiBuilder::new().max_rect(view), |ui| {
            ui.set_clip_rect(clip);
            act = self.blocks(ui, &rule, &laid, origin, u, &mut anchor);
        });

        // How many, then what to do with it.
        let line = Rect::from_min_max(
            pos2(view.left(), whole.bottom() - pad - KEY * u),
            pos2(view.right(), whole.bottom() - pad),
        );
        let bold = Label::new(1.7 * u, TEXT).bold();
        let size = |name: &str| bold.measure(&ctx, name).x + 3.4 * u;
        let (done, cancel) = (tr("rule.done"), tr("lib.cancel"));
        let right = line.with_min_x(line.right() - size(done));
        let left = Rect::from_min_max(
            pos2(right.left() - 0.8 * u - size(cancel), line.top()),
            pos2(right.left() - 0.8 * u, line.bottom()),
        );
        let query = rule.query();
        let many = facts.live.map_or(0, |live| live.maps.len());
        Label::new(1.5 * u, SECONDARY).at(
            ui.painter(),
            pos2(left.left() - 1.2 * u, line.center().y),
            Align2::RIGHT_CENTER,
            &count("lib.difficulties", many),
        );
        let button = Button::new(done, Look::Primary).enabled(query.is_some());
        let saved = button.show(ui, Id::new("library-rule-done"), right, u);
        let button = Button::new(cancel, Look::Normal);
        leave |= button
            .show(ui, Id::new("library-rule-cancel"), left, u)
            .clicked;

        if let Some(act) = act {
            rule.act(act);
        } else if let Some(anchor) = anchor {
            // One that is out of sight has nothing under it.
            if rule.scrolls.is_none() || view.intersects(anchor) {
                if let Some(at) = rule.edit {
                    settings(&ctx, &mut rule, at, anchor, u);
                } else if let Some(block) = rule.add {
                    palette(&ctx, &mut rule, block, anchor, u);
                }
            }
        }
        let bottom = whole.bottom();
        if let Some(query) = query.filter(|_| saved.clicked) {
            let edit = match rule.node {
                0 => {
                    self.christen = true;
                    let name = items::free_name(facts.nodes, None, tr("lib.new_smart_name"));
                    Edit::CreateSmart { name, query }
                }
                node => Edit::SetQuery(node, query),
            };
            return (bottom, Some(Ask::Edit(edit, String::new())));
        }
        if !leave {
            self.rule = Some(rule);
        }
        (bottom, None)
    }

    fn blocks(
        &self,
        ui: &Ui,
        rule: &Rule,
        laid: &Laid,
        origin: Vec2,
        u: f32,
        anchor: &mut Option<Rect>,
    ) -> Option<Act> {
        let p = ui.painter();
        let mut act = None;
        for (at, (block, boxed)) in rule.blocks.iter().zip(&laid.blocks).enumerate() {
            if let Some(or) = boxed.or {
                let label = Label::new(1.5 * u, GOLD).bold();
                label.at(p, or + origin, Align2::LEFT_CENTER, or_word());
            }
            let rect = boxed.rect.translate(origin);
            Panel::new(RAISED)
                .rounded(0.9 * u)
                .paint(p, Region::new(rect));
            if block.is_empty()
                && let Some(place) = boxed.chips.first()
            {
                let place = place.translate(origin);
                let label = Label::new(1.4 * u, SECONDARY);
                label.at(
                    p,
                    place.left_center(),
                    Align2::LEFT_CENTER,
                    tr("rule.nothing"),
                );
            }
            for (i, (one, place)) in block.iter().zip(&boxed.chips).enumerate() {
                let place = place.translate(origin);
                let tip = if one.turns() {
                    tr("rule.tip_turn")
                } else {
                    tr("rule.tip_edit")
                };
                let id = Id::new(("library-rule", at, i));
                let (tint, lit) = (condition_tint(one), Lit::of(one));
                let hit = key(ui, id, place, u, &one.short(), tint, lit, tip);
                if rule.edit == Some((at, i)) {
                    *anchor = Some(place);
                    Panel::new(CONTROL)
                        .rounded(0.8 * u)
                        .ring(0.3 * u, LILAC)
                        .paint(p, Region::new(place));
                }
                if hit.clicked || hit.secondary {
                    act = Some(Act::Set((at, i), hit.secondary));
                }
            }
            let plus = boxed.add.translate(origin);
            if rule.add == Some(at) {
                *anchor = Some(plus);
            }
            let id = Id::new(("library-rule-add", at));
            let shape = Panel::new(RAISED).rounded(0.8 * u);
            let hit = press_with(ui, id, &shape, plus, Sense::click());
            let on = if rule.add == Some(at) { 1. } else { hit.hover };
            let ink = SECONDARY.lerp_to_gamma(PINK, on);
            shape
                .border(0.2 * u, ink.gamma_multiply(0.5 + 0.5 * on))
                .paint(p, Region::new(plus));
            drawing::PLUS.paint(p, plus.center(), 1.8 * u, ink, 0.);
            hit.ring(p, shape, plus, u);
            kit::tip(ui, &hit, u, tr("rule.add"));
            if hit.clicked {
                act = Some(Act::Add(at));
            }
            if rule.blocks.len() > 1 {
                let id = Id::new(("library-rule-remove", at));
                let place = pos2(rect.right() - 2.2 * u, rect.center().y);
                let tip = tr("rule.remove_block");
                if queue::icon(ui, id, place, u, drawing::CROSS, SECONDARY, tip).clicked {
                    act = Some(Act::Remove(at));
                }
            }
        }
        if let Some(more) = laid.more {
            let more = more.translate(origin);
            let button = Button::new(tr("rule.block"), Look::Normal);
            let hit = button.show(ui, Id::new("library-rule-block"), more, u);
            kit::tip(ui, &hit, u, tr("rule.block_tip"));
            if hit.clicked {
                act = Some(Act::Block);
            }
        }
        act
    }
}

/// What can be added to a block.
fn palette(ctx: &Context, rule: &mut Rule, block: usize, anchor: Rect, u: f32) {
    let list = choices(rule, &rule.blocks[block]);
    let screen = ctx.screen_rect().width() - 1.6 * u;
    let wide = (89. * u).min(screen);
    let pad = 1.4 * u;
    // The names go above their buttons when there is little room.
    let side = if wide > 66. * u { 15. * u } else { 0. };
    let say = |item: &Item| {
        let one = found(&rule.blocks[block], item).map(|at| &rule.blocks[block][at]);
        let lit = one.map_or(Lit::Off, Lit::of);
        let (text, tint) = match item {
            Item::Mod(code) => (code.clone(), Some(mod_color(code))),
            Item::Field(at) => (
                one.map_or_else(|| tr(FIELDS[*at].name).into(), Condition::said),
                None,
            ),
            Item::More => (tr("rule.more").into(), None),
        };
        (text, tint, lit)
    };
    // Positions first: the panel is as high as they need.
    let mut placed = vec![];
    let mut titles = vec![];
    let mut y = pad;
    for (title, lines) in &list {
        if side > 0. {
            titles.push((*title, pos2(pad, y + 0.5 * KEY * u)));
        } else {
            titles.push((*title, pos2(pad, y + 1.2 * u)));
            y += 2.8 * u;
        }
        for line in lines {
            let start = pos2(pad + side, y);
            let area = Rect::from_min_size(start, vec2(wide - 2. * pad - side, KEY * u));
            let mut flow = Flow::new(area, KEY * u, 0.7 * u);
            for item in line {
                let (text, tint, lit) = say(item);
                let rect = flow.next(width(ctx, u, &text, tint).min(area.width()));
                placed.push((item.clone(), rect, text, tint, lit));
            }
            y = flow.bottom() + 0.7 * u;
        }
        y += 0.4 * u;
    }
    let size = vec2(wide, y - 1.1 * u + pad);
    let mut picked = None;
    let id = Id::new("library-rule-palette");
    let close = Bubble::show(ctx, id, anchor, size, u, |ui, panel| {
        let origin = panel.min.to_vec2();
        for (title, at) in &titles {
            let label = Label::new(1.4 * u, SECONDARY).bold();
            label.at(ui.painter(), *at + origin, Align2::LEFT_CENTER, tr(title));
        }
        for (at, (item, rect, text, tint, lit)) in placed.iter().enumerate() {
            let tip = match item {
                Item::Mod(code) => {
                    let all = ritsu_contracts::mods::ALL.iter();
                    let name = all.clone().find(|m| m.1 == code).map(|m| m.2);
                    let name = name.unwrap_or(if code == "NM" {
                        tr("rule.no_mod")
                    } else {
                        code
                    });
                    fill("rule.tip_mod", &[("name", &name)])
                }
                Item::Field(field) if matches!(FIELDS[*field].kind, Kind::YesNo(_)) => {
                    tr("rule.tip_not").into()
                }
                Item::Field(_) if *lit != Lit::Off => tr("rule.tip_edit").into(),
                _ => String::new(),
            };
            let id = id.with(at);
            let hit = key(ui, id, rect.translate(origin), u, text, *tint, *lit, &tip);
            if hit.clicked || hit.secondary {
                picked = Some((item.clone(), hit.secondary));
            }
        }
    });
    if let Some((item, back)) = picked {
        rule.pick(block, &item, back);
    } else if close {
        rule.add = None;
    }
}

/// The value of one condition.
fn settings(ctx: &Context, rule: &mut Rule, at: At, anchor: Rect, u: f32) {
    let fresh = std::mem::take(&mut rule.fresh);
    let Some(one) = rule.blocks.get_mut(at.0).and_then(|b| b.get_mut(at.1)) else {
        rule.edit = None;
        return;
    };
    let wide = (46. * u).min(ctx.screen_rect().width() - 1.6 * u);
    let pad = 1.4 * u;
    let room = wide - 2. * pad;
    let top = pad + 3.2 * u + u;
    let label = Label::new(1.5 * u, TEXT).bold();
    let flow = |texts: &[String], top: f32| {
        let area = Rect::from_min_size(pos2(pad, top), vec2(room, 3.2 * u));
        let mut flow = Flow::new(area, 3.2 * u, 0.6 * u);
        let wide = |text: &String| (label.measure(ctx, text).x + 2. * u).max(5. * u);
        let rects: Vec<_> = texts.iter().map(|text| flow.next(wide(text))).collect();
        (rects, flow.bottom())
    };
    let sliders = top + KEY * u + 1.2 * u;
    let (texts, all): (Vec<String>, _) = match one.field().kind {
        Kind::Any(all) | Kind::One(all) => {
            let name = |c: &(&str, &'static str)| if c.1.is_empty() { c.0 } else { tr(c.1) }.into();
            (all.iter().map(name).collect(), all)
        }
        Kind::Number(scale) | Kind::Days(scale) if one.op != Op::Between => {
            let say = |value: &f64| one.shown(*value);
            (scale.quick.iter().map(say).collect(), &[][..])
        }
        _ => (vec![], &[][..]),
    };
    let several = matches!(one.field().kind, Kind::Any(_));
    let start = match one.scale() {
        Some(_) => sliders + KEY * u + 1.2 * u,
        None => top,
    };
    let (rects, end) = flow(&texts, start);
    let end = match one.field().kind {
        Kind::Text => top + KEY * u,
        _ if one.op == Op::Between => start + KEY * u,
        _ if several => end + 2.6 * u,
        _ => end,
    };
    let id = Id::new("library-rule-set");
    let mut remove = false;
    let mut entered = false;
    let close = Bubble::show(ctx, id, anchor, vec2(wide, end + pad), u, |ui, panel| {
        let origin = panel.min.to_vec2();
        let line = |top: f32, height: f32| {
            Rect::from_min_size(pos2(pad, top), vec2(room, height)).translate(origin)
        };
        let head = line(pad, 3.2 * u);
        let name = tr("rule.remove");
        let button = Button::new(name, Look::Danger);
        let size = Label::new(1.7 * u, TEXT).bold().measure(ctx, name).x + 2.8 * u;
        let place = head.with_min_x(head.right() - size);
        remove = button.show(ui, id.with("remove"), place, u).clicked;
        let title = Region::new(head.with_max_x(place.left() - u));
        let label = Label::new(1.7 * u, TEXT).bold();
        let name = tr(one.field().name);
        label.paint(ui.painter(), title, Align2::LEFT_CENTER, name);
        if let Some(scale) = one.scale() {
            // Days have no "exactly": a day is rarely what is meant.
            let ops = match one.field().kind {
                Kind::Days(_) => &OPS[..3],
                _ => OPS,
            };
            let names: Vec<_> = ops.iter().map(|op| tr(op.1)).collect();
            let known = ops.iter().position(|op| op.0 == one.op);
            let mut chosen = known.unwrap_or(usize::MAX);
            let place = line(top, KEY * u);
            if Choice::new(&names).show(ui, id.with("op"), place, u, &mut chosen) {
                one.compare(ops[chosen].0);
            }
            let bar = slider(one, scale);
            bar.show(
                ui,
                id.with(0),
                line(sliders, KEY * u),
                u,
                &mut one.number[0],
            );
            if one.op == Op::Between {
                let place = line(start, KEY * u);
                bar.show(ui, id.with(1), place, u, &mut one.number[1]);
            }
            for (i, (text, rect)) in texts.iter().zip(&rects).enumerate() {
                let value = scale.quick[i];
                let lit = if one.number[0] == value {
                    Lit::On
                } else {
                    Lit::Off
                };
                let id = id.with(("quick", i));
                let rect = rect.translate(origin);
                if key(ui, id, rect, u, text, None, lit, "").clicked {
                    one.number[0] = value;
                }
            }
        } else if let Kind::Text = one.field().kind {
            let field = Field::new(tr("rule.contains")).fill(FIELD).most(WORDS);
            let id = id.with("words");
            if fresh {
                ui.ctx().memory_mut(|m| m.request_focus(id));
            }
            let place = line(top, KEY * u);
            let typed = field.show(ui, id, place, u, &mut one.words);
            entered = typed.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        } else {
            for (i, (text, rect)) in texts.iter().zip(&rects).enumerate() {
                let lit = if one.has(all[i].0) { Lit::On } else { Lit::Off };
                let id = id.with(("choice", i));
                let rect = rect.translate(origin);
                if key(ui, id, rect, u, text, None, lit, "").clicked {
                    one.choose(all[i].0);
                }
            }
            if several {
                let place = line(end - 1.8 * u, 1.8 * u);
                let label = Label::new(1.4 * u, SECONDARY);
                let text = tr("rule.several");
                label.at(ui.painter(), place.left_center(), Align2::LEFT_CENTER, text);
            }
        }
    });
    if remove {
        rule.blocks[at.0].remove(at.1);
    }
    if remove || close || entered {
        rule.edit = None;
    }
}

/// With room for a value typed in a search.
fn slider(one: &Condition, scale: &'static rule::Scale) -> Slider<'static> {
    let far = one.number[0].max(one.number[1]);
    let near = one.number[0].min(one.number[1]);
    let unit = match one.field().kind {
        Kind::Days(_) => "",
        _ => scale.unit,
    };
    let bar = Slider::new("", scale.min.min(near), scale.max.max(far), scale.step)
        .suffix(unit)
        .usual(scale.first.1);
    match one.field().key {
        "length" => bar.clock(),
        "acc" => bar.decimals(2),
        _ if scale.step < 1. => bar.decimals(1),
        _ => bar,
    }
}
