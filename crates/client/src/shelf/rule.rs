//! What fills a smart collection: conditions on the plays and the beatmaps.
use super::*;
use crate::library::rule::{self, Condition, Kind};
use egui::Align2;
use ritsu_framework::ui::{
    Label, Panel, Region,
    kit::{Button, Field, Kind as Look},
};

/// Enough for a small window.
const MOST: usize = 8;
const VALUE_LIMIT: usize = 80;

pub(super) struct Rule {
    /// Of the collection, 0 for a new one.
    node: u64,
    any: bool,
    list: Vec<Condition>,
    /// What they find now, and what it was counted from.
    found: usize,
    counted: Option<(String, u64)>,
    /// Mods of the plays that the usual list lacks.
    others: Vec<String>,
}

impl Rule {
    pub fn new() -> Self {
        Self::edit(0, "")
    }
    pub fn edit(node: u64, query: &str) -> Self {
        let (any, mut list) = rule::read(query);
        if list.is_empty() {
            list.push(Condition::default());
        }
        Self {
            node,
            any,
            list,
            found: 0,
            counted: None,
            others: vec![],
        }
    }
    fn query(&self) -> Option<String> {
        rule::write(self.any, &self.list)
    }
    /// The number follows what is typed.
    pub fn count(&mut self, facts: &Facts<'_>, index: &library::SearchIndex) {
        let Some(query) = self.query() else {
            self.counted = None;
            return;
        };
        let now = (query, index.generation());
        if self.counted.as_ref() == Some(&now) {
            return;
        }
        let found = index.finds(facts.maps, &now.0).into_iter().enumerate();
        self.found = found
            .filter(|(row, found)| *found && index.keeps(facts.maps, *row))
            .count();
        let usual = |code: &str| ritsu_contracts::mods::ALL.iter().any(|m| m.1 == code);
        let others = index.other_mods().into_iter().filter(|code| !usual(code));
        self.others = others.map(Into::into).collect();
        self.counted = Some(now);
    }
}

/// A list of names whose choice is a text.
fn choose(
    ui: &Ui,
    id: Id,
    rect: Rect,
    u: f32,
    choices: &[(&str, &str)],
    value: &mut String,
    long: bool,
) {
    let mut names: Vec<&str> = choices.iter().map(|choice| choice.1).collect();
    let same = |choice: &(&str, &str)| choice.0.eq_ignore_ascii_case(value);
    let known = choices.iter().position(same);
    let other = value.clone();
    if known.is_none() {
        names.push(&other);
    }
    let mut at = known.unwrap_or(choices.len());
    let mut select = Select::new(&names).fill(CONTROL);
    if long {
        select = select.search(tr("rule.find"), tr("rule.none"));
    }
    if select.show(ui, id, rect, u, &mut at)
        && let Some(choice) = choices.get(at)
    {
        *value = choice.0.into();
    }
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
        let mine = rule.list.iter().filter(|c| c.about_a_play()).count();
        let note = !rule.any && mine > 1;
        let (pad, line, step) = (1.2 * u, 3.8 * u, 4.6 * u);
        let lines = rule.list.len() as f32 + 2.;
        let height = 2. * pad + lines * step - (step - line) + if note { 2.6 * u } else { 0. };
        let whole = area.with_max_y(area.top() + height);
        Panel::new(SURFACE)
            .rounded(0.9 * u)
            .paint(ui.painter(), Region::new(whole));
        let inner = whole.shrink(pad);
        let row = |at: usize| {
            let top = inner.top() + step * at as f32;
            inner.with_min_y(top).with_max_y(top + line)
        };

        // Which ones have to be met, and how many difficulties that makes.
        let top = row(0);
        let names = [tr("rule.all"), tr("rule.any")];
        let mut any = usize::from(rule.any);
        let wide = (30. * u).min(top.width() * 0.6);
        let place = top.with_max_x(top.left() + wide);
        if Select::new(&names).show(ui, Id::new("library-rule-any"), place, u, &mut any) {
            rule.any = any == 1;
        }
        let text = match rule.counted {
            Some(_) => count("lib.difficulties", rule.found),
            None => tr("rule.unfinished").into(),
        };
        Label::new(1.5 * u, SECONDARY).at(
            ui.painter(),
            top.right_center(),
            Align2::RIGHT_CENTER,
            &text,
        );

        let mut gone = None;
        let many = rule.list.len();
        for (at, one) in rule.list.iter_mut().enumerate() {
            let place = row(at + 1);
            let id = Id::new(("library-rule", at));
            let cross = place.right() - 1.5 * u;
            let room = cross - 2. * u - place.left();
            let gap = 0.6 * u;
            let cell = |from: f32, to: f32| {
                place
                    .with_min_x(place.left() + room * from)
                    .with_max_x(place.left() + room * to - gap)
            };
            let fields: Vec<_> = rule::FIELDS.iter().map(|field| tr(field.name)).collect();
            let mut chosen = one.field;
            let list = Select::new(&fields).search(tr("rule.find"), tr("rule.none"));
            if list.show(ui, id.with("field"), cell(0., 0.36), u, &mut chosen) {
                *one = Condition::of(chosen);
            }
            let ops: Vec<_> = one.ops().iter().map(|op| tr(op.1)).collect();
            if ops.len() > 1 {
                let list = Select::new(&ops);
                list.show(ui, id.with("op"), cell(0.36, 0.62), u, &mut one.op);
            }
            let value = cell(if ops.len() > 1 { 0.62 } else { 0.36 }, 1.);
            let id = id.with("value");
            match one.field().kind {
                Kind::Text | Kind::Number | Kind::Days => {
                    let hint = match one.field().kind {
                        Kind::Text => tr("rule.words"),
                        Kind::Days => tr("rule.days"),
                        _ if one.field().key == "acc" => "97 %",
                        _ if one.field().key == "length" => "1:30",
                        _ => tr("rule.number"),
                    };
                    Field::new(hint).fill(FIELD).most(VALUE_LIMIT).show(
                        ui,
                        id,
                        value,
                        u,
                        &mut one.value,
                    );
                }
                Kind::YesNo => {
                    let both = [("yes", tr("rule.yes")), ("no", tr("rule.no"))];
                    choose(ui, id, value, u, &both, &mut one.value, false);
                }
                Kind::Mods => {
                    let usual = ritsu_contracts::mods::ALL;
                    let names: Vec<_> =
                        usual.iter().map(|m| format!("{} · {}", m.1, m.2)).collect();
                    let mut all = vec![("NM", tr("rule.no_mod"))];
                    all.extend(usual.iter().zip(&names).map(|(m, name)| (m.1, &name[..])));
                    all.extend(rule.others.iter().map(|code| (&code[..], &code[..])));
                    choose(ui, id, value, u, &all, &mut one.value, true);
                }
                Kind::Choice(all) => {
                    let name = |c: &(&'static str, &'static str)| {
                        (c.0, if c.1.is_empty() { c.0 } else { tr(c.1) })
                    };
                    let all: Vec<_> = all.iter().map(name).collect();
                    choose(ui, id, value, u, &all, &mut one.value, false);
                }
            }
            if many > 1 {
                let (at_cross, tip) = (pos2(cross, place.center().y), tr("rule.remove"));
                let id = Id::new(("library-rule-remove", at));
                if queue::icon(ui, id, at_cross, u, drawing::CROSS, SECONDARY, tip).clicked {
                    gone = Some(at);
                }
            }
        }

        let mut foot = row(many + 1);
        if note {
            let at = pos2(foot.left() + 0.3 * u, foot.top() + 0.9 * u);
            let text = tr("rule.same_play");
            queue::line(
                ui.painter(),
                at,
                foot.right(),
                Label::new(1.4 * u, SECONDARY),
                text,
            );
            foot = foot.translate(vec2(0., 2.6 * u));
        }
        let bold = Label::new(1.7 * u, TEXT).bold();
        let width = |name: &str| bold.measure(&ctx, name).x + 3.4 * u;
        let (save, cancel, add) = (tr("lib.save"), tr("lib.cancel"), tr("rule.add"));
        let right = foot.with_min_x(foot.right() - width(save));
        let left = foot
            .with_min_x(right.left() - 0.8 * u - width(cancel))
            .with_max_x(right.left() - 0.8 * u);
        let more = foot.with_max_x(foot.left() + width(add));
        let query = rule.query();
        let ready = query.is_some();
        let button = Button::new(save, Look::Primary).enabled(ready);
        let saved = button
            .show(ui, Id::new("library-rule-save"), right, u)
            .clicked;
        let leave = Button::new(cancel, Look::Normal)
            .show(ui, Id::new("library-rule-no"), left, u)
            .clicked;
        let button = Button::new(add, Look::Normal).enabled(many < MOST);
        let added = button.show(ui, Id::new("library-rule-add"), more, u);
        if let Some(at) = gone {
            rule.list.remove(at);
        }
        if added.clicked {
            rule.list.push(Condition::default());
        }
        let entered =
            ui.input(|i| i.key_pressed(Key::Enter)) && self.typing && !Select::is_open(&ctx);
        let bottom = whole.bottom();
        if let Some(query) = query.filter(|_| saved || entered) {
            let ask = match rule.node {
                0 => {
                    self.christen = true;
                    let name = items::free_name(facts.nodes, None, tr("lib.new_smart_name"));
                    Ask::Edit(Edit::CreateSmart { name, query }, String::new())
                }
                node => Ask::Edit(Edit::SetQuery(node, query), String::new()),
            };
            return (bottom, Some(ask));
        }
        if !leave {
            self.rule = Some(rule);
        }
        (bottom, None)
    }
}
