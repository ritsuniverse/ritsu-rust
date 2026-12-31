//! Offline workshop. A session owns its simulation and never enters App::start,
//! consumes live inputs, starts a music track or writes to the score store.
pub(super) mod check;
mod hits;
mod inventory;
mod scenes;
mod scorebar;
pub(crate) use inventory::{choices, edit_label, index_skins, restore_hidden, select_skin};
#[cfg(test)]
mod tests;

use super::*;
use egui::Rect;
use ritsu_client::{
    fragments::Editor,
    look::Look,
    workshop::{
        Backdrop, Category, Heard, Intent, Panel, Project, Show, SoundEdits, Sources, Stage,
    },
    Component, ComponentEdits, Gameplay, GameplayState, PreparedBackground,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path, thread::JoinHandle};

const MAX_DOCUMENT: usize = 128 * 1024 * 1024;

#[derive(Default, Serialize, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
struct SkinDraft {
    #[serde(
        default,
        skip_serializing_if = "ritsu_client::hud_edit::Edits::is_empty"
    )]
    hud: ritsu_client::hud_edit::Edits,
    #[serde(default)]
    components: ComponentEdits,
    #[serde(default, skip_serializing_if = "SoundEdits::is_empty")]
    sounds: SoundEdits,
    #[serde(default, skip_serializing_if = "Look::is_empty")]
    look: Look,
    retouches: Option<PathBuf>,
    recipe: Option<String>,
    #[serde(default)]
    progress_group: Option<usize>,
}

#[derive(Default, Serialize, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
struct Designs {
    layout: Option<PathBuf>,
    prefer_skin: bool,
    skins: BTreeMap<String, SkinDraft>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    versions: BTreeMap<String, BTreeMap<String, (Sources, Option<String>)>>,
}
pub(super) fn source_key(path: Option<&Path>) -> String {
    path.map_or_else(
        || "builtin:argon".to_owned(),
        |p| {
            p.canonicalize()
                .unwrap_or_else(|_| p.to_owned())
                .to_string_lossy()
                .into_owned()
        },
    )
}
impl Designs {
    fn read(root: &Path) -> Result<Self, String> {
        let file = root.join("workshop-v1.json");
        match std::fs::File::open(file) {
            Ok(f) => {
                use std::io::Read;
                let mut bytes = vec![];
                f.take(MAX_DOCUMENT as u64 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                if bytes.len() > MAX_DOCUMENT {
                    return Err("Workshop document is too large".into());
                }
                serde_json::from_slice(&bytes)
                    .map_err(|e| format!("Cannot read workshop-v1.json. {e}"))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    fn sources(&self, key: &str) -> Sources {
        let draft = self.skins.get(key).cloned().unwrap_or_default();
        Sources {
            edits: draft.hud,
            components: draft.components,
            sounds: draft.sounds,
            look: draft.look,
            layout: self.layout.clone(),
            prefer_skin: self.prefer_skin,
            retouches: draft.retouches,
            progress_group: draft.progress_group,
            play: None,
        }
    }
    fn recipe(&self, key: &str) -> Option<&str> {
        self.skins.get(key)?.recipe.as_deref()
    }
    fn persist(&self, root: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        if bytes.len() > MAX_DOCUMENT {
            return Err("Workshop document is too large".into());
        }
        atomic(&root.join("workshop-v1.json"), &bytes)
    }
}

fn replaces_artwork(sources: &Sources) -> bool {
    sources
        .components
        .draft(Component::Scorebar)
        .is_some_and(|component| {
            component
                .layers()
                .iter()
                .any(|layer| layer == "scorebar-bg")
        })
}

pub(super) fn saved_visuals(root: &Path, skin: Option<&Path>) -> Result<Gameplay, String> {
    let designs = Designs::read(root)?;
    let key = source_key(skin);
    let sources = designs.sources(&key);
    let editor = if replaces_artwork(&sources) {
        None
    } else if let (Some(recipe), Some(path)) = (designs.recipe(&key), skin) {
        let mut editor = scorebar::cut(root, path).editor?;
        editor.restore(recipe)?;
        Some(editor)
    } else {
        None
    };
    compose(skin, &sources, editor.as_ref())
}

// The player, workshop draft and a freshly opened profile resolve the same
// stack.
fn compose(
    skin: Option<&Path>,
    sources: &Sources,
    editor: Option<&Editor>,
) -> Result<Gameplay, String> {
    let mut game = Gameplay::from_sources(skin, sources, None)?;
    if let Some(editor) = editor {
        // Fragment coordinates belong to the original scorebar. Never overlay
        // those pixels on top of a replacement from the library.
        if replaces_artwork(sources) {
            return Ok(game);
        }
        if moved(editor) {
            game.apply_bar(editor)?;
        }
        game.bind_progress(editor, sources.progress_group);
    }
    Ok(game)
}

struct Timeline {
    chart: Chart,
    generated: Vec<Frame>,
    recorded: Option<Vec<Frame>>,
    show_hud: bool,
    /// When it starts again.
    until: f64,
}
impl Timeline {
    fn snapshot<'a>(
        &'a self,
        settings: &'a Settings,
        game: &'a Game,
        objects: &'a [Object],
    ) -> GameplaySnapshot<'a> {
        GameplaySnapshot {
            mods: self.chart.mods,
            config: &self.chart.config,
            settings,
            stats: &game.stats,
            replay: false,
            duration_ms: self.chart.info.duration_ms,
            show_cursor: true,
            time_ms: game.input.ms,
            first_hit_ms: self.chart.objects[0].start,
            preempt_ms: self.chart.preempt,
            radius: self.chart.radius,
            cursor: game.input.pos,
            objects,
            timing: &game.timing,
            windows: self.chart.windows(),
            health: game.health.value as f32,
            break_progress: self.chart.drain.break_progress(game.input.ms),
            failed: false,
            tracking: game.tracking,
            pressed: game.input.keys != 0,
            keys: game.input.keys,
            spinner_progress: game.spinner_progress,
            spinner_angle: game.spinner_angle,
            spinner_rpm: game.spinner_rpm,
            leaving: game.leaving_objects(),
            beat: None,
            presses: game.presses,
            hits: &game.hits,
            last_hit: game.last,
        }
    }
}

#[derive(Default)]
struct Head {
    state: GameplayState,
    game: Game,
    next_event: usize,
    tick: Option<u32>,
    rect: Option<Rect>,
    played: Played,
}
/// What the simulation was made for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Played {
    /// None is the beatmap.
    scene: Option<Option<Category>>,
    recorded: bool,
}

impl Head {
    fn draw(
        &mut self,
        ctx: &Context,
        timeline: &Timeline,
        settings: &Settings,
        visuals: &Gameplay,
        [rect, clip]: [Rect; 2],
        (ms, played): (f64, Played),
    ) {
        // Quantise only the preview clock. Rebuilding at fixed 120 Hz gives
        // both views exactly the same history regardless of the window FPS.
        let target = (ms * 0.12).round() as u32;
        if self.rect != Some(rect) || self.played != played || self.tick.is_some_and(|t| t > target)
        {
            *self = Self {
                rect: Some(rect),
                played,
                ..Default::default()
            };
            self.game.allow_failure_playback = true;
        }
        // Preserve every step of ordinary playback, never the history reconstructed
        // on a seek, a resize, or switching between a scene and a map.
        let audible = played.scene.is_none() && self.tick.is_some_and(|t| target - t <= 12);
        self.game.clear_sounds();
        let frames = if played.recorded {
            timeline.recorded.as_ref().unwrap_or(&timeline.generated)
        } else {
            &timeline.generated
        };
        let chart = &timeline.chart;
        for tick in self.tick.map_or(0, |t| t + 1)..=target {
            let time = f64::from(tick) * 1000. / 120.;
            while let Some(&f) = frames.get(self.next_event) {
                if f.ms > time {
                    break;
                }
                self.game.step(chart, f);
                self.next_event += 1;
            }
            self.game.step(
                chart,
                Frame {
                    ms: time,
                    ..self.game.input
                },
            );
            if !audible {
                self.game.clear_sounds();
            }
            if tick < target {
                self.game.prepare_objects(chart, time);
                visuals.advance(
                    &mut self.state,
                    rect,
                    &timeline.snapshot(settings, &self.game, self.game.visible_objects()),
                );
            }
        }
        self.tick = Some(target);
        self.game.prepare_objects(chart, self.game.input.ms);
        self.state.set_editing(true);
        self.state.draw_in(egui::LayerId::background(), clip);
        visuals.draw_view(
            ctx,
            &mut self.state,
            rect,
            &timeline.snapshot(settings, &self.game, self.game.visible_objects()),
        );
    }
}

pub(super) struct Session {
    root: PathBuf,
    skin: Option<PathBuf>,
    key: String,
    skin_name: String,
    saved: Designs,
    sources: Sources,
    editor: Option<Editor>,
    editor_error: String,
    pub(super) panel: Panel,
    skins: Vec<PathBuf>,
    /// The ones that have saved changes. Empty is the one of the game.
    kept: Vec<PathBuf>,
    /// The ones of the player, with this skin in use.
    settings: Settings,
    /// As the program had them when they were last read.
    given: Settings,
    /// To save with the program: the HUD of a skin is there.
    pub(super) ask: Option<Settings>,
    /// Something is not saved.
    pub(super) dirty: bool,
    /// The selected beatmap, when there is one.
    map: Option<std::sync::Arc<Timeline>>,
    hits: hits::Preview,
    /// The library and the beatmap it was read from.
    song: (u64, usize),
    bpm: f64,
    cover: PreparedBackground,
    /// The next cover, being read.
    covering: Option<JoinHandle<PreparedBackground>>,
    /// The scorebar, being cut.
    cutting: Option<JoinHandle<scorebar::Cut>>,
    scenes: Vec<(Option<Category>, Timeline)>,
    visuals: Gameplay,
    /// The skin without the changes, once it was asked for.
    before: Option<Gameplay>,
    heads: [Head; 2],
    /// The last thing that was played, to start a beatmap where it plays.
    show: Show,
}

struct Loaded {
    key: String,
    sources: Sources,
    cutting: Option<JoinHandle<scorebar::Cut>>,
    panel: Panel,
    visuals: Gameplay,
    skin_name: String,
}

impl Loaded {
    /// `ready` is the same skin, when it is the one in use.
    fn open(
        root: &Path,
        saved: &Designs,
        skin: Option<&Path>,
        ready: Option<Gameplay>,
    ) -> Result<Self, String> {
        let key = source_key(skin);
        let sources = saved.sources(&key);
        let cutting = skin.and_then(|path| scorebar::start(root, path));
        let mut panel = Panel::default();
        panel.versions = saved.versions.get(&key).cloned().unwrap_or_default();
        let visuals = match ready {
            Some(ready) => ready,
            None => {
                // Only a scorebar that was changed is needed to show the skin.
                let editor = match (skin, saved.recipe(&key)) {
                    (Some(path), Some(recipe)) if !replaces_artwork(&sources) => {
                        let editor = scorebar::cut(root, path).editor.ok();
                        editor.and_then(|mut e| e.restore(recipe).ok().map(|()| e))
                    }
                    _ => None,
                };
                compose(skin, &sources, editor.as_ref())?
            }
        };
        let skin_name = skin.map_or_else(
            || "Argon".into(),
            |path| ritsu_client::skin_name(path).trim().to_owned(),
        );
        panel.report = visuals.diagnostic();

        Ok(Self {
            key,
            sources,
            cutting,
            panel,
            visuals,
            skin_name,
        })
    }
}

/// The selected beatmap with its last replay.
struct Selected {
    chart: Chart,
    recorded: Option<Vec<Frame>>,
    bpm: f64,
}
impl Selected {
    fn open(app: &mut App) -> Result<Option<Self>, String> {
        let index = app.selected;
        app.lib.select_linked(index)?;
        let Some(file) = app.lib.files.get(index) else {
            return Ok(None);
        };
        let record = app
            .lib
            .has(index)
            .then(|| app.lib.read_id(&app.lib.ids[index], f64::MAX))
            .transpose()?;
        let config = record
            .as_ref()
            .map(Record::config)
            .transpose()?
            .unwrap_or_else(|| ritsu_contracts::advanced::NONE.clone());
        let chart = if let Some(store) = app.lib.linked_for(index) {
            Chart::load_with_config(
                &store.resolve(file)?,
                Some((PathBuf::new(), app.lib.covers[index].clone())),
                &config,
            )?
        } else {
            Chart::load_with_config(file, None, &config)?
        };
        if app.lib.ids[index] != chart.id {
            return Err("Map changed. Reopen its folder.".into());
        }
        if !(1.0..=3_600_000.).contains(&chart.info.duration_ms) {
            return Ok(None);
        }
        let recorded = if let Some(record) = record {
            record.validate(&chart.id, chart.info.duration_ms)?;
            Some(record.frames)
        } else {
            None
        };
        let bpm = app
            .lib
            .maps
            .get(index)
            .and_then(|map| map.difficulty)
            .map_or(0., |d| d.bpm);
        Ok(Some(Self {
            chart,
            recorded,
            bpm: if bpm > 0. { bpm } else { 120. },
        }))
    }
}

impl Session {
    pub fn open(app: &mut App) -> Result<Self, String> {
        // A beatmap that cannot be read does not close the workshop.
        let (map, trouble) = match Selected::open(app) {
            Ok(map) => (map, None),
            Err(why) => (None, Some(why)),
        };
        let mut session = Self::new(
            app.lib.dir.clone(),
            app.skin_source.clone(),
            map,
            app.settings.clone(),
            app.ui.skin_twin(app.skin_source.as_deref()),
        )?;
        session.song = (app.link.revision, app.selected);
        if let (Some(why), true) = (trouble, session.panel.message.is_empty()) {
            session.panel.message = why;
        }
        Ok(session)
    }

    fn new(
        root: PathBuf,
        skin: Option<PathBuf>,
        map: Option<Selected>,
        settings: Settings,
        ready: Option<Gameplay>,
    ) -> Result<Self, String> {
        let saved = Designs::read(&root)?;
        let Loaded {
            key,
            sources,
            cutting,
            mut panel,
            visuals,
            skin_name,
        } = Loaded::open(&root, &saved, skin.as_deref(), ready)?;
        let skins = inventory::catalogue(&root, skin.as_deref(), &saved, &mut panel);
        let mut session = Self {
            root,
            skins,
            kept: vec![],
            skin,
            key,
            skin_name,
            saved,
            sources,
            editor: None,
            editor_error: String::new(),
            panel,
            visuals,
            before: None,
            given: settings.clone(),
            settings,
            ask: None,
            dirty: false,
            map: None,
            hits: Default::default(),
            song: Default::default(),
            bpm: 120.,
            cover: Default::default(),
            covering: None,
            cutting,
            scenes: vec![],
            heads: Default::default(),
            show: Show::One,
        };
        session.set_map(map);
        session.expect_scorebar();
        session.settings.wear(&session.key);
        session.sources.play = session.settings.skin_hud();
        session.find_kept();
        Ok(session)
    }

    fn set_map(&mut self, map: Option<Selected>) {
        self.bpm = map.as_ref().map_or(120., |map| map.bpm);
        let cover = map.as_ref().and_then(|map| map.chart.background.clone());
        // The last one asked for wins.
        self.covering = cover.and_then(|path| {
            std::thread::Builder::new()
                .name("ritsu-cover".into())
                .spawn(move || PreparedBackground::load(Some(&path)))
                .ok()
        });
        if self.covering.is_none() {
            self.set_cover(Default::default());
        }
        self.map = map.map(|map| {
            std::sync::Arc::new(Timeline {
                generated: trace::generate(&map.chart, "clean"),
                until: map.chart.info.duration_ms,
                chart: map.chart,
                recorded: map.recorded,
                show_hud: true,
            })
        });
        self.panel.recorded = self.map.as_ref().is_some_and(|map| map.recorded.is_some());
        self.hits = Default::default();
        self.heads = Default::default();
        if self.panel.show == Show::Map {
            self.start_map();
        }
    }
    /// Past the introduction, where something happens.
    fn start_map(&mut self) {
        if self.panel.hears() {
            // The song says where it is as soon as it is there.
            self.panel.time = 0.;
        } else if let Some(map) = &self.map {
            let first = map.chart.objects[0].start.max(0.);
            self.panel.time = first + (map.until - first) * 0.35;
        }
    }
    fn set_cover(&mut self, cover: PreparedBackground) {
        for game in std::iter::once(&mut self.visuals).chain(&mut self.before) {
            game.set_cover(cover.clone());
        }
        self.cover = cover;
    }
    /// The song of the music player is the beatmap that is played here.
    pub(super) fn follow_song(&mut self, app: &mut App) {
        let now = (app.link.revision, app.selected);
        if std::mem::replace(&mut self.song, now) == now {
            return;
        }
        match Selected::open(app) {
            Ok(map) => self.set_map(map),
            Err(why) => {
                self.set_map(None);
                self.panel.message = why;
            }
        }
    }
    /// The player chose that song from here.
    pub(super) fn show_song(&mut self) {
        self.panel.show = Show::Map;
    }

    fn expect_scorebar(&mut self) {
        self.editor = None;
        self.editor_error = ritsu_lang::tr(if self.cutting.is_some() {
            "skin.reading"
        } else {
            "skin.no_bar"
        })
        .to_owned();
    }
    /// Takes what was read aside. What needs the scorebar waits for it.
    fn arrivals(&mut self, wait: bool) {
        if self.covering.as_ref().is_some_and(JoinHandle::is_finished) {
            let cover = self.covering.take().and_then(|job| job.join().ok());
            self.set_cover(cover.unwrap_or_default());
        }
        let ready = |job: &JoinHandle<_>| wait || job.is_finished();
        if !self.cutting.as_ref().is_some_and(ready) {
            return;
        }
        let Some(cut) = self.cutting.take().and_then(|job| job.join().ok()) else {
            self.editor_error = ritsu_lang::tr("skin.no_bar").into();
            return;
        };
        self.panel.set_revision(cut.revision);
        match cut.editor {
            Ok(mut editor) => {
                if let Some(Err(why)) = self.saved.recipe(&self.key).map(|r| editor.restore(r)) {
                    self.panel.message = format!("{why} Save to replace the old recipe.");
                }
                self.editor = Some(editor);
            }
            Err(why) => self.editor_error = why,
        }
    }

    /// The settings may change from elsewhere: another HUD, a volume.
    pub(super) fn follow(&mut self, now: &Settings) {
        if self.given == *now {
            return;
        }
        let untouched = self.sources.play == self.settings.skin_hud();
        self.given.clone_from(now);
        self.settings.clone_from(now);
        self.settings.wear(&self.key);
        if untouched {
            self.sources.play = self.settings.skin_hud();
        }
        self.find_kept();
    }
    /// The HUD of a skin goes with the settings.
    fn give_hud(&mut self, key: &str, own: Option<ritsu_contracts::interface::SkinHud>) {
        if key == self.key {
            self.settings.set_skin_hud(own);
        } else {
            self.settings.give_hud(key, own);
        }
        self.given.clone_from(&self.settings);
        self.ask = Some(self.settings.clone());
    }

    /// Reads the paths once: a list asks for them at every frame.
    fn find_kept(&mut self) {
        let all = std::iter::once(PathBuf::new()).chain(self.skins.iter().cloned());
        let key = |path: &PathBuf| source_key((!path.as_os_str().is_empty()).then_some(path));
        self.kept = all
            .filter(|path| {
                let key = key(path);
                self.saved.skins.contains_key(&key) || self.settings.hud_of(&key).is_some()
            })
            .collect();
    }

    /// What is played now.
    fn played(&self) -> Played {
        let scene = match (self.panel.show, self.panel.category) {
            (Show::Map, _) if self.map.is_some() => None,
            (_, category @ (Category::Elements | Category::Gameplay)) => Some(Some(category)),
            (Show::One, category) if category != Category::Sounds => Some(Some(category)),
            _ => Some(None),
        };
        Played {
            scene,
            recorded: scene.is_none() && self.panel.recorded,
        }
    }
    fn prepare(&mut self, played: Played) -> Result<(), String> {
        if let Some(scene) = played.scene {
            if !self.scenes.iter().any(|known| known.0 == scene) {
                let made = scenes::make(scene)?;
                self.scenes.push((scene, made));
            }
        }
        Ok(())
    }
    fn timeline(&self, played: Played) -> &Timeline {
        let made = |scene| self.scenes.iter().find(|known| known.0 == scene);
        match played.scene {
            Some(scene) => &made(scene).expect("made before it is played").1,
            None => self.map.as_ref().expect("only shown with a beatmap"),
        }
    }

    fn switch_skin(
        &mut self,
        path: PathBuf,
        ctx: &Context,
        ui: &mut ritsu_client::Client,
    ) -> Result<(), String> {
        let skin = (!path.as_os_str().is_empty()).then_some(path);
        if skin == self.skin {
            return Ok(());
        }

        // Load both before committing the preference. An unavailable source or
        // failed write must leave the previous editor (including undo) intact.
        let saved = Designs::read(&self.root)?;
        let mut next = Loaded::open(&self.root, &saved, skin.as_deref(), None)?;
        // Both show the same images.
        let mut game = next.visuals;
        game.prepare(ctx);
        next.visuals = game.twin();
        next.visuals.set_cover(self.cover.clone());
        select_skin(&self.root, skin.as_deref())?;
        ui.install_visuals(game);
        next.panel.keep_view(&self.panel);
        self.skin = skin;
        self.saved = saved;
        self.key = next.key;
        self.skin_name = next.skin_name;
        self.sources = next.sources;
        self.settings.wear(&self.key);
        self.sources.play = self.settings.skin_hud();
        self.cutting = next.cutting;
        self.expect_scorebar();
        self.panel = next.panel;
        self.visuals = next.visuals;
        self.before = None;
        self.hits = Default::default();
        self.heads = Default::default();
        self.find_kept();
        Ok(())
    }

    fn recipe(&self) -> Option<String> {
        match &self.editor {
            Some(e) if e.is_modified() || self.sources.progress_group.is_some() => Some(e.recipe()),
            Some(_) => None,
            None => self.saved.recipe(&self.key).map(str::to_owned),
        }
    }

    fn build(&self, preview: bool) -> Result<Gameplay, String> {
        let mut v = compose(self.skin.as_deref(), &self.sources, self.editor.as_ref())?;
        if preview {
            v.set_cover(self.cover.clone());
        }
        Ok(v)
    }
    /// The skin as its author made it.
    fn untouched(&self) -> Result<Gameplay, String> {
        let mut v = compose(self.skin.as_deref(), &Sources::default(), None)?;
        v.set_cover(self.cover.clone());
        Ok(v)
    }

    fn save_version(&mut self, name: String) -> Result<(), String> {
        if name.trim().is_empty()
            || name.chars().count() > 48
            || name.chars().any(char::is_control)
            || self
                .panel
                .versions
                .keys()
                .any(|v| v.to_lowercase() == name.to_lowercase())
        {
            return Err(ritsu_lang::tr("skin.bad_name").into());
        }
        self.arrivals(true);
        if Designs::read(&self.root)? != self.saved {
            return Err(ritsu_lang::tr("skin.stale").into());
        }
        self.sources.edits.validate()?;
        if let Some(editor) = &self.editor {
            editor.verify_source()?;
        }
        self.build(false)?;
        let version = (
            self.sources.clone(),
            self.editor.as_ref().map(|e| e.recipe()),
        );
        let mut document = self.saved.clone();
        document
            .versions
            .entry(self.key.clone())
            .or_default()
            .insert(name.clone(), version.clone());
        document.persist(&self.root)?;
        self.saved = document;
        self.panel.message = ritsu_lang::fill("skin.kept_version", &[("name", &name)]);
        self.panel.versions.insert(name, version);
        Ok(())
    }
    fn save(&mut self, ui: &mut ritsu_client::Client) -> Result<(), String> {
        self.arrivals(true);
        self.sources.edits.validate()?;
        self.sources.look.validate()?;
        if Designs::read(&self.root)? != self.saved {
            return Err(ritsu_lang::tr("skin.stale").into());
        }
        if let Some(editor) = &self.editor {
            editor.verify_source()?;
        }
        let mut designs = self.saved.clone();
        designs.layout.clone_from(&self.sources.layout);
        designs.prefer_skin = self.sources.prefer_skin;
        let edit = SkinDraft {
            hud: self.sources.edits.clone(),
            components: self.sources.components.clone(),
            sounds: self.sources.sounds.clone(),
            look: self.sources.look.clone(),
            retouches: self.sources.retouches.clone(),
            recipe: self.recipe(),
            progress_group: self.sources.progress_group,
        };
        if edit == SkinDraft::default() {
            designs.skins.remove(&self.key);
        } else {
            designs.skins.insert(self.key.clone(), edit);
        }
        let visuals = self.build(false)?;
        designs.persist(&self.root)?;
        ui.install_visuals(visuals);
        self.saved = designs;
        if self.sources.play != self.settings.skin_hud() {
            let key = self.key.clone();
            self.give_hud(&key, self.sources.play.clone());
        }
        self.find_kept();
        self.panel.message = ritsu_lang::tr("skin.saved").into();
        Ok(())
    }

    /// Writes the skin with its changes in a file of this profile, then opens
    /// it. What a skin file cannot say stays in the changes of the new one.
    fn save_as(
        &mut self,
        name: &str,
        ctx: &Context,
        ui: &mut ritsu_client::Client,
    ) -> Result<(), String> {
        self.arrivals(true);
        let source = self
            .skin
            .clone()
            .ok_or(ritsu_lang::tr("skin.needs_files"))?;
        self.sources.look.validate()?;
        let mut designs = Designs::read(&self.root)?;
        if designs != self.saved {
            return Err(ritsu_lang::tr("skin.stale").into());
        }
        let dir = self.root.join("skins");
        let clean: String = name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || " -_().".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let clean = clean.trim_matches([' ', '.']);
        let file = dir.join(format!("{clean}.osk"));
        if clean.is_empty() || file.exists() {
            return Err(ritsu_lang::tr("skin.bad_name").into());
        }
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        self.panel.export_name = name.to_owned();
        let editor = self.editor.as_ref();
        self.panel
            .export_legacy(&source, editor, &self.sources, &file)?;
        let rest = SkinDraft {
            hud: self.sources.edits.clone(),
            look: self.sources.look.split().1,
            ..Default::default()
        };
        if rest != SkinDraft::default() {
            designs.skins.insert(source_key(Some(&file)), rest);
            designs.persist(&self.root)?;
            self.saved = designs;
        }
        if self.sources.play.is_some() {
            self.give_hud(&source_key(Some(&file)), self.sources.play.clone());
        }
        self.refresh_skins(Some(&file))?;
        self.switch_skin(file, ctx, ui)?;
        self.panel.message = ritsu_lang::fill("skin.made", &[("name", &name)]);
        Ok(())
    }

    fn forget(&mut self, path: &Path) -> Result<(), String> {
        let mut designs = Designs::read(&self.root)?;
        if designs != self.saved {
            return Err(ritsu_lang::tr("skin.stale").into());
        }
        let key = source_key((!path.as_os_str().is_empty()).then_some(path));
        if key == self.key {
            return Ok(());
        }
        if designs.skins.remove(&key).is_some() {
            designs.persist(&self.root)?;
            self.saved = designs;
        }
        if self.settings.hud_of(&key).is_some() {
            self.give_hud(&key, None);
        }
        self.find_kept();
        Ok(())
    }

    fn update(
        &mut self,
        ctx: &Context,
        ui: &mut ritsu_client::Client,
        dirty_audio: &mut bool,
    ) -> Result<bool, String> {
        for head in &mut self.heads {
            head.game.clear_sounds();
        }
        self.arrivals(false);
        if self.covering.is_some() || self.cutting.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
        let current = Sources {
            play: self.settings.skin_hud(),
            ..self.saved.sources(&self.key)
        };
        let dirty =
            self.sources != current || self.saved.recipe(&self.key) != self.recipe().as_deref();
        self.dirty = dirty;
        let old = self.sources.clone();
        let played = self.played();
        self.prepare(played)?;
        let timeline = self.timeline(played);
        let (until, hud) = (timeline.until, timeline.show_hud);
        let can_drag =
            self.visuals.default_bar_visible() && hud && !replaces_artwork(&self.sources);
        let (intent, stage) = self.panel.show(
            ctx,
            Project {
                game: &self.visuals,
                settings: &self.settings,
                items: self.heads[0].state.hud_items(),
                skin: &self.skin_name,
                skins: &self.skins,
                kept: &self.kept,
                active_skin: self.skin.as_deref(),
                until,
                sources: &mut self.sources,
                editor: self.editor.as_mut(),
                editor_error: &self.editor_error,
                dirty,
                has_map: self.map.is_some(),
                has_recording: self.map.as_ref().is_some_and(|map| map.recorded.is_some()),
                can_drag,
            },
        );
        if self.panel.show != self.show {
            self.show = self.panel.show;
            if self.show == Show::Map {
                self.start_map();
            }
        }
        let version = self.panel.save_version.take();
        let new = self.panel.new_skin.take();
        let forget = self.panel.forget.take();
        let switch = self.panel.switch_skin.take();
        let added = self.panel.browse_skin.take();
        // A transform changes only the live layout. Keep the replay clock,
        // textures and both sets of animation state alive during a drag.
        if old.edits != self.sources.edits {
            self.visuals.set_hud_edits(&self.sources.edits)?;
        }
        if old.look != self.sources.look {
            self.visuals.set_look(&self.sources.look)?;
        }
        match intent {
            Intent::Close => return Ok(true),
            Intent::Refresh => {
                self.arrivals(true);
                let files = Sources {
                    edits: self.sources.edits.clone(),
                    look: self.sources.look.clone(),
                    play: self.sources.play.clone(),
                    ..old
                };
                let editor = self.editor.as_ref().filter(|editor| moved(editor));
                if let (true, false, Some(editor)) = (
                    files == self.sources,
                    replaces_artwork(&self.sources),
                    editor,
                ) {
                    self.visuals.apply_bar(editor)?;
                    self.visuals
                        .bind_progress(editor, self.sources.progress_group);
                } else {
                    self.visuals = self.build(true)?;
                    self.hits = Default::default();
                    self.heads = Default::default();
                }
                self.panel.report = self.visuals.diagnostic();
            }
            Intent::Save | Intent::SaveAndClose => {
                self.save(ui)?;
                *dirty_audio = true;
                if intent == Intent::SaveAndClose {
                    return Ok(true);
                }
            }
            Intent::None => {}
        }
        if let Some(name) = version {
            self.save_version(name)?;
        }
        if let Some(path) = forget {
            self.forget(&path)?;
        }
        if let Some(path) = added {
            self.refresh_skins(Some(&path))?;
        }
        if let Some(name) = new {
            self.save_as(&name, ctx, ui)?;
            *dirty_audio = true;
            ctx.request_repaint();
            return Ok(false);
        }
        if let Some(path) = switch {
            self.switch_skin(path, ctx, ui)?;
            *dirty_audio = true;
            ctx.request_repaint();
            return Ok(false);
        }
        if let Some(stage) = stage {
            self.stage(ctx, stage, &ui.player_name())?;
        }
        Ok(false)
    }

    /// Plays the skin under the hole the screen leaves for it.
    fn stage(&mut self, ctx: &Context, stage: Stage, player: &str) -> Result<(), String> {
        let played = self.played();
        self.prepare(played)?;
        if stage.skin.is_some() && self.before.is_none() {
            self.before = Some(self.untouched()?);
        }
        let backdrop = match self.panel.backdrop {
            Backdrop::Dark => Some(egui::Color32::from_rgb(0x0f, 0x0e, 0x16)),
            Backdrop::Light => Some(egui::Color32::from_rgb(0xc9, 0xc5, 0xd6)),
            Backdrop::Map => None,
        };
        let watches = self.panel.watches();
        // The made ones all have the same.
        let bpm = played.scene.map_or(self.bpm, |_| 120.);
        for game in std::iter::once(&mut self.visuals).chain(&mut self.before) {
            game.backdrop = backdrop;
            game.set_bpm(bpm);
            game.stand_in(watches.then_some(player));
            game.prepare(ctx);
        }
        let mut heads = std::mem::take(&mut self.heads);
        let timeline = self.timeline(played);
        let mut plain = self.settings.clone();
        plain.show_hud = timeline.show_hud;
        let mut mine = plain.clone();
        let own = self.panel.tried_hud();
        mine.set_skin_hud(own.unwrap_or_else(|| self.sources.play.clone()));
        plain.set_skin_hud(None);
        let parts = [
            (stage.mine, Some(&self.visuals), &mine),
            (stage.skin, self.before.as_ref(), &plain),
        ];
        for (i, (head, (clip, game, settings))) in heads.iter_mut().zip(parts).enumerate() {
            if let (Some(clip), Some(game)) = (clip, game) {
                if watches && i == 0 {
                    Panel::watch(ctx);
                }
                let place = [stage.rect, clip];
                head.draw(
                    ctx,
                    timeline,
                    settings,
                    game,
                    place,
                    (self.panel.time, played),
                );
            }
        }
        self.heads = heads;
        if watches {
            self.panel.drawn(ctx);
        }
        Ok(())
    }

    pub fn frame(
        &mut self,
        ctx: &Context,
        ui: &mut ritsu_client::Client,
        dirty_audio: &mut bool,
        active: &mut Option<PathBuf>,
    ) -> bool {
        let close = self.update(ctx, ui, dirty_audio).unwrap_or_else(|e| {
            self.panel.message = e;
            // It stays open: what was asked did not happen.
            self.panel.interface = false;
            self.panel.errand = None;
            false
        });
        if *active != self.skin {
            active.clone_from(&self.skin);
        }
        close
    }
}
fn moved(editor: &Editor) -> bool {
    editor.has_moves()
}

impl App {
    /// The workshop, then the bar or the settings over it.
    pub(super) fn workshop_frame(
        &mut self,
        ctx: &Context,
        audio: &mut Audio,
        mut session: Session,
    ) {
        session.follow(&self.settings);
        session.follow_song(self);
        session
            .panel
            .follow_song(self.ui.transport().map(|(at, length, paused)| Heard {
                at: at * 1000.,
                length: length * 1000.,
                playing: !paused,
            }));
        let settings = self.ui.settings_open();
        if !settings {
            self.ui.settings_transition(ctx);
        }
        let mut draw = || {
            session.frame(
                ctx,
                &mut self.ui,
                &mut self.sounds_dirty,
                &mut self.skin_source,
            )
        };
        let close = if settings || ritsu_client::Client::bar_open(ctx) {
            ritsu_client::underlay(ctx, draw)
        } else {
            draw()
        };
        if !close {
            session.preview_hits(&self.lib, self.selected, audio);
        }
        if let Some(sample) = session.panel.audition.take() {
            if let Err(error) = audio.audition(sample) {
                session.panel.message = error;
            }
        }
        let asked = if close {
            session.panel.let_song_go()
        } else {
            session.panel.take_transport()
        };
        if let Some(asked) = asked {
            self.ui.ask_transport(asked);
            ctx.request_repaint();
        }
        let saved = session.ask.take();
        let free = session.panel.at_rest(ctx);
        let barred = !session.panel.full;
        let (interface, errand) = (session.panel.interface, session.panel.errand.take());
        if !close {
            session.panel.errand = errand;
            self.workshop = Some(session);
        } else if interface {
            self.ui.open_interface_workshop(&self.settings);
        } else if let Some(errand) = errand {
            self.ui.arrive(errand);
        }
        if let Some(next) = saved {
            if let Err(why) = self.command(Action::Settings(next), audio) {
                self.ui.warn(why);
            }
        }
        if close {
            return ctx.request_repaint();
        }
        let action = if settings {
            self.draw_layer(ctx, Layer::Settings)
        } else if barred {
            self.draw_layer(ctx, Layer::Bar(free))
        } else {
            return;
        };
        if let (Some(errand), Some(session)) = (self.ui.take_errand(), &mut self.workshop) {
            session.panel.leave_for(errand, session.dirty);
        }
        let chosen = matches!(action, Action::Select(_));
        if let Err(why) = self.command(action, audio) {
            self.error = Some(why);
        }
        if let Some(session) = self.workshop.as_mut().filter(|_| chosen) {
            session.show_song();
        }
    }
}
