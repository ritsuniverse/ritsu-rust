//! Where the beatmaps are: what is installed, then the collections and their
//! folders. Everything can be dropped there.
use super::*;
use drag::{Drag, What};
use egui::{Align2, PointerButton, Sense};
use menus::Subject;
use ritsu_framework::ui::{
    Label, Panel, Region,
    kit::{self, Scroll},
    motion, press, press_with,
};

const ROW: f32 = 4.2;
const STEP: f32 = 4.4;
const DROP: Color32 = Color32::from_rgb(61, 34, 53);
pub(super) const HELD: Color32 = Color32::from_rgb(159, 230, 182);

struct Node<'a> {
    place: Place,
    name: &'a str,
    icon: drawing::Drawing,
    count: usize,
    depth: usize,
    /// Whether what it holds shows, when it holds folders.
    open: Option<bool>,
    held: bool,
    tip: &'a str,
}

impl Shelf {
    /// Over the catalogues, it only comes while a beatmap is dragged.
    pub(super) fn tree_place(&self, ctx: &Context, frame: &Frame) -> Option<Rect> {
        let wanted = self.get() && self.drag.is_some();
        let out = motion::toggle(ctx, Id::new("library-tree-out"), wanted, 0.18);
        let hidden = frame.tree.width() * 1.05 * (1. - motion::out_quint(out));
        (out > 0.).then(|| frame.tree.translate(vec2(-hidden, 0.)))
    }

    pub(super) fn tree(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        u: f32,
        facts: &Facts<'_>,
    ) -> Option<Ask> {
        let mut back = Panel::new(BACKGROUND);
        if self.get() {
            back = back.shadow(vec2(0., 0.), 4. * u, Color32::from_black_alpha(204));
        }
        back.paint(ui.painter(), Region::new(area));
        spot::mark(ui.ctx(), "library.tree", area, Form::Upright);
        let nodes = self.nodes(facts);
        let titles = if self.get() { 1. } else { 2. };
        let content = (nodes.len() as f32 * STEP + titles * STEP + 3.) * u;
        let id = Id::new("library-tree");
        let view = area.shrink2(vec2(0., u));
        let mut scroll = Scroll::load(ui, id);
        // Near an edge while something is dragged.
        if self.drag.is_some()
            && let Some(at) = ui.input(|i| i.pointer.latest_pos())
            && area.contains(at)
        {
            let edge = 5. * u;
            let push = f32::from(at.y > area.bottom() - edge) - f32::from(at.y < area.top() + edge);
            if push != 0. && content > view.height() {
                let dt = ui.input(|i| i.stable_dt).min(0.05);
                let most = content - view.height();
                scroll.set((scroll.offset() + push * 42. * u * dt).clamp(0., most));
                ui.ctx().request_repaint();
            }
        }
        scroll.update(ui, id, view, content, u);
        let mut ui = inside(ui, view);
        let ui = &mut ui;
        let mut ask = None;
        let mut top = view.top() - scroll.offset();
        let title = Label::new(1.4 * u, SECONDARY).weight(800);
        let heading = |ui: &Ui, top: &mut f32, name: &str| {
            let at = pos2(area.left() + 2.2 * u, *top + 2.55 * u);
            title.at(ui.painter(), at, Align2::LEFT_CENTER, name);
            *top += STEP * u;
        };
        let row = |shelf: &mut Self, ui: &Ui, top: &mut f32, node: &Node<'_>| {
            let rect = Rect::from_min_size(
                pos2(area.left() + u, *top),
                vec2(area.width() - 2. * u, ROW * u),
            );
            *top += STEP * u;
            if rect.bottom() > view.top() && rect.top() < view.bottom() {
                shelf.node_row(ui, rect, u, node);
            }
        };
        let (first, nodes) = nodes.split_at(usize::from(!self.get()));
        for node in first {
            heading(ui, &mut top, tr("lib.library"));
            row(self, ui, &mut top, node);
        }
        let at = pos2(area.right() - 2.5 * u, top + 2.4 * u);
        heading(ui, &mut top, tr("lib.collections"));
        let id_new = Id::new("library-new");
        let tip = tr("lib.new_tip");
        let hit = queue::icon(ui, id_new, at, u, drawing::PLUS, SECONDARY, tip);
        if hit.clicked {
            ask = Some(self.new_folder(facts, None));
        }
        if hit.secondary {
            self.ask(ui.ctx(), Subject::New, at + vec2(0., 1.8 * u));
        }
        for node in nodes {
            row(self, ui, &mut top, node);
        }
        // The plus alone would say little.
        if nodes.is_empty() {
            let label = Label::new(1.4 * u, SECONDARY);
            let mut at = pos2(area.left() + 2.2 * u, top + 1.4 * u);
            for line in label.lines(ui.ctx(), tr("lib.no_collection"), area.width() - 4.4 * u) {
                label.at(ui.painter(), at, Align2::LEFT_CENTER, &line);
                at.y += 1.9 * u;
            }
        }
        scroll.save(ui, id);
        ask
    }

    fn nodes<'a>(&self, facts: &'a Facts<'_>) -> Vec<Node<'a>> {
        let mut list = vec![];
        if !self.get() {
            list.push(Node {
                place: Place::Installed,
                name: tr("lib.installed"),
                icon: drawing::LIST,
                count: self.sets.list.len(),
                depth: 0,
                open: None,
                held: false,
                tip: "",
            });
        }
        let alone = self.picked.single().map(|item| self.every(&[item]));
        let mut hidden = None;
        for (at, row) in facts.nodes.iter().enumerate() {
            if hidden.is_some_and(|depth| row.depth > depth) {
                continue;
            }
            let shut = self.folded.contains(&row.id);
            hidden = shut.then_some(row.depth);
            let holds = facts.nodes.get(at + 1);
            let holds = holds.is_some_and(|next| next.parent == Some(row.id));
            let held = alone
                .as_ref()
                .is_some_and(|rows| rows.iter().any(|r| row.maps.contains(r)));
            list.push(Node {
                place: Place::Node(row.id),
                name: &row.name,
                icon: match (&row.query, row.parent) {
                    (Some(_), _) => drawing::SMART,
                    (_, Some(_)) => drawing::FOLDER,
                    _ => drawing::NOTE,
                },
                count: self.counts.get(&row.id).copied().unwrap_or_default(),
                depth: row.depth,
                open: holds.then_some(!shut),
                held,
                tip: if row.query.is_some() {
                    tr("lib.smart_tip")
                } else {
                    ""
                },
            });
        }
        list
    }

    fn node_row(&mut self, ui: &Ui, rect: Rect, u: f32, node: &Node<'_>) {
        let Node {
            place, name, icon, ..
        } = *node;
        let id = Id::new(("library-node", place));
        let left = rect.left() + node.depth.min(8) as f32 * 1.6 * u;
        let p = ui.painter();
        let rounded = |fill| Panel::new(fill).rounded(0.7 * u);
        let fold = Rect::from_min_size(pos2(left, rect.top()), vec2(2.2 * u, rect.height()));
        let mut turn = false;
        if let (Some(open), Place::Node(_)) = (node.open, place) {
            let hit = press(ui, id.with("fold"), &rounded(SURFACE), fold);
            let ink = SECONDARY.lerp_to_gamma(TEXT, hit.hover);
            let turned = f32::from(!open);
            let angle = motion::animate(
                ui.ctx(),
                id.with("turn"),
                turned,
                0.,
                0.15,
                motion::out_quint,
            );
            // The same chevron as everywhere, from "down" to "right".
            let around = -0.25 * std::f32::consts::TAU * (1. + angle);
            drawing::BACK.paint(p, fold.center(), 1.5 * u, ink, around);
            hit.ring(p, rounded(SURFACE), fold, u);
            turn = hit.clicked;
        }
        let cell = rect.with_min_x(fold.right());
        let shape = rounded(SURFACE);
        let hit = press_with(ui, id, &shape, cell, Sense::click_and_drag());
        let current = self.place == place;
        let target = self.drag_accepts(place);
        let fill = if target {
            DROP
        } else if current {
            CONTROL
        } else {
            SURFACE.gamma_multiply(hit.hover)
        };
        let mut panel = rounded(fill);
        if current && !target {
            panel = panel.gradient(ritsu_framework::ui::Gradient::start(
                PINK,
                CONTROL,
                cell,
                0.4 * u,
            ));
        }
        if target {
            panel = panel.ring(0.2 * u, PINK);
        }
        panel.paint(p, Region::new(cell));
        let ink = if current { PINK } else { SECONDARY };
        icon.paint(p, super::left(cell, 1.95 * u), 1.9 * u, ink, 0.);
        let small = Label::new(1.4 * u, SECONDARY).tabular();
        let end = pos2(cell.right() - u, cell.center().y);
        let mut right = small
            .at(p, end, Align2::RIGHT_CENTER, &node.count.to_string())
            .left()
            - u;
        if node.held {
            let at = pos2(right - 0.8 * u, cell.center().y);
            drawing::CHECK.paint(p, at, 1.6 * u, HELD, 0.);
            right -= 2.4 * u;
        }
        let label = Label::new(1.65 * u, TEXT);
        queue::line(p, super::left(cell, 3.9 * u), right, label, name);
        hit.ring(p, shape, cell, u);
        kit::tip(ui, &hit, u, node.tip);

        let Place::Node(node_id) = place else {
            if hit.clicked {
                self.go(place);
            }
            return;
        };
        self.targets.push((cell, node_id));
        if hit.response.has_focus() {
            let open = node.open == Some(true);
            let key = if open {
                Key::ArrowLeft
            } else {
                Key::ArrowRight
            };
            turn |= node.open.is_some() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        }
        if turn && !self.folded.remove(&node_id) {
            self.folded.insert(node_id);
        }
        if hit.clicked && !self.get() {
            self.go(place);
        }
        if hit.secondary {
            let at = ui.input(|i| i.pointer.latest_pos());
            self.ask(
                ui.ctx(),
                Subject::Node(node_id),
                at.unwrap_or(cell.center()),
            );
        }
        // Collections stay where they are, their folders move.
        if node.depth > 0 && hit.response.drag_started_by(PointerButton::Primary) {
            self.drag = Some(Drag::new(What::Folder(node_id)));
            ui.ctx().request_repaint();
        }
    }
}
