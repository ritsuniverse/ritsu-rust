//! What a right click offers, and the choice of a collection.
use super::*;
use ritsu_framework::ui::kit::Entry;

/// What the open menu is about.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Subject {
    /// A collection to create.
    New,
    Node(u64),
    Delete(u64),
    FromSong(u64, usize),
    Items(Vec<Item>),
    /// Where these difficulties are, and where they can go.
    Collections(Vec<usize>),
}

fn owner() -> Id {
    Id::new("library-menu")
}

impl Shelf {
    pub(super) fn ask(&mut self, ctx: &Context, subject: Subject, at: Pos2) {
        self.menu = Some(subject);
        Menu::open(ctx, owner(), at);
    }

    pub(super) fn menus(&mut self, ui: &Ui, u: f32, facts: &Facts<'_>) -> Option<Ask> {
        let subject = self.menu.clone()?;
        if !Menu::is_open(ui.ctx()) {
            self.menu = None;
            return None;
        }
        // Another menu than this one, of the bar for example, keeps the pointer.
        let at = ui.input(|i| i.pointer.latest_pos()).unwrap_or_default();
        match subject {
            Subject::New => {
                let entries = [
                    Entry::new(tr("lib.new_collection"), drawing::NOTE),
                    Entry::new(tr("lib.new_smart"), drawing::SMART),
                ];
                match Menu::show(ui, owner(), u, &entries)? {
                    0 => return Some(self.new_folder(facts, None)),
                    _ => {
                        self.rule = Some(rule::Rule::new());
                    }
                }
                None
            }
            Subject::Node(id) => self.node_menu(ui, u, facts, id, at),
            Subject::FromSong(id, row) => {
                let node = facts.node(id)?;
                if facts.busy
                    || facts.song != row
                    || node.query.is_some()
                    || self.node() != Some(id)
                {
                    return None;
                }
                let map = facts.maps.get(row)?;
                let set = self.sets.rows(Item::Set(self.sets.of(row)?));
                let here = if node.parent.is_some() {
                    &node.own
                } else {
                    &node.maps
                };
                let title = format!("{} · {}", map.title, map.version);
                let mut entries = vec![
                    Entry::new(tr("lib.add_difficulty"), drawing::NOTE)
                        .checked(here.contains(&row)),
                ];
                if set.len() > 1 {
                    entries.push(
                        Entry::new(tr("lib.add_set"), drawing::FOLDER)
                            .checked(set.iter().all(|i| here.contains(i))),
                    );
                }
                let chosen = Menu::titled(ui, owner(), u, &title, &entries)?;
                let source = if chosen == 0 {
                    std::slice::from_ref(&row)
                } else {
                    set
                };
                let missing: Vec<_> = source
                    .iter()
                    .copied()
                    .filter(|i| !here.contains(i))
                    .collect();
                if missing.is_empty() {
                    return None;
                }
                Some(Ask::Edit(
                    Edit::Put(id, missing),
                    fill("lib.said_in", &[("name", &facts.path(node))]),
                ))
            }
            Subject::Delete(id) => {
                let node = facts.node(id)?;
                let up = node.parent.and_then(|id| facts.node(id));
                let inner = up.is_some_and(|up| up.parent.is_some());
                let keep = if inner {
                    tr("lib.delete_up")
                } else {
                    tr("lib.delete_keep")
                };
                let entries = [
                    Entry::new(keep, drawing::FOLDER),
                    Entry::new(tr("lib.delete_all"), drawing::TRASH).danger(),
                ];
                let edit = match Menu::show(ui, owner(), u, &entries)? {
                    0 => Edit::Dissolve(id),
                    _ => Edit::Delete(id),
                };
                self.leave(facts, node);
                Some(Ask::Edit(edit, tr("lib.said_folder").into()))
            }
            Subject::Items(items) => self.items_menu(ui, u, facts, items, at),
            Subject::Collections(rows) => self.choice(ui, u, facts, rows),
        }
    }

    fn node_menu(&mut self, ui: &Ui, u: f32, facts: &Facts<'_>, id: u64, at: Pos2) -> Option<Ask> {
        let node = facts.node(id)?;
        #[derive(Clone, Copy)]
        enum Do {
            Rename,
            Rule,
            Folder,
            Queue,
            Delete,
        }
        let mut entries = vec![(Entry::new(tr("lib.rename"), drawing::PENCIL), Do::Rename)];
        if node.query.is_some() {
            entries.push((Entry::new(tr("lib.edit_rule"), drawing::SLIDERS), Do::Rule));
        } else {
            let name = if node.parent.is_some() {
                tr("lib.new_subfolder")
            } else {
                tr("lib.new_folder")
            };
            entries.push((Entry::new(name, drawing::FOLDER), Do::Folder));
        }
        let rows: Vec<_> = node.maps.iter().copied().collect();
        let rows: Vec<_> = rows
            .into_iter()
            .filter(|row| self.sets.of(*row).is_some())
            .collect();
        if !rows.is_empty() {
            entries.push((Entry::new(tr("lib.add_queue"), drawing::QUEUE), Do::Queue));
        }
        let name = if node.parent.is_some() {
            tr("lib.delete_folder")
        } else {
            tr("lib.delete_collection")
        };
        entries.push((Entry::new(name, drawing::TRASH).danger(), Do::Delete));
        let lines: Vec<_> = entries.iter().map(|entry| entry.0).collect();
        let chosen = Menu::show(ui, owner(), u, &lines)?;
        match entries[chosen].1 {
            Do::Rename => {
                if self.node() != Some(id) {
                    self.go(Place::Node(id));
                }
                self.rename(id);
                None
            }
            Do::Rule => {
                if self.node() != Some(id) {
                    self.go(Place::Node(id));
                }
                let query = node.query.as_deref().unwrap_or_default();
                self.rule = Some(rule::Rule::edit(id, query));
                None
            }
            Do::Folder => Some(self.new_folder(facts, Some(id))),
            Do::Queue => Some(Ask::Queue(rows)),
            Do::Delete => self.delete(ui.ctx(), facts, node, at),
        }
    }

    fn items_menu(
        &mut self,
        ui: &Ui,
        u: f32,
        facts: &Facts<'_>,
        items: Vec<Item>,
        at: Pos2,
    ) -> Option<Ask> {
        let first = *items.first()?;
        let far = self.remote(&items);
        let near = self.every(&items);
        enum Do {
            Ask(Ask),
            Collections,
        }
        let many = items.len();
        let mut entries: Vec<(String, drawing::Drawing, u8, Do)> = vec![];
        let mut add = |name: String, icon, kind: u8, what| entries.push((name, icon, kind, what));
        if !far.is_empty() {
            let name = if far.len() > 1 {
                count("get.download_many", far.len())
            } else {
                tr("get.download").to_owned()
            };
            add(name, drawing::DOWNLOAD, 0, Do::Ask(Ask::Download(far)));
        }
        let ear = self.media(first).filter(|_| many == 1);
        if let Some(media) = ear {
            let on = self.shop.ear == Some(media);
            let name = if on { tr("get.stop") } else { tr("get.listen") };
            add(name.to_owned(), drawing::PLAY, 0, Do::Ask(Ask::Listen(ear)));
        }
        if let Some(row) = self.one(first).filter(|_| !near.is_empty()) {
            add(
                tr("lib.show").into(),
                drawing::SHOW,
                0,
                Do::Ask(Ask::Show(row)),
            );
            add(
                tr("lib.play").into(),
                drawing::PLAY,
                0,
                Do::Ask(Ask::Play(row)),
            );
            if let Some(mods) = self.saved(facts, row).filter(|_| many == 1) {
                let mods = Do::Ask(Ask::Mods(mods.clone()));
                add(tr("lib.use_mods").into(), drawing::MODS, 0, mods);
            }
            let name = if many > 1 {
                count("lib.add_many", many)
            } else {
                tr("lib.add_queue").to_owned()
            };
            let played = self.played(&items);
            add(name, drawing::QUEUE, 1, Do::Ask(Ask::Queue(played)));
            add(
                tr("lib.collections_menu").into(),
                drawing::NOTE,
                0,
                Do::Collections,
            );
            // Only what is in this collection leaves it.
            let node = self.node().and_then(|id| facts.node(id));
            let here = node.is_some_and(|n| near.iter().all(|row| n.maps.contains(row)));
            if let Some(ask) = self.remove(facts, near.clone()).filter(|_| here) {
                let name = if node.is_some_and(|node| node.parent.is_some()) {
                    tr("lib.remove_folder")
                } else {
                    tr("lib.remove_collection")
                };
                add(name.into(), drawing::CROSS, 2, Do::Ask(ask));
            }
        }
        if self.get() && many == 1 {
            add(
                tr("get.similar").into(),
                drawing::OUTSIDE,
                1,
                Do::Ask(Ask::Similar),
            );
        }
        let lines: Vec<_> = entries
            .iter()
            .map(|(name, icon, kind, _)| match kind {
                0 => Entry::new(name, *icon),
                1 => Entry::new(name, *icon).apart(),
                _ => Entry::new(name, *icon).danger(),
            })
            .collect();
        let chosen = Menu::show(ui, owner(), u, &lines)?;
        drop(lines);
        match entries.swap_remove(chosen).3 {
            Do::Ask(ask) => Some(ask),
            Do::Collections => {
                self.ask(ui.ctx(), Subject::Collections(near), at);
                None
            }
        }
    }

    /// Every collection and folder, with a check on those that hold them all.
    fn choice(&mut self, ui: &Ui, u: f32, facts: &Facts<'_>, rows: Vec<usize>) -> Option<Ask> {
        let first = facts.maps.get(*rows.first()?)?;
        let nodes = facts.nodes.iter().filter(|node| node.query.is_none());
        let nodes: Vec<_> = nodes.collect();
        let holds = |node: &Row| {
            let here = if node.parent.is_some() {
                &node.own
            } else {
                &node.maps
            };
            rows.iter().all(|row| here.contains(row))
        };
        let mut entries: Vec<_> = nodes
            .iter()
            .map(|node| {
                let icon = if node.parent.is_some() {
                    drawing::FOLDER
                } else {
                    drawing::NOTE
                };
                Entry::new(&node.name, icon)
                    .level(node.depth.min(6) as u8)
                    .checked(holds(node))
            })
            .collect();
        let new = Entry::new(tr("lib.new_collection"), drawing::PLUS);
        entries.push(if nodes.is_empty() { new } else { new.apart() });
        let title = if rows.len() > 1 {
            count("lib.difficulties", rows.len())
        } else {
            format!("{} · {}", first.title, first.version)
        };
        let chosen = Menu::titled(ui, owner(), u, &title, &entries)?;
        let Some(node) = nodes.get(chosen) else {
            // Named at once in the Library.
            self.christen = true;
            let name = items::free_name(facts.nodes, None, tr("lib.new_collection"));
            let said = if self.open {
                String::new()
            } else {
                fill("lib.said_in", &[("name", &name)])
            };
            return Some(Ask::Edit(Edit::Gather(name, rows, None), said));
        };
        let path = facts.path(node);
        let name: &[(&str, &dyn std::fmt::Display)] = &[("name", &path)];
        Some(if holds(node) {
            Ask::Edit(Edit::Remove(node.id, rows), fill("lib.said_out", name))
        } else {
            Ask::Edit(Edit::Put(node.id, rows), fill("lib.said_in", name))
        })
    }
}
