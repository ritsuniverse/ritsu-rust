//! Beatmaps, difficulties and folders carried to a collection or to the queue.
use super::*;
use egui::{Align2, CursorIcon, LayerId, Order};
use ritsu_framework::ui::{
    Label, Panel, Region,
    cue::{self, Cue},
};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum What {
    Items(Vec<Item>),
    Folder(u64),
}

#[derive(Clone, Debug)]
pub(super) struct Drag {
    pub what: What,
    /// The node under the pointer accepts it.
    onto: Option<u64>,
}

/// What a drop would do, or why it does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fate {
    Queue,
    Move,
    Copy,
    /// The same, with Ctrl held.
    MoveAway,
    Add,
    Download,
    No(&'static str),
}

impl Drag {
    pub fn new(what: What) -> Self {
        Self { what, onto: None }
    }
}

impl Shelf {
    pub(super) fn drag_accepts(&self, place: Place) -> bool {
        let onto = self.drag.as_ref().and_then(|drag| drag.onto);
        onto.is_some_and(|id| place == Place::Node(id))
    }

    /// Dropping `what` on a collection or a folder.
    pub(super) fn fate(&self, facts: &Facts<'_>, what: &What, onto: u64, away: bool) -> Fate {
        let nodes = facts.nodes;
        let root = |id| items::root(nodes, id).map(|row| row.id);
        let Some(target) = facts.node(onto) else {
            return Fate::No("");
        };
        match what {
            What::Folder(id) => {
                let parent = facts.node(*id).and_then(|row| row.parent);
                if root(*id) != root(onto) {
                    Fate::No(tr("lib.no_other"))
                } else if items::inside(nodes, onto, *id) || parent == Some(onto) {
                    Fate::No(tr("lib.no_here"))
                } else {
                    Fate::Move
                }
            }
            What::Items(items) => {
                let here = self.node().and_then(|id| facts.node(id));
                if target.query.is_some() {
                    Fate::No(tr("lib.no_smart"))
                } else if self.node() == Some(onto) {
                    Fate::No(tr("lib.no_already"))
                } else if !self.remote(items).is_empty() {
                    Fate::Download
                } else if here.is_none_or(|here| here.query.is_some()) {
                    Fate::Add
                } else if self.node().and_then(root) == root(onto) {
                    Fate::Move
                } else if away {
                    Fate::MoveAway
                } else {
                    Fate::Copy
                }
            }
        }
    }

    /// At the end of the frame: the sentence by the pointer, and the drop.
    pub(super) fn drop(&mut self, ui: &Ui, u: f32, facts: &Facts<'_>, queue: bool) -> Option<Ask> {
        let ctx = ui.ctx();
        let mut drag = self.drag.take()?;
        let (at, down, away) = ctx.input(|i| {
            let pointer = &i.pointer;
            (
                pointer.latest_pos(),
                pointer.primary_down(),
                i.modifiers.command,
            )
        });
        if escape(ctx, Id::new("library-drag")) {
            return None;
        }
        let at = at?;
        let node = self
            .targets
            .iter()
            .rev()
            .find(|(rect, _)| rect.contains(at));
        let node = node.map(|(_, id)| *id);
        let over = queue || self.queue_spot.is_some_and(|rect| rect.contains(at));
        let fate = match (&drag.what, node) {
            (What::Items(items), _) if over => Some(if self.played(items).is_empty() {
                Fate::No(tr("lib.no_download"))
            } else {
                Fate::Queue
            }),
            (what, Some(id)) => Some(self.fate(facts, what, id, away)),
            _ => None,
        };
        let refused = matches!(fate, None | Some(Fate::No(_)));
        drag.onto = node.filter(|_| !over && !refused);
        if down {
            ctx.set_cursor_icon(CursorIcon::Grabbing);
            self.ghost(ctx, u, facts, &drag.what, at, fate);
            self.drag = Some(drag);
            return None;
        }
        let fate = fate?;
        cue::play(ctx, if refused { Cue::Off } else { Cue::Tick });
        if let Fate::No(why) = fate {
            // A folder put back where it was needs no word.
            self.said = None;
            return (!why.is_empty()).then(|| Ask::Say(why.into()));
        }
        self.let_go(facts, drag.what, node, fate)
    }

    fn let_go(
        &mut self,
        facts: &Facts<'_>,
        what: What,
        node: Option<u64>,
        fate: Fate,
    ) -> Option<Ask> {
        let items = match what {
            What::Folder(id) => {
                let onto = node?;
                self.folded.remove(&onto);
                return Some(Ask::Edit(Edit::MoveFolder(id, onto), String::new()));
            }
            What::Items(items) => items,
        };
        if fate == Fate::Queue {
            return Some(Ask::Queue(self.played(&items)));
        }
        let onto = node?;
        let name = &facts.node(onto)?.name;
        // A whole beatmap goes there, whatever its details show.
        let rows = items.iter().flat_map(|item| self.local(*item));
        let rows: Vec<_> = rows.copied().collect();
        let many = |key: &str| key.replace("{name}", name);
        match fate {
            Fate::Download => {
                let far = self.remote(&items);
                Some(Ask::Fetch(far, onto, rows))
            }
            Fate::Move | Fate::MoveAway => {
                let said = many(&count("lib.said_moved", rows.len()));
                let source = self.node()?;
                let edit = Edit::MoveMembers {
                    source,
                    target: onto,
                    maps: rows,
                };
                Some(Ask::Edit(edit, said))
            }
            _ => {
                let said = many(&count("lib.said_put", rows.len()));
                // The mods saved with a difficulty follow it.
                let saved = match rows[..] {
                    [row] => self.saved(facts, row).cloned(),
                    _ => None,
                };
                let edit = match saved {
                    Some(mods) => Edit::PutWith(onto, rows, mods),
                    None => Edit::Put(onto, rows),
                };
                Some(Ask::Edit(edit, said))
            }
        }
    }

    fn ghost(
        &self,
        ctx: &Context,
        u: f32,
        facts: &Facts<'_>,
        what: &What,
        at: Pos2,
        fate: Option<Fate>,
    ) {
        let (name, more) = match what {
            What::Folder(id) => match facts.node(*id) {
                Some(node) => (node.name.clone(), String::new()),
                None => return,
            },
            What::Items(items) => {
                let Some(first) = items.first().and_then(|item| self.info(facts, *item)) else {
                    return;
                };
                let more = if items.len() > 1 {
                    count("lib.more", items.len() - 1)
                } else {
                    first.version.unwrap_or_default().to_owned()
                };
                (first.title.to_owned(), more)
            }
        };
        let (text, ink) = match fate {
            None => ("", PINK),
            Some(Fate::No(why)) => (why, Color32::from_rgb(255, 184, 113)),
            Some(fate) => (
                match fate {
                    Fate::Queue => tr("lib.add_queue"),
                    Fate::Move => tr("lib.move_here"),
                    Fate::Copy => tr("lib.copy_here"),
                    Fate::MoveAway => tr("lib.move_away"),
                    Fate::Download => tr("lib.download_here"),
                    _ => tr("lib.add_here"),
                },
                PINK,
            ),
        };
        let title = Label::new(1.55 * u, TEXT).bold();
        let small = Label::new(1.4 * u, SECONDARY);
        let second = Label::new(1.55 * u, ink).bold();
        let most = 41.2 * u;
        let rest = small.measure(ctx, &more).x;
        let rest = if rest > 0. { rest + 0.8 * u } else { 0. };
        let first = title.measure(ctx, &name).x.min(most - rest);
        let width = (first + rest).max(second.measure(ctx, text).x).min(most);
        let lines = if text.is_empty() { 1. } else { 2. };
        let size = vec2(width + 2.8 * u, (1.6 + 2.2 * lines) * u);
        let screen = ctx.screen_rect().shrink(0.8 * u);
        let corner = (at + vec2(1.4, 1.4) * u).min(screen.max - size);
        let rect = Rect::from_min_size(corner, size);
        let p = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::new("library-ghost")));
        Panel::new(CONTROL)
            .rounded(0.8 * u)
            .shadow(vec2(0., u), 3. * u, Color32::from_black_alpha(187))
            .paint(&p, Region::new(rect));
        let start = rect.min + vec2(1.4, 1.9) * u;
        let right = queue::line(&p, start, start.x + first + 0.1 * u, title, &name);
        let after = pos2(right + 0.8 * u, start.y);
        small.at(&p, after, Align2::LEFT_CENTER, &more);
        second.at(&p, start + vec2(0., 2.2 * u), Align2::LEFT_CENTER, text);
    }
}
