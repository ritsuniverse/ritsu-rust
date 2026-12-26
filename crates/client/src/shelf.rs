//! The library, its collections and the catalogues of beatmaps: one screen with
//! a list, what it comes from on the left and what is selected on the right.
//! Follows RitsuCollectionBrowser, RitsuFolderTree (MIT) and the approved
//! preview. It never reads a file nor the network: desktop does.
mod details;
mod drag;
mod get;
mod head;
pub(crate) mod items;
mod menus;
mod rows;
pub(crate) use rows::picture;
mod rule;
pub(crate) mod shop;
#[cfg(test)]
pub(crate) mod tests;
mod tree;

use crate::{
    carousel::thumbnails,
    footer::{self, Tile},
    notices::Running,
    presentation::lazer,
    shortcuts::Command as Cmd,
    *,
};
use egui::{ColorImage, Id, Modifiers, Pos2, Rect, UiBuilder, pos2};
use items::{Item, Pick, Picked, Place, Sets, Sort};
use ritsu_contracts::{
    QueueAction,
    catalogue::{Download, Found, Health, Media, Request, Source},
    collections::{Edit, Row, Snapshot},
    picked::Picked as Mods,
    profiles::Ruleset,
    shelf::{Catalogue, Details, Look, Rows},
};
use ritsu_framework::ui::{
    colors::*,
    drawing, escape,
    kit::{Menu, Select},
    spot::{self, Form},
};
use ritsu_lang::{count, fill, tr};
use std::collections::{BTreeSet, HashMap};

/// A cover received from a catalogue, small enough to keep many.
pub struct Cover(ColorImage);
impl Cover {
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let reader = image::ImageReader::new(std::io::Cursor::new(bytes));
        let mut reader = reader.with_guessed_format().ok()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        limits.max_alloc = Some(64 << 20);
        reader.limits(limits);
        let image = reader.decode().ok()?.thumbnail(480, 240).into_rgba8();
        let size = [image.width() as usize, image.height() as usize];
        Some(Self(ColorImage::from_rgba_unmultiplied(size, &image)))
    }
}

/// Grade and accuracy of the best own play, by row.
pub(crate) type Best = HashMap<usize, (&'static str, f64)>;

/// What the screen shows without owning it.
struct Facts<'a> {
    maps: &'a [MapInfo],
    nodes: &'a [Row],
    best: &'a Best,
    look: Look,
    mode: Ruleset,
    running: &'a [Running],
    queued: usize,
    /// The last change can be taken back.
    undo: bool,
    linked: bool,
    busy: bool,
    /// A smart collection whose conditions are being changed, as it would be.
    live: Option<&'a Row>,
}

impl Facts<'_> {
    fn node(&self, id: u64) -> Option<&Row> {
        let live = self.live.filter(|row| row.id == id);
        live.or_else(|| self.nodes.iter().find(|row| row.id == id))
    }
    /// "Collection › Folder", up to the one asked.
    fn path(&self, node: &Row) -> String {
        let mut names = vec![node.name.as_str()];
        let mut at = node;
        while let Some(parent) = at.parent.and_then(|id| self.node(id)) {
            names.push(&parent.name);
            at = parent;
        }
        names.reverse();
        names.join(" › ")
    }
}

/// What the rest of the program has to do.
#[derive(Debug)]
enum Ask {
    /// With what to say once it is done.
    Edit(Edit, String),
    Show(usize),
    Play(usize),
    Mods(Mods),
    Queue(Vec<usize>),
    Download(Vec<u64>),
    /// The same into a collection, which also gets what is already here.
    Fetch(Vec<u64>, u64, Vec<usize>),
    Say(String),
    Similar,
    /// Another way to show the list.
    Settings,
    QueuePanel,
    /// To the extract of this set, or stop it.
    Listen(Option<Media>),
}

/// The name of a collection or a folder, being typed.
struct Naming {
    node: u64,
    text: String,
    fresh: bool,
}

/// What the list was made from.
#[derive(PartialEq, Clone)]
struct Stamp {
    place: Place,
    revision: u32,
    maps: usize,
    mode: Ruleset,
    /// Of the filters by mode and of the collections.
    generation: u64,
    text: String,
    sort: Sort,
    reverse: bool,
    deep: bool,
    /// The conditions being changed.
    rule: Option<String>,
}

/// The play that put a difficulty in a smart collection.
struct Reason {
    mods: String,
    accuracy: f64,
    misses: u32,
}

pub(crate) struct Shelf {
    open: bool,
    place: Place,
    /// The list to come back to from the catalogues.
    last: Place,
    /// The catalogues were opened from a list.
    inner: bool,
    text: String,
    sort: Sort,
    reverse: bool,
    deep: bool,
    list: Vec<Item>,
    stamp: Option<Stamp>,
    values: u64,
    refreshed: f64,
    pub(crate) sets: Sets,
    /// Difficulties that each node shows.
    counts: HashMap<u64, usize>,
    picked: Picked,
    /// The difficulty chosen in the details of a beatmap.
    row: Option<usize>,
    /// The player closed the details.
    shut: bool,
    folded: BTreeSet<u64>,
    naming: Option<Naming>,
    /// The conditions of a smart collection, being changed.
    rule: Option<rule::Rule>,
    /// Conditions to save although the player went elsewhere.
    kept: Option<Edit>,
    /// Why the difficulties of a smart collection are there.
    why: HashMap<usize, Reason>,
    /// Names the collection that desktop is about to create.
    christen: bool,
    said: Option<String>,
    menu: Option<menus::Subject>,
    drag: Option<drag::Drag>,
    /// Where a drag can end: the nodes, then the queue.
    targets: Vec<(Rect, u64)>,
    queue_spot: Option<Rect>,
    /// Back was pressed.
    gone: bool,
    /// Where the lines start, under their title and filters.
    head_end: f32,
    /// To bring into view, in the middle when it comes from elsewhere.
    reveal: Option<bool>,
    focus: bool,
    typing: bool,
    /// Of the details, when they were last drawn.
    tall: f32,
    /// Items on a line of cards.
    columns: usize,
    covers: thumbnails::Cache,
    pub(crate) shop: shop::Shop,
    undo: bool,
    seen: u64,
}

impl Default for Shelf {
    fn default() -> Self {
        Self {
            open: false,
            place: Place::Installed,
            last: Place::Installed,
            inner: false,
            text: String::new(),
            sort: Sort::Title,
            reverse: false,
            deep: true,
            list: vec![],
            stamp: None,
            values: 0,
            refreshed: 0.,
            sets: Sets::default(),
            counts: HashMap::new(),
            picked: Picked::default(),
            row: None,
            shut: false,
            folded: BTreeSet::new(),
            naming: None,
            rule: None,
            kept: None,
            why: HashMap::new(),
            christen: false,
            said: None,
            menu: None,
            drag: None,
            targets: vec![],
            queue_spot: None,
            gone: false,
            head_end: 0.,
            reveal: None,
            focus: false,
            typing: false,
            tall: 0.,
            columns: 1,
            covers: Default::default(),
            shop: Default::default(),
            undo: false,
            seen: 0,
        }
    }
}

impl Shelf {
    /// Another list, from its start.
    fn go(&mut self, place: Place) {
        if place == Place::Get && self.place != Place::Get {
            self.inner = self.open;
            self.shop.forget_failures();
        }
        if place != Place::Get {
            self.last = place;
            self.shop.ear = None;
        }
        let kept = self.rule.as_ref().and_then(rule::Rule::kept);
        self.kept = kept.or(self.kept.take());
        self.place = place;
        self.open = true;
        self.text.clear();
        self.picked.clear();
        self.row = None;
        self.naming = None;
        self.rule = None;
        self.drag = None;
        self.menu = None;
        self.stamp = None;
        self.reveal = Some(true);
    }
    /// The collection or the folder on the screen.
    pub(crate) fn node(&self) -> Option<u64> {
        if let Some(rule) = &self.rule {
            return Some(rule.node);
        }
        match self.place {
            Place::Node(id) => Some(id),
            _ => None,
        }
    }
    pub(crate) fn open(&self) -> bool {
        self.open
    }
    /// For the guide: whether something else was chosen.
    pub(crate) fn marked(&self) -> String {
        format!("{:?}", self.picked.items.first())
    }
    /// The difficulty that is selected alone.
    pub(crate) fn chosen(&self) -> Option<usize> {
        self.picked.single().and_then(|item| self.one(item))
    }
    fn get(&self) -> bool {
        self.place == Place::Get
    }
    fn close(&mut self) {
        self.open = false;
        self.shop.ear = None;
        self.naming = None;
        self.rule = None;
        self.drag = None;
        self.menu = None;
    }

    /// The difficulties of a line that the library has.
    fn local(&self, item: Item) -> &[usize] {
        match item {
            Item::Online(id) => {
                let set = self.shop.sets.iter().find(|set| set.id == id);
                let known = set.and_then(|set| self.sets.installed(set));
                known.map_or(&[], |set| &self.sets.list[set])
            }
            other => self.sets.rows(other),
        }
    }
    /// The one meant by a line alone.
    fn one(&self, item: Item) -> Option<usize> {
        let rows = self.local(item);
        let chosen = self.row.filter(|row| rows.contains(row));
        chosen.or_else(|| items::usual(rows))
    }
    /// Every difficulty of these lines. Alone, the one the player chose.
    fn every(&self, items: &[Item]) -> Vec<usize> {
        if let [item] = items
            && let Some(row) = self.row.filter(|row| self.local(*item).contains(row))
        {
            return vec![row];
        }
        let rows = items.iter().flat_map(|item| self.local(*item));
        rows.copied().collect()
    }
    /// One for each of these lines, to play them.
    fn played(&self, items: &[Item]) -> Vec<usize> {
        items.iter().filter_map(|item| self.one(*item)).collect()
    }
    /// Those a catalogue has and the library does not.
    fn remote(&self, items: &[Item]) -> Vec<u64> {
        let far = |item: &Item| match item {
            Item::Online(id) if self.local(*item).is_empty() => Some(*id),
            _ => None,
        };
        items.iter().filter_map(far).collect()
    }
    fn saved<'a>(&self, facts: &'a Facts<'_>, row: usize) -> Option<&'a Mods> {
        let root = items::root(facts.nodes, self.node()?)?;
        root.mods.get(&row).filter(|mods| !mods.codes().is_empty())
    }

    fn pick(&mut self, item: Item, how: Pick) {
        self.picked.pick(&self.list, item, how);
        self.row = match item {
            Item::Map(row) => Some(row),
            _ => self.row.filter(|row| self.local(item).contains(row)),
        };
        self.reveal = Some(false);
    }
    /// A click on a line. A second one on the same closes the details.
    fn click(&mut self, item: Item, how: Pick) {
        if how == Pick::Only && !self.shut && self.picked.single() == Some(item) {
            self.shut = true;
            self.picked.clear();
            return;
        }
        self.shut = false;
        self.pick(item, how);
        if self.picked.items.is_empty() {
            self.shut = true;
        }
    }

    fn cover(&mut self, ctx: &Context, facts: &Facts<'_>, item: Item) -> Option<lazer::Cover> {
        if let Item::Online(id) = item
            && let Some(set) = self.shop.sets.iter().find(|set| set.id == id)
        {
            let media = set.media;
            return self.shop.cover(media);
        }
        let row = *self.local(item).first()?;
        self.covers.get(ctx, &facts.maps.get(row)?.catalogue)
    }

    /// The list again when something it comes from has changed.
    fn refresh(
        &mut self,
        facts: &Facts<'_>,
        index: &library::SearchIndex,
        revision: u64,
        now: f64,
    ) {
        let stamp = Stamp {
            place: self.place,
            revision: revision as u32,
            maps: facts.maps.len(),
            mode: facts.mode,
            generation: index.generation(),
            text: self.text.clone(),
            sort: self.sort,
            reverse: self.reverse,
            deep: self.deep,
            rule: facts.live.and_then(|live| live.query.clone()),
        };
        let library = |s: &Stamp| (s.revision, s.maps, s.mode, s.generation);
        let same = self.stamp.as_ref() == Some(&stamp);
        // Stars come one by one: not a new order for each.
        let late = self.values != revision && now - self.refreshed > 1.;
        if same && !late {
            return;
        }
        if late || self.stamp.as_ref().map(library) != Some(library(&stamp)) {
            self.sets = Sets::new(facts.maps, |row| index.keeps(facts.maps, row));
            let known = |row: &&usize| self.sets.of(**row).is_some();
            let count = |node: &Row| (node.id, node.maps.iter().filter(known).count());
            self.counts = facts.nodes.iter().map(count).collect();
        }
        if !self.get() {
            let node = self.node().and_then(|id| facts.node(id));
            let found = index.finds(facts.maps, &self.text);
            let query = items::Query {
                node,
                sort: self.sort,
                reverse: self.reverse,
                deep: self.deep || node.is_some_and(|node| node.parent.is_none()),
                found: &|row| found[row],
            };
            self.list = items::list(facts.maps, &self.sets, &query);
            self.picked.keep(&self.list);
            let query = node.and_then(|node| node.query.as_deref());
            let query = query.filter(|query| !query.is_empty());
            let why = query.map(|query| index.why(facts.maps, query));
            let why = why.into_iter().flatten();
            let why = why.filter_map(|(row, play)| Some((row, Reason::of(play?))));
            self.why = why.collect();
        }
        self.stamp = Some(stamp);
        self.values = revision;
        self.refreshed = now;
    }

    /// The same for the catalogues, which only change with an answer.
    fn stock(&mut self) {
        let hide = self.shop.hide;
        let sets = &self.sets;
        let shown = |set: &&ritsu_contracts::catalogue::Set| !hide || sets.installed(set).is_none();
        let list = self.shop.sets.iter().filter(shown);
        self.list = list.map(|set| Item::Online(set.id)).collect();
        if std::mem::take(&mut self.shop.fresh) {
            self.reveal = Some(true);
            self.picked.clear();
        }
        self.picked.keep(&self.list);
    }
}

impl Reason {
    fn of(play: &ritsu_contracts::song_select::Score) -> Self {
        Self {
            mods: if play.mods.is_empty() {
                "NM".into()
            } else {
                play.mods.join(" ")
            },
            accuracy: play.accuracy,
            misses: play.misses,
        }
    }
    fn said(&self) -> String {
        let accuracy = format!("{:.2}", self.accuracy);
        let text = count("rule.played_with", self.misses as usize);
        let text = text.replace("{mods}", &self.mods);
        text.replace("{acc}", &accuracy)
    }
}

/// Where the parts are.
#[derive(Clone, Copy)]
struct Frame {
    u: f32,
    tree: Rect,
    rows: Rect,
    /// None when the details are closed or go under their row.
    details: Option<Rect>,
}

impl Frame {
    fn new(screen: Rect, bar: f32, shelf: &Shelf, look: Look) -> (Self, bool) {
        let u = song_select::unit(screen);
        let body = Rect::from_min_max(
            pos2(screen.left(), screen.top() + bar),
            pos2(screen.right(), screen.bottom() - footer::HEIGHT * u),
        );
        let narrow = screen.width() < screen.height();
        let left = if narrow { 26. } else { 31. } * u;
        let tree = body.with_max_x(body.left() + left);
        let rest = if shelf.get() {
            body
        } else {
            body.with_min_x(tree.right())
        };
        let under = look.details == Details::Under || rest.width() < 96. * u;
        let side = !under && !shelf.shut && !(shelf.list.is_empty() && !shelf.get());
        let edge = rest.right() - if side { 40. * u } else { 0. };
        let frame = Self {
            u,
            tree,
            rows: rest.with_max_x(edge),
            details: side.then(|| rest.with_min_x(edge)),
        };
        (frame, under)
    }
}

impl Client {
    pub fn catalogue_open(&self) -> bool {
        self.shelf.open && self.shelf.get()
    }
    pub fn collections_open(&self) -> bool {
        self.shelf.open && !self.shelf.get()
    }
    pub fn library_open(&self) -> bool {
        self.shelf.open
    }
    pub(crate) fn close_library(&mut self) {
        self.shelf.close();
    }
    pub fn open_catalogue(&mut self) {
        self.shelf.go(Place::Get);
    }
    /// Its number, or words.
    pub fn open_catalogue_search(&mut self, text: String) {
        self.open_catalogue();
        let shop = &mut self.shelf.shop;
        shop.query.status = "any";
        shop.query.ruleset = None;
        shop.query.text = text;
        shop.hurry();
    }
    /// Back to the list it was opened from, or to the screen before.
    pub(crate) fn leave_catalogue(&mut self) {
        if self.shelf.inner {
            self.open_library();
        } else {
            self.shelf.close();
        }
    }
    /// All that is installed, or the last list.
    pub fn open_library(&mut self) {
        let last = match self.shelf.last {
            Place::Node(id) if !self.search_index.named.iter().any(|r| r.id == id) => {
                Place::Installed
            }
            last => last,
        };
        self.shelf.go(last);
    }
    /// The collection that Song Select shows, one that holds its difficulty, or
    /// the first one.
    pub(crate) fn open_collections_of(&mut self, row: usize) {
        let nodes = &self.search_index.named;
        let holds = |node: &&Row| node.maps.contains(&row);
        let current = self.search_index.current();
        let node = current.and_then(|id| nodes.iter().find(|node| node.id == id));
        let node = node
            .or_else(|| nodes.iter().filter(|n| n.parent.is_none()).find(holds))
            .or_else(|| nodes.first());
        match node.map(|node| (node.id, holds(&node))) {
            Some((id, held)) => self.open_collection(id, held.then_some(row)),
            None => self.shelf.go(Place::Installed),
        }
    }
    /// A collection or a folder, on one of its difficulties.
    pub fn open_collection(&mut self, id: u64, row: Option<usize>) {
        self.shelf.go(Place::Node(id));
        if let Some(row) = row {
            self.shelf.picked.only(Item::Map(row));
            self.shelf.row = Some(row);
            self.shelf.shut = false;
        }
    }
    /// The Library on a beatmap, from Song Select.
    pub(crate) fn open_library_at(&mut self, row: usize) {
        self.open_library();
        self.shelf.row = Some(row);
    }
    pub fn open_collections(&mut self) {
        self.open_collections_of(usize::MAX);
    }
    /// The menu of Song Select: where the difficulty goes.
    pub(crate) fn choose_collections(&mut self, ctx: &Context, rows: Vec<usize>, at: Pos2) {
        self.shelf.ask(ctx, menus::Subject::Collections(rows), at);
    }

    pub fn set_collections(&mut self, snapshot: Snapshot) {
        let shelf = &mut self.shelf;
        if snapshot.reset {
            shelf.folded.clear();
            shelf.shop.into = None;
            if shelf.node().is_some() || matches!(shelf.last, Place::Node(_)) {
                shelf.last = Place::Installed;
                if shelf.node().is_some() {
                    shelf.place = Place::Installed;
                }
            }
        }
        shelf.undo = snapshot.can_undo;
        let known = |id: u64| snapshot.rows.iter().any(|row| row.id == id);
        if shelf.node().is_some_and(|id| !known(id)) {
            let open = shelf.open;
            shelf.go(Place::Installed);
            shelf.open = open;
        }
        shelf.shop.into = shelf.shop.into.filter(|id| known(*id));
        shelf.folded.retain(|id| known(*id));
        shelf.seen += 1;
        shelf.stamp = None;
        self.search_index.set_named(snapshot.rows, snapshot.reset);
        if let Some(error) = snapshot.error {
            self.warn(error);
        }
    }

    pub fn collection_result(&mut self, result: Result<Option<u64>, String>) {
        let shelf = &mut self.shelf;
        let said = shelf.said.take();
        let christen = std::mem::take(&mut shelf.christen);
        match result {
            Ok(id) => {
                // Only what was created here opens by itself.
                if let Some(id) = id.filter(|_| christen && shelf.open) {
                    shelf.go(Place::Node(id));
                    shelf.naming = Some(Naming {
                        node: id,
                        text: String::new(),
                        fresh: true,
                    });
                }
                if let Some(said) = said.filter(|said| !said.is_empty()) {
                    self.say(said);
                }
            }
            Err(error) => self.warn(error),
        }
    }

    pub fn catalogue_found(&mut self, found: Found) {
        self.shelf.shop.found(found);
    }
    pub fn catalogue_health(&mut self, health: Health) {
        self.shelf.shop.health = health;
    }
    pub fn take_catalogue_covers(&mut self, most: usize) -> Vec<Media> {
        self.shelf.shop.take_wanted(most)
    }
    pub fn set_catalogue_cover(&mut self, ctx: &Context, media: Media, cover: Option<Cover>) {
        let shop = &mut self.shelf.shop;
        shop.set_cover(ctx, media, cover.map(|cover| cover.0));
    }
    /// The extract the player wants to hear.
    pub fn listens(&self) -> Option<Media> {
        self.shelf.shop.ear.filter(|_| self.catalogue_open())
    }
    /// It ended, or could not be read.
    pub fn stop_listening(&mut self, failed: bool) {
        self.shelf.shop.ear = None;
        if failed {
            self.say(tr("get.no_extract").into());
        }
    }

    /// Everything but the bar, which it draws first.
    pub(super) fn library(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        use topbar::Destination;
        let blocked = self.settings_open() || self.data_source.open;
        topbar::tuck(ctx, false);
        self.observe_error(view.error);
        let current = if self.shelf.get() {
            Destination::Catalogue
        } else {
            Destination::Collections
        };
        let mut bar_action = Action::None;
        let next = self.top_bar(ctx, view, current, !blocked, &mut bar_action);
        let covered = blocked || topbar::is_open(ctx);
        if covered {
            underlay(ctx, || self.library_body(ctx, view, action, true));
        } else {
            self.library_body(ctx, view, action, false);
        }
        if !matches!(bar_action, Action::None) {
            *action = bar_action;
        }
        self.go(next, view, action);
    }

    fn library_body(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action, covered: bool) {
        self.search_index.mode_filter.sync(&self.mode);
        self.search_index
            .mode_filter
            .apply_default(view.settings.show_converted);
        self.search_index
            .update(view.maps, view.library_revision, &self.search);
        let mut shelf = std::mem::take(&mut self.shelf);
        let running = self.catalogue.running();
        let index = &self.search_index;
        let live = shelf.rule.as_mut();
        let live = live.map(|rule| rule.live(view.maps, &index.named, index));
        let facts = Facts {
            maps: view.maps,
            nodes: &self.search_index.named,
            best: &self.about.grades,
            look: view.settings.library,
            mode: self.mode.ruleset,
            running: &running,
            queued: self.queue.items.len(),
            undo: shelf.undo,
            linked: view.lazer_linked.is_some(),
            busy: view.lazer_busy,
            live: live.as_deref(),
        };
        let now = ctx.input(|i| i.time);
        shelf.covers.poll(ctx, view.library_revision as u32);
        shelf.refresh(&facts, &self.search_index, view.library_revision, now);
        let mut wanted = None;
        if shelf.get() {
            shelf.shop.query.source = view.settings.catalogue_source;
            shelf.shop.query.explicit = view.settings.catalogue_explicit;
            shelf.stock();
            shelf.shop.forget_wanted();
            if !covered {
                wanted = shelf.seek(ctx, now);
            }
        }
        shelf.start();
        let over = self.over_queue(ctx);
        let ask = egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                if covered {
                    ui.disable();
                }
                shelf.show(ui, &facts, covered, over)
            })
            .inner;
        // The catalogue and its explicit beatmaps are kept in the settings.
        let mut settings = None;
        let query = &shelf.shop.query;
        if shelf.get()
            && (query.source != view.settings.catalogue_source
                || query.explicit != view.settings.catalogue_explicit)
        {
            let mut changed = view.settings.clone();
            changed.catalogue_source = query.source;
            changed.catalogue_explicit = query.explicit;
            settings = Some(changed);
        }
        let named = &self.search_index.named;
        if shelf.get() {
            let here = shelf.shop.query.ruleset;
            shelf.seen_mode(self.mode.ruleset, here);
        }
        let file = self
            .catalogue
            .file(view.maps, |id| named.iter().any(|row| row.id == id));
        let back = shelf.leaving(ctx, covered);
        self.shelf = shelf;
        if let Some(settings) = settings {
            *action = Action::Settings(settings);
        } else if !matches!(file, Action::None) {
            *action = file;
        } else if let Some(ask) = ask {
            self.follow_library(ctx, view, ask, action);
        } else if let Some(request) = wanted {
            *action = Action::Catalogue(request);
        }
        if back {
            if self.shelf.get() {
                self.leave_catalogue();
            } else {
                self.shelf.close();
            }
        }
    }

    fn follow_library(&mut self, ctx: &Context, view: &View<'_>, ask: Ask, action: &mut Action) {
        match ask {
            Ask::Edit(edit, said) => {
                self.shelf.said = Some(said);
                *action = Action::Collection(edit);
            }
            Ask::Show(row) => {
                self.close_library();
                self.reveal_difficulty(row);
                *action = Action::Select(row);
            }
            Ask::Play(row) => {
                self.close_library();
                self.reveal_difficulty(row);
                *action = Action::PlayRow(row);
            }
            Ask::Mods(mods) => {
                let codes = mods.codes().join(" ");
                self.say(fill("lib.said_mods", &[("mods", &codes)]));
                *action = song_select::modern::applied(mods);
            }
            Ask::Queue(rows) => {
                let node = self.shelf.node();
                let root = node.and_then(|id| items::root(&self.search_index.named, id));
                let mods = |row: &usize| root.and_then(|root| root.mods.get(row).cloned());
                let rows: Vec<_> = rows.into_iter().map(|row| (row, mods(&row))).collect();
                *action = Action::Queue(QueueAction::AddWith(rows));
            }
            Ask::Download(ids) => {
                let into = self.shelf.shop.into;
                self.fetch(view, &ids, into);
            }
            Ask::Fetch(ids, into, rows) => {
                self.fetch(view, &ids, Some(into));
                let named = &self.search_index.named;
                if let Some(node) = named.iter().find(|node| node.id == into) {
                    let said = fill("lib.said_fetch", &[("name", &node.name)]);
                    self.say(said);
                }
                if !rows.is_empty() {
                    *action = Action::Collection(Edit::Put(into, rows));
                }
            }
            Ask::Say(text) => self.say(text),
            Ask::Similar => *action = Action::Catalogue(Request::Similar),
            Ask::Settings => {
                let what = if self.shelf.get() {
                    "list_catalogue"
                } else {
                    "list_rows"
                };
                self.open_setting(ctx, view.settings, "screens", what);
            }
            Ask::QueuePanel => self.toggle_queue(),
            Ask::Listen(media) => {
                let ear = &mut self.shelf.shop.ear;
                *ear = media.filter(|_| *ear != media);
            }
        }
        ctx.request_repaint();
    }

    fn fetch(&mut self, view: &View<'_>, ids: &[u64], into: Option<u64>) {
        let sets = &self.shelf.shop.sets;
        let sets = ids
            .iter()
            .filter_map(|id| sets.iter().find(|s| s.id == *id));
        let sets = sets.map(|set| Download {
            source: set.media.source,
            id: set.id,
            video: view.settings.catalogue_video,
            title: set.title.clone(),
            into,
        });
        let sets = sets.collect();
        self.download(sets);
    }

    /// In Song Select: only its menu, over the rest.
    pub(super) fn library_menu(
        &mut self,
        ui: &egui::Ui,
        view: &View<'_>,
        u: f32,
        action: &mut Action,
    ) {
        if self.shelf.menu.is_none() {
            return;
        }
        let mut shelf = std::mem::take(&mut self.shelf);
        let facts = Facts {
            maps: view.maps,
            nodes: &self.search_index.named,
            best: &self.about.grades,
            look: view.settings.library,
            mode: self.mode.ruleset,
            running: &[],
            queued: 0,
            undo: shelf.undo,
            linked: false,
            busy: view.lazer_busy,
            live: None,
        };
        let ask = shelf.menus(ui, u, &facts);
        self.shelf = shelf;
        if let Some(ask) = ask {
            self.follow_library(ui.ctx(), view, ask, action);
        }
    }
}

impl Shelf {
    /// The first list has something selected, as before the player chose.
    fn start(&mut self) {
        if self.shut || self.reveal != Some(true) || self.list.is_empty() {
            return;
        }
        if self.picked.items.is_empty() {
            let wanted = self.row.and_then(|row| {
                let set = self.sets.of(row).map(Item::Set);
                let here = |item: &Item| *item == Item::Map(row) || Some(*item) == set;
                self.list.iter().copied().find(here)
            });
            let first = self.list.first().copied();
            if let Some(item) = wanted.or(first) {
                self.picked.only(item);
                if let Item::Map(row) = item {
                    self.row = Some(row);
                }
            }
        }
    }

    /// The mode of the bar is the one of the search, except for all of them.
    fn seen_mode(&mut self, mode: Ruleset, asked: Option<Ruleset>) {
        if self.shop.mode != Some(mode) {
            self.shop.mode = Some(mode);
            if asked.is_some() {
                self.shop.query.ruleset = Some(mode);
            }
        }
    }

    /// The next search, when it is time.
    fn seek(&mut self, ctx: &Context, now: f64) -> Option<Request> {
        match self.shop.due(now) {
            Ok(request) => Some(request),
            Err(Some(left)) => {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
                None
            }
            Err(None) if std::mem::take(&mut self.shop.onward) => self.shop.go_on(),
            Err(None) => self.shop.fill(self.list.len()),
        }
    }

    /// Escape and Back, once nothing smaller is open.
    fn leaving(&mut self, ctx: &Context, covered: bool) -> bool {
        let typing = std::mem::replace(&mut self.typing, ctx.wants_keyboard_input());
        let busy = covered || typing || self.typing || Menu::is_open(ctx) || Select::is_open(ctx);
        let key = !busy && escape(ctx, Id::new("library"));
        let gone = std::mem::take(&mut self.gone) || key;
        // Back first leaves the conditions as they were.
        !(gone && self.rule.take().is_some()) && gone
    }

    fn show(&mut self, ui: &mut Ui, facts: &Facts<'_>, covered: bool, over: bool) -> Option<Ask> {
        let ctx = ui.ctx().clone();
        let screen = ui.max_rect();
        backdrop(ui.painter(), screen);
        let bar = topbar::selection_height(&ctx, Default::default());
        let (frame, under) = Frame::new(screen, bar, self, facts.look);
        let u = frame.u;
        let mut ask = None;
        let free = !covered && !Menu::is_open(&ctx) && !Select::is_open(&ctx);
        // The lists scroll. Elsewhere the wheel is for the volume.
        let at = ctx.input(|i| i.pointer.hover_pos());
        let scrolls = |at: Pos2| {
            at.y > frame.rows.top() && at.y < frame.rows.bottom() && at.y > self.head_end
                || self
                    .rule
                    .as_ref()
                    .and_then(|rule| rule.scrolls)
                    .is_some_and(|view| view.contains(at))
        };
        if free && !over && wheel_now(&ctx).is_none() && at.is_some_and(|at| !scrolls(at)) {
            let_wheel_set_volume(&ctx, Wheel::Volume);
        }
        let tree = self.tree_place(&ctx, &frame);
        self.targets.clear();
        if self.get() {
            ask = self.rows(ui, &frame, under, facts).or(ask);
            if let Some(area) = frame.details {
                ask = self.details(ui, area, u, facts).or(ask);
            }
            if let Some(tree) = tree {
                ask = self.tree(ui, tree, u, facts).or(ask);
            }
        } else {
            ask = self.tree(ui, frame.tree, u, facts).or(ask);
            ask = self.rows(ui, &frame, under, facts).or(ask);
            if let Some(area) = frame.details {
                ask = self.details(ui, area, u, facts).or(ask);
            }
        }
        ask = self.foot(ui, screen, u, facts).or(ask);
        if free && !ctx.wants_keyboard_input() && !self.typing {
            ask = self.keys(&ctx, facts).or(ask);
        }
        ask = self.drop(ui, u, facts, over).or(ask);
        let ask = self.menus(ui, u, facts).or(ask);
        if ask.is_some() {
            return ask;
        }
        let kept = self.kept.take()?;
        Some(Ask::Edit(kept, String::new()))
    }

    fn foot(&mut self, ui: &Ui, screen: Rect, u: f32, facts: &Facts<'_>) -> Option<Ask> {
        footer::bar(ui, screen, u);
        let mut ask = None;
        let place = |index| footer::place(screen, u, index, 3);
        let queue = Tile {
            badge: facts.queued,
            hint: tr("lib.queue_tip"),
            ..Tile::new(
                Id::new("library-queue"),
                tr("select.queue"),
                drawing::QUEUE,
                YELLOW,
            )
        };
        self.queue_spot = Some(place(0));
        if queue.show(ui, place(0), u).0 {
            ask = Some(Ask::QueuePanel);
        }
        let (name, icon, color) = if self.get() {
            (tr("bar.library"), drawing::FOLDER, ORANGE)
        } else {
            (tr("get.tile"), drawing::DOWNLOAD, GREEN)
        };
        spot::mark(
            ui.ctx(),
            "library.get",
            song_select::modern::draw::slanted(place(1)),
            Form::Leaning,
        );
        let other = Tile::new(Id::new("library-other"), name, icon, color);
        if other.show(ui, place(1), u).0 {
            if self.get() {
                let last = self.last;
                self.go(last);
            } else {
                self.go(Place::Get);
            }
        }
        let edit = Tile::new(
            Id::new("library-edit"),
            tr("select.edit"),
            drawing::LAYOUT,
            LILAC,
        );
        if edit.show(ui, place(2), u).0 {
            ask = Some(Ask::Settings);
        }
        let back = footer::back_place(screen, u);
        self.gone |= footer::back(ui, Id::new("library-back"), back, u);
        ask
    }

    fn keys(&mut self, ctx: &Context, facts: &Facts<'_>) -> Option<Ask> {
        let once = |modifiers, key| ctx.input_mut(|i| i.consume_key(modifiers, key));
        let control = Modifiers::COMMAND;
        if once(control, Key::Z) && facts.undo {
            return Some(Ask::Edit(Edit::Undo, tr("lib.said_undone").into()));
        }
        if once(control, Key::A) && !self.list.is_empty() {
            self.picked.all(&self.list);
            self.shut = false;
        }
        if once(control, Key::F) {
            self.focus = true;
        }
        let chosen = self.picked.of(&self.list);
        if Cmd::QueueAdd.once(ctx) {
            let rows = self.played(&chosen);
            return (!rows.is_empty()).then_some(Ask::Queue(rows));
        }
        if once(Modifiers::NONE, Key::F2)
            && let Some(node) = self.node()
        {
            self.rename(node);
        }
        if once(Modifiers::NONE, Key::Delete) {
            return self.remove(facts, self.every(&chosen));
        }
        // A button that has the keyboard answers by itself.
        if ctx.memory(|m| m.focused()).is_none()
            && once(Modifiers::NONE, Key::Enter)
            && let Some(row) = self.picked.last.and_then(|item| self.one(item))
        {
            return Some(Ask::Show(row));
        }
        let across = self.columns > 1;
        for (key, step) in [
            (Key::ArrowDown, self.columns as isize),
            (Key::ArrowUp, -(self.columns as isize)),
            (Key::ArrowRight, isize::from(across)),
            (Key::ArrowLeft, -isize::from(across)),
        ] {
            let more = once(Modifiers::SHIFT, key);
            if !more && !once(Modifiers::NONE, key) || step == 0 || self.list.is_empty() {
                continue;
            }
            let from = self.picked.last;
            let from = from.and_then(|item| self.list.iter().position(|&other| other == item));
            let last = self.list.len() - 1;
            let to = from.map_or(0, |from| from.saturating_add_signed(step).min(last));
            let how = if more { Pick::Range } else { Pick::Only };
            self.shut = false;
            self.pick(self.list[to], how);
        }
        None
    }

    fn rename(&mut self, node: u64) {
        // A new smart collection is named once it is there.
        if node == 0 {
            return;
        }
        self.naming = Some(Naming {
            node,
            text: String::new(),
            fresh: true,
        });
    }

    /// From the collection or the folder on the screen.
    fn remove(&self, facts: &Facts<'_>, rows: Vec<usize>) -> Option<Ask> {
        let node = facts.node(self.node()?)?;
        if rows.is_empty() || node.query.is_some() {
            return None;
        }
        let said = count("lib.said_removed", rows.len());
        Some(Ask::Edit(Edit::Remove(node.id, rows), said))
    }

    /// A new folder in this one, ready to be named.
    fn new_folder(&mut self, facts: &Facts<'_>, inside: Option<u64>) -> Ask {
        let name = match inside.and_then(|id| facts.node(id)) {
            None => tr("lib.new_collection"),
            Some(node) if node.parent.is_none() => tr("lib.new_folder"),
            Some(_) => tr("lib.new_subfolder"),
        };
        if let Some(id) = inside {
            self.folded.remove(&id);
        }
        self.christen = true;
        let name = items::free_name(facts.nodes, inside, name);
        Ask::Edit(Edit::Create(inside, name), String::new())
    }
}

const YELLOW: Color32 = Color32::from_rgb(255, 217, 102);
const GREEN: Color32 = Color32::from_rgb(179, 255, 102);
const ORANGE: Color32 = Color32::from_rgb(255, 153, 102);

/// The middle of a rectangle against its left side.
fn left(rect: Rect, by: f32) -> Pos2 {
    pos2(rect.left() + by, rect.center().y)
}
/// A part of the screen that clips what it holds.
fn inside(ui: &mut Ui, rect: Rect) -> Ui {
    let mut child = ui.new_child(UiBuilder::new().max_rect(rect));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child
}
fn catalogue_name(source: Source) -> &'static str {
    match source {
        Source::Auto => tr("get.auto"),
        Source::Torii => "Torii",
        Source::Hinai => tr("get.hinai"),
    }
}
fn cards(shelf: &Shelf, look: Look) -> bool {
    if shelf.get() {
        look.catalogue == Catalogue::Cards
    } else {
        look.rows == Rows::Cards
    }
}
