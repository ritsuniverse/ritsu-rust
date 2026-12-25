//! Song Select collection manager, adapted from RitsuCollectionBrowser and RitsuFolderTree (MIT).
use super::*;
use crate::controls::{self, Icon};
use ritsu_contracts::{
    QueueAction,
    collections::{Edit, Row, Snapshot},
};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct Manager {
    open: bool,
    selected: Option<u64>,
    reveal: bool,
    collapsed: BTreeSet<u64>,
    // Deepest folder containing a map, indexed by root collection and difficulty.
    locations: std::collections::BTreeMap<(u64, usize), usize>,
    undo: bool,
    error: Option<String>,
    filter: String,
    draft: String,
    query: String,
    selection: Selection,
    prompt: Option<Prompt>,
    focus: bool,
    target: Option<(u32, usize)>,
    set: Vec<usize>,
}
#[derive(Clone, Copy)]
enum Prompt {
    New(Option<u64>),
    Smart,
    Query(u64),
    Rename(u64),
    Delete(u64),
}
enum Drag {
    Folder(u64),
    Map(usize),
}

#[derive(Default)]
struct Selection {
    members: BTreeSet<usize>,
    anchor: Option<usize>,
}

impl Selection {
    fn click(&mut self, maps: &BTreeSet<usize>, index: usize, toggle: bool, range: bool) {
        if range && let Some(anchor) = self.anchor.filter(|i| maps.contains(i)) {
            if !toggle {
                self.members.clear();
            }
            self.members
                .extend(maps.range(anchor.min(index)..=anchor.max(index)));
            return;
        }
        if !toggle {
            self.members.clear();
        }
        if !self.members.remove(&index) {
            self.members.insert(index);
        }
        self.anchor = Some(index);
    }

    fn items(&self, index: usize) -> Vec<usize> {
        if self.members.contains(&index) {
            self.members.iter().copied().collect()
        } else {
            vec![index]
        }
    }
}

fn locations(rows: &[Row]) -> std::collections::BTreeMap<(u64, usize), usize> {
    let mut result = std::collections::BTreeMap::new();
    let mut root = 0;
    for (pos, row) in rows.iter().enumerate() {
        if row.parent.is_none() {
            root = row.id;
        } else {
            for &i in &row.maps {
                result.insert((root, i), pos);
            }
        }
    }
    result
}

// The snapshot is in preorder. Reveal only ancestors of the requested node.
fn expand_path(rows: &[Row], collapsed: &mut BTreeSet<u64>, selected: Option<u64>) {
    let mut target = selected;
    for row in rows.iter().rev() {
        if Some(row.id) == target {
            target = row.parent;
            if let Some(parent) = target {
                collapsed.remove(&parent);
            } else {
                break;
            }
        }
    }
}

impl Client {
    pub fn open_collections(&mut self) {
        self.home = false;
        self.collections.open = true;
        self.collections.selection = Selection::default();
        if let Some(id) = self.search_index.current() {
            self.collections.selected = Some(id);
        }
        self.collections.filter.clear();
        self.collections.reveal = true;
    }
    pub(super) fn close_collections(&mut self) {
        self.collections.open = false;
    }
    pub fn collections_open(&self) -> bool {
        self.collections.open
    }
    pub fn set_collections(&mut self, snapshot: Snapshot) {
        let c = &mut self.collections;
        if snapshot.reset {
            *c = Manager::default();
        }
        c.undo = snapshot.can_undo;
        c.locations = locations(&snapshot.rows);
        c.reveal = true;
        if snapshot.error.is_some() {
            c.error = snapshot.error;
        }
        if !snapshot.rows.iter().any(|r| Some(r.id) == c.selected) {
            c.selected = snapshot.rows.first().map(|r| r.id);
            c.prompt = None;
        }
        c.selection = Selection::default();
        c.target = None;
        self.search_index.set_named(snapshot.rows, snapshot.reset);
    }
    pub fn collection_result(&mut self, result: Result<Option<u64>, String>) {
        let c = &mut self.collections;
        match result {
            Ok(id) => {
                c.error = None;
                c.prompt = None;
                if let Some(id) = id {
                    c.selected = Some(id);
                    c.filter.clear();
                    c.reveal = true;
                }
            }
            Err(error) => {
                c.error = Some(error);
                c.focus = true;
            }
        }
    }
    pub(super) fn collection_dialog(
        &mut self,
        ctx: &Context,
        view: &View<'_>,
        action: &mut Action,
    ) {
        let c = &mut self.collections;
        let rows = &self.search_index.named;
        let target = (view.library_revision as u32, view.selected);
        if c.target != Some(target) {
            c.target = Some(target);
            c.set.clear();
            if let Some(map) = view.maps.get(view.selected) {
                c.set.extend(
                    view.maps
                        .iter()
                        .enumerate()
                        .filter(|(_, m)| same_set(map, m))
                        .map(|(i, _)| i),
                );
            }
        }
        let mut apply = None;
        let modal = egui::Modal::new("collections".into()).show(ctx, |ui| {
            let size = (ctx.screen_rect().size() - vec2(48., 48.)).min(vec2(940., 630.));
            ui.set_width(size.x);
            ui.spacing_mut().button_padding = vec2(7., 5.);
            ui.spacing_mut().item_spacing = vec2(6., 5.);
            controls::heading(
                ui,
                "Manage collections",
                &format!(
                    "{} collections",
                    rows.iter().filter(|r| r.parent.is_none()).count()
                ),
                Icon::Library,
                PINK,
            );
            if let Some(msg) = &c.error {
                ui.colored_label(RED, msg);
            }
            if let Some(prompt) = c.prompt {
                c.editor(ui, prompt, &self.search_index, action);
                return;
            }
            if view.lazer_busy {
                ui.label("Reading library…");
                return;
            }
            if let Some(map) = view.maps.get(view.selected) {
                ui.add(
                    egui::Label::new(format!("{} — {} [{}]", map.artist, map.title, map.version))
                        .truncate(),
                );
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("+ Collection").clicked() {
                    c.begin(Prompt::New(None), "");
                }
                if ui
                    .button("+ Smart collection")
                    .on_hover_text("Save a search that updates with the library")
                    .clicked()
                {
                    c.begin(Prompt::Smart, "");
                    c.query.clone_from(&self.search);
                }
                if c.undo
                    && (ui.button("Undo").on_hover_text("Ctrl+Z").clicked()
                        || !ctx.wants_keyboard_input()
                            && ui.input(|i| i.modifiers.command && i.key_pressed(Key::Z)))
                {
                    *action = Action::Collection(Edit::Undo);
                }
                if ui.button("All beatmaps").clicked() {
                    apply = Some(None);
                }
                if ui.button("Close").clicked() {
                    c.open = false;
                }
            });
            let h = (size.y - 200.).max(95.);
            let mut draw = |ui: &mut Ui, tree: bool, height: f32| {
                ui.set_min_height(height);
                if tree {
                    c.tree(ui, rows, view.selected, action, height);
                } else if let Some(row) = rows.iter().find(|row| Some(row.id) == c.selected) {
                    if c.panel(ui, row, rows, view, action, height) {
                        apply = Some(Some(row.id));
                    }
                } else {
                    ui.label("Create a collection to save difficulties here.");
                }
            };
            if size.x >= 640. {
                ui.columns(2, |cols| {
                    draw(&mut cols[0], true, h);
                    draw(&mut cols[1], false, h);
                });
            } else {
                draw(ui, true, h * 0.5);
                draw(ui, false, h * 0.5);
            }
        });
        if modal.should_close() && c.prompt.take().is_none() {
            c.open = false;
        }
        if let Some(id) = apply {
            self.search_index.filter(id);
            c.open = false;
        }
        if let Action::Select(index) = action {
            if self.search_index.position(*index).is_none() {
                self.search.clear();
                self.search_index.show_all();
            }
            c.open = false;
        }
        if matches!(action, Action::Queue(_)) {
            c.open = false;
            self.open_queue();
        }
    }
}

fn same_set(a: &MapInfo, b: &MapInfo) -> bool {
    match (&a.catalogue.set_id, &b.catalogue.set_id) {
        (Some(a), Some(b)) => a == b,
        (None, None) => a.artist == b.artist && a.title == b.title && a.creator == b.creator,
        _ => false,
    }
}

impl Manager {
    fn begin(&mut self, prompt: Prompt, name: &str) {
        self.prompt = Some(prompt);
        self.draft = name.into();
        self.focus = true;
        self.error = None;
    }
    fn editor(
        &mut self,
        ui: &mut Ui,
        prompt: Prompt,
        index: &crate::library::SearchIndex,
        action: &mut Action,
    ) {
        let mut submit = false;
        if let Prompt::Delete(id) = prompt {
            if let Some(row) = index.named.iter().find(|r| r.id == id) {
                ui.label(format!("Delete “{}” and all nested folders?", row.path));
                ui.label(if row.parent.is_some() {
                    "Difficulties stay in the collection."
                } else {
                    "Beatmap files stay on disk."
                });
                if ui.button(RichText::new("Delete").color(RED)).clicked() {
                    *action = Action::Collection(Edit::Delete(id));
                }
            }
        } else {
            ui.label(match prompt {
                Prompt::Smart => "New smart collection",
                Prompt::Query(_) => "Edit smart collection",
                Prompt::New(None) => "New collection",
                Prompt::New(Some(_)) => "New folder",
                _ => "Rename",
            });
            let mut field = |response: egui::Response| {
                if std::mem::take(&mut self.focus) {
                    response.request_focus();
                }
                submit |=
                    response.lost_focus() && response.ctx.input(|i| i.key_pressed(Key::Enter));
            };
            if !matches!(prompt, Prompt::Query(_)) {
                field(
                    ui.add(
                        egui::TextEdit::singleline(&mut self.draft)
                            .hint_text("Name")
                            .char_limit(80),
                    ),
                );
            }
            if matches!(prompt, Prompt::Smart | Prompt::Query(_)) {
                ui.label("Search the whole library. Matches update automatically.");
                if index.saved_queries().next().is_some() {
                    egui::ComboBox::from_id_salt("smart_source")
                        .selected_text("Use pinned or favourite search")
                        .width(ui.available_width())
                        .show_ui(ui, |ui| {
                            for saved in index.saved_queries() {
                                if ui
                                    .add(
                                        egui::Button::new(saved)
                                            .truncate()
                                            .selected(self.query == saved),
                                    )
                                    .on_hover_text(saved)
                                    .clicked()
                                {
                                    self.query = saved.to_owned();
                                    ui.close_menu();
                                }
                            }
                        });
                }
                field(
                    ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .hint_text("Search, e.g. stars>=4 played=no")
                            .char_limit(1024)
                            .desired_width(ui.available_width()),
                    ),
                );
            }
            submit |= ui.button("Save").clicked();
        }
        if submit {
            *action = Action::Collection(match prompt {
                Prompt::New(parent) => Edit::Create(parent, self.draft.clone()),
                Prompt::Smart => Edit::CreateSmart {
                    name: self.draft.clone(),
                    query: self.query.clone(),
                },
                Prompt::Query(id) => Edit::SetQuery(id, self.query.clone()),
                Prompt::Rename(id) => Edit::Rename(id, self.draft.clone()),
                Prompt::Delete(_) => unreachable!(),
            });
        }
        if ui.button("Cancel").clicked() {
            self.prompt = None;
            self.error = None;
        }
    }
    fn tree(&mut self, ui: &mut Ui, rows: &[Row], selected: usize, action: &mut Action, h: f32) {
        ui.add(
            egui::TextEdit::singleline(&mut self.filter)
                .hint_text("Find collection or folder")
                .desired_width(ui.available_width()),
        );
        let filter = self.filter.to_lowercase();
        egui::ScrollArea::vertical()
            .id_salt("tree")
            .max_height((h - 32.).max(46.))
            .show(ui, |ui| {
                if self.reveal {
                    expand_path(rows, &mut self.collapsed, self.selected);
                }
                let mut hidden_below = None;
                for (pos, row) in rows.iter().enumerate() {
                    if filter.is_empty() {
                        if hidden_below.is_some_and(|depth| row.depth > depth) {
                            continue;
                        }
                        hidden_below = self.collapsed.contains(&row.id).then_some(row.depth);
                    } else if !row.path.to_lowercase().contains(&filter) {
                        continue;
                    }
                    let branch = rows
                        .get(pos + 1)
                        .is_some_and(|next| next.parent == Some(row.id));
                    let id = row.id;
                    let active = self.selected == Some(id);
                    let contains = row.maps.contains(&selected);
                    let whole =
                        !self.set.is_empty() && self.set.iter().all(|i| row.maps.contains(i));
                    ui.push_id(id, |ui| {
                        ui.horizontal(|ui| {
                            ui.add_space(row.depth.min(6) as f32 * 7.);
                            if branch && filter.is_empty() {
                                let closed = self.collapsed.contains(&id);
                                if ui
                                    .small_button(if closed { "⏵" } else { "⏷" })
                                    .on_hover_text(if closed {
                                        "Expand folder"
                                    } else {
                                        "Collapse folder"
                                    })
                                    .clicked()
                                {
                                    if closed {
                                        self.collapsed.remove(&id);
                                    } else {
                                        self.collapsed.insert(id);
                                    }
                                }
                            } else {
                                ui.add_space(20.);
                            }
                            let name = format!(
                                "{}{}  ·  {}",
                                if row.query.is_some() { "Smart · " } else { "" },
                                row.name,
                                row.total
                            );
                            let color = if contains {
                                Color32::from_rgb(31, 58, 42)
                            } else {
                                SURFACE
                            };
                            let mut button = egui::Button::new(name)
                                .fill(color)
                                .truncate()
                                .sense(Sense::click_and_drag());
                            if active {
                                button = button.stroke(egui::Stroke::new(1_f32, PINK));
                            }
                            let resp = ui
                                .add_sized([(ui.available_width() - 100.).max(40.), 32.], button)
                                .on_hover_text(&row.path);
                            if resp.clicked() {
                                self.selection = Selection::default();
                                self.selected = Some(id);
                            }
                            if active && std::mem::take(&mut self.reveal) {
                                resp.scroll_to_me(Some(egui::Align::Center));
                            }
                            if resp.double_clicked() {
                                self.begin(Prompt::Rename(id), &row.name);
                            }
                            if row.parent.is_some() {
                                resp.dnd_set_drag_payload(Drag::Folder(id));
                            }
                            resp.context_menu(|ui| self.commands(ui, row, action));
                            if row.query.is_some() {
                                return;
                            }
                            if resp.dnd_hover_payload::<Drag>().is_some() {
                                ui.painter().rect_stroke(
                                    resp.rect,
                                    2.,
                                    (2., PINK),
                                    egui::StrokeKind::Inside,
                                );
                            }
                            if let Some(payload) = resp.dnd_release_payload::<Drag>() {
                                *action = Action::Collection(match *payload {
                                    Drag::Folder(from) => Edit::MoveFolder(from, id),
                                    Drag::Map(index) => {
                                        let Some(source) = self.selected else { return };
                                        let maps = self.selection.items(index);
                                        if ui.input(|i| i.modifiers.command)
                                            && rows
                                                .iter()
                                                .any(|r| r.id == source && r.query.is_none())
                                        {
                                            Edit::MoveMembers {
                                                source,
                                                target: id,
                                                maps,
                                            }
                                        } else {
                                            Edit::Put(id, maps)
                                        }
                                    }
                                });
                            }
                            if !self.set.is_empty() {
                                let toggle = |remove, items| {
                                    Action::Collection(if remove {
                                        Edit::Remove(id, items)
                                    } else {
                                        Edit::Put(id, items)
                                    })
                                };
                                if ui
                                    .button(if contains { "−" } else { "+" })
                                    .on_hover_text(if contains {
                                        "Remove difficulty from collection"
                                    } else {
                                        "Add difficulty"
                                    })
                                    .clicked()
                                {
                                    *action = toggle(contains, vec![selected]);
                                }
                                if ui
                                    .button(if whole { "− Set" } else { "+ Set" })
                                    .on_hover_text(if whole {
                                        "Remove set from collection"
                                    } else {
                                        "Add entire set"
                                    })
                                    .clicked()
                                {
                                    *action = toggle(
                                        whole,
                                        self.set
                                            .iter()
                                            .copied()
                                            .filter(|i| whole || !row.maps.contains(i))
                                            .collect(),
                                    );
                                }
                            }
                        })
                    });
                }
            });
    }
    fn commands(&mut self, ui: &mut Ui, row: &Row, action: &mut Action) {
        if let Some(query) = &row.query {
            if ui.button("Edit search").clicked() {
                self.begin(Prompt::Query(row.id), "");
                self.query.clone_from(query);
            }
        } else if ui.button("+ Folder").clicked() {
            self.begin(Prompt::New(Some(row.id)), "");
        }
        if ui.button("Rename").clicked() {
            self.begin(Prompt::Rename(row.id), &row.name);
        }
        if ui.button(RichText::new("Delete").color(RED)).clicked() {
            self.begin(Prompt::Delete(row.id), "");
        }
        if !row.maps.is_empty() && ui.button("Add to queue").clicked() {
            *action = Action::Queue(QueueAction::AddMany(row.maps.iter().copied().collect()));
        }
    }
    fn panel(
        &mut self,
        ui: &mut Ui,
        row: &Row,
        rows: &[Row],
        view: &View<'_>,
        action: &mut Action,
        h: f32,
    ) -> bool {
        let mut apply = false;
        ui.add(
            egui::Label::new(
                RichText::new(format!(
                    "{}  ·  {} / {} maps",
                    row.path,
                    row.maps.len(),
                    row.total
                ))
                .color(PINK),
            )
            .truncate(),
        );
        ui.horizontal_wrapped(|ui| {
            apply = ui.button("Filter").clicked();
            self.commands(ui, row, action);
        });
        self.selection.members.retain(|i| row.maps.contains(i));
        if let Some(query) = &row.query {
            ui.add(egui::Label::new(format!("Search · {query}")).truncate())
                .on_hover_text(query);
        }
        if row.maps.is_empty() {
            ui.label(if row.query.is_some() {
                "No difficulties match this search."
            } else if row.total == 0 {
                "Use + to add the current difficulty."
            } else {
                "No members available in this library."
            });
        }
        if !row.maps.is_empty() {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Select all").clicked()
                    || !ui.ctx().wants_keyboard_input()
                        && ui.input(|i| i.modifiers.command && i.key_pressed(Key::A))
                {
                    self.selection.members.clone_from(&row.maps);
                }
                let selected = &self.selection.members;
                if !selected.is_empty() {
                    ui.label(format!("{} selected", selected.len()));
                    if ui.button("Queue").clicked() {
                        *action =
                            Action::Queue(QueueAction::AddMany(selected.iter().copied().collect()));
                    }
                    if row.query.is_none()
                        && ui.button(RichText::new("Remove").color(RED)).clicked()
                    {
                        *action = Action::Collection(Edit::Remove(
                            row.id,
                            selected.iter().copied().collect(),
                        ));
                    }
                    if ui.button("Clear").clicked() {
                        self.selection = Selection::default();
                    }
                }
            });
        }
        let root = rows
            .iter()
            .take_while(|r| r.id != row.id)
            .filter(|r| r.parent.is_none())
            .last()
            .map_or(row.id, |r| if row.parent.is_none() { row.id } else { r.id });
        let maps: Vec<_> = row.maps.iter().copied().collect();
        egui::ScrollArea::vertical()
            .id_salt(("members", row.id))
            .max_height((h - if row.query.is_some() { 156. } else { 132. }).max(45.))
            .show_rows(ui, 50., maps.len(), |ui, range| {
                for &i in &maps[range] {
                    let Some(map) = view.maps.get(i) else {
                        continue;
                    };
                    ui.horizontal(|ui| {
                        let folder = self.locations.get(&(root, i)).map(|&pos| &rows[pos]).filter(|r| r.id != row.id);
                        let stars = map.difficulty.map_or_else(String::new, |d| format!("{:.2}★ · ", d.stars));
                        let label = format!("{} — {}\n{}[{}] · {}", map.artist, map.title, stars, map.version, duration(map.duration_ms));
                        let mut button = egui::Button::new(label)
                            .truncate()
                            .sense(Sense::click_and_drag());
                        if self.selection.members.contains(&i) {
                            button = button.fill(Color32::from_rgb(42,40,56)).stroke(egui::Stroke::new(1_f32, PINK));
                        }
                        let badge = if folder.is_some() { (ui.available_width() * 0.26).min(100.) } else { 0. };
                        let resp = ui.add_sized([(ui.available_width() - 38. - badge).max(40.), 50.], button)
                            .on_hover_text(
                                if row.query.is_some() {
                                    "Ctrl / Shift to select · Double-click to open · Drag to copy to a collection"
                                } else {
                                    "Ctrl / Shift to select · Double-click to open · Drag to move within a collection or copy to another · Ctrl-drag to move"
                                },
                            );
                        resp.dnd_set_drag_payload(Drag::Map(i));
                        if resp.double_clicked() {
                            *action = Action::Select(i);
                        } else if resp.clicked() {
                            let modifiers = ui.input(|input| input.modifiers);
                            self.selection
                                .click(&row.maps, i, modifiers.command, modifiers.shift);
                        }
                        resp.context_menu(|ui| {
                            if ui.button("Go to difficulty").clicked() {
                                *action = Action::Select(i);
                            }
                            if ui.button("Add to queue").clicked() {
                                *action =
                                    Action::Queue(QueueAction::AddMany(self.selection.items(i)));
                            }
                            if row.query.is_none() && ui.button("Remove from collection").clicked()
                            {
                                *action = Action::Collection(Edit::Remove(
                                    row.id,
                                    self.selection.items(i),
                                ));
                            }
                        });
                        if let Some(folder) = folder
                            && ui.add_sized([(badge - 6.).max(20.), 24.], egui::Button::new(&folder.name).truncate())
                                .on_hover_text(&folder.path).clicked() {
                                self.selected = Some(folder.id);
                                self.selection = Selection::default();
                                self.filter.clear();
                                self.reveal = true;
                        }
                        if row.query.is_none()
                            && ui
                                .button("×")
                                .on_hover_text("Remove from collection")
                                .clicked()
                        {
                            *action =
                                Action::Collection(Edit::Remove(row.id, self.selection.items(i)));
                        }
                    });
                }
            });
        apply
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_tags_respect_distinct_roots_and_expand_only_the_selected_path() {
        let rows: Vec<_> = [
            (1, None),
            (2, Some(1)),
            (3, Some(2)),
            (4, None),
            (5, Some(4)),
        ]
        .into_iter()
        .map(|(id, parent)| Row {
            id,
            parent,
            maps: BTreeSet::from([9]),
            ..Row::default()
        })
        .collect();
        let tags = locations(&rows);
        assert_eq!(rows[tags[&(1, 9)]].id, 3);
        assert_eq!(rows[tags[&(4, 9)]].id, 5);
        let mut closed = BTreeSet::from([1, 2, 3, 4]);
        expand_path(&rows, &mut closed, Some(3));
        assert_eq!(closed, BTreeSet::from([3, 4]));
    }

    #[test]
    fn collection_selection_respects_ranges_and_individual_actions() {
        let mut selection = Selection::default();
        let maps = BTreeSet::from([1, 3, 5, 6, 9]);
        selection.click(&maps, 6, false, false);
        selection.click(&maps, 1, false, true);
        assert_eq!(selection.items(3), [1, 3, 5, 6]);
        assert_eq!(selection.items(9), [9]);
        selection.click(&maps, 3, true, false);
        assert_eq!(selection.items(1), [1, 5, 6]);
        selection.click(&maps, 9, true, true);
        assert_eq!(selection.members, maps);
        selection.click(&maps, 3, false, false);
        assert_eq!(selection.members, BTreeSet::from([3]));
    }

    #[test]
    fn smart_collections_follow_library_and_query_revisions() {
        let map = |title: &str| MapInfo {
            catalogue: Default::default(),
            source: String::new(),
            title: title.into(),
            artist: "Example".into(),
            version: "Hard".into(),
            creator: "Mapper".into(),
            duration_ms: 1000.,
            count: 20,
            best: 0,
            difficulty: None,
            favorite: false,
        };
        let mut maps = [map("A"), map("X")];
        let mut index = crate::library::SearchIndex::default();
        let smart = |query: &str| {
            vec![Row {
                id: 8,
                query: Some(query.into()),
                ..Default::default()
            }]
        };
        index.set_named(smart("artist:EXAMPLE played=no"), true);
        index.filter(Some(8));
        index.update(&maps, 1, "title:X");
        assert_eq!(index.matches, [1]);
        assert_eq!(index.named[0].total, 2);
        maps[1].best = 5;
        index.update(&maps, 2, "");
        assert_eq!(index.matches, [0]);
        index.set_named(smart("played=yes"), false);
        index.update(&maps, 2, "");
        assert_eq!(index.matches, [1]);
    }
}
