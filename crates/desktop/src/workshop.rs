//! Offline workshop. A session owns its simulation and never enters App::start,
//! consumes live inputs, starts audio or writes to the score store.
pub(super) mod check;
mod inventory;
mod scenes;
pub(crate) use inventory::{choices, edit_label, index_skins, restore_hidden, select_skin};
#[cfg(test)]
mod tests;

use super::*;
use egui::Rect;
use ritsu_client::{
    fragments::Editor,
    look::Look,
    workshop::{Backdrop, Category, Intent, Panel, Project, Show, SoundEdits, Sources, Stage},
    Component, ComponentEdits, Gameplay, GameplayState,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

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
fn source_key(path: Option<&Path>) -> String {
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
        let mut editor = Editor::open(path)?;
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
    settings: Settings,
    /// When it starts again.
    until: f64,
}
impl Timeline {
    fn snapshot<'a>(&'a self, game: &'a Game, objects: &'a [Object]) -> GameplaySnapshot<'a> {
        GameplaySnapshot {
            mods: self.chart.mods,
            config: &self.chart.config,
            settings: &self.settings,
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
        visuals: &Gameplay,
        [rect, clip]: [Rect; 2],
        ms: f64,
        played: Played,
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
            self.game.clear_sounds();
            if tick < target {
                self.game.prepare_objects(chart, time);
                visuals.advance(
                    &mut self.state,
                    rect,
                    &timeline.snapshot(&self.game, self.game.visible_objects()),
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
            &timeline.snapshot(&self.game, self.game.visible_objects()),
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
    settings: Settings,
    /// The selected beatmap, when there is one.
    map: Option<Timeline>,
    bpm: f64,
    background: Option<PathBuf>,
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
    editor: Option<Editor>,
    editor_error: String,
    panel: Panel,
    visuals: Gameplay,
    skin_name: String,
}

impl Loaded {
    fn open(
        saved: &Designs,
        skin: Option<&Path>,
        background: Option<&Path>,
    ) -> Result<Self, String> {
        let key = source_key(skin);
        let sources = saved.sources(&key);
        let mut editor_error = ritsu_lang::tr("skin.no_bar").to_owned();
        let mut editor = skin.and_then(|p| Editor::open(p).map_err(|e| editor_error = e).ok());
        let mut panel = Panel::default();
        panel.versions = saved.versions.get(&key).cloned().unwrap_or_default();
        if let (Some(e), Some(recipe)) = (&mut editor, saved.recipe(&key)) {
            if let Err(msg) = e.restore(recipe) {
                panel.message = format!("{msg} Save to replace the old recipe.");
            }
        }
        let mut visuals = compose(skin, &sources, editor.as_ref())?;
        visuals.preview_background(background);
        let skin_name = skin.map_or_else(
            || "Argon".into(),
            |path| ritsu_client::skin_name(path).trim().to_owned(),
        );
        if let Some(path) = skin.filter(|_| editor.is_none()) {
            panel.remember_source(path);
        }
        panel.report = visuals.diagnostic();

        Ok(Self {
            key,
            sources,
            editor,
            editor_error,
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
        )?;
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
    ) -> Result<Self, String> {
        let saved = Designs::read(&root)?;
        let background = map.as_ref().and_then(|map| map.chart.background.clone());
        let Loaded {
            key,
            sources,
            editor,
            editor_error,
            mut panel,
            visuals,
            skin_name,
        } = Loaded::open(&saved, skin.as_deref(), background.as_deref())?;
        let bpm = map.as_ref().map_or(120., |map| map.bpm);
        let skins = inventory::catalogue(&root, skin.as_deref(), &saved, &mut panel);
        let map = map.map(|map| Timeline {
            generated: trace::generate(&map.chart, "clean"),
            until: map.chart.info.duration_ms,
            chart: map.chart,
            recorded: map.recorded,
            settings: Settings {
                show_hud: true,
                ..settings.clone()
            },
        });
        panel.recorded = map.as_ref().is_some_and(|map| map.recorded.is_some());
        let mut session = Self {
            root,
            skins,
            kept: vec![],
            skin,
            key,
            skin_name,
            saved,
            sources,
            editor,
            editor_error,
            panel,
            visuals,
            before: None,
            settings,
            map,
            bpm,
            background,
            scenes: vec![],
            heads: Default::default(),
            show: Show::One,
        };
        session.find_kept();
        Ok(session)
    }

    /// Reads the paths once: a list asks for them at every frame.
    fn find_kept(&mut self) {
        let all = std::iter::once(PathBuf::new()).chain(self.skins.iter().cloned());
        let key = |path: &PathBuf| source_key((!path.as_os_str().is_empty()).then_some(path));
        self.kept = all
            .filter(|path| self.saved.skins.contains_key(&key(path)))
            .collect();
    }

    /// What is played now.
    fn played(&self) -> Played {
        let scene = match (self.panel.show, self.panel.category) {
            (Show::Map, _) if self.map.is_some() => None,
            (_, Category::Elements) => Some(Some(Category::Elements)),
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
                let made = scenes::make(scene, &self.settings)?;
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

    fn switch_skin(&mut self, path: PathBuf, ui: &mut ritsu_client::Client) -> Result<(), String> {
        let skin = (!path.as_os_str().is_empty()).then_some(path);
        if skin == self.skin {
            return Ok(());
        }

        // Load both before committing the preference. An unavailable source or
        // failed write must leave the previous editor (including undo) intact.
        let saved = Designs::read(&self.root)?;
        let mut next = Loaded::open(&saved, skin.as_deref(), self.background.as_deref())?;
        let game = compose(skin.as_deref(), &next.sources, next.editor.as_ref())?;
        select_skin(&self.root, skin.as_deref())?;
        ui.install_visuals(game);
        next.panel.keep_view(&self.panel);
        self.skin = skin;
        self.saved = saved;
        self.key = next.key;
        self.skin_name = next.skin_name;
        self.sources = next.sources;
        self.editor = next.editor;
        self.editor_error = next.editor_error;
        self.panel = next.panel;
        self.visuals = next.visuals;
        self.before = None;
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
            v.preview_background(self.background.as_deref());
        }
        Ok(v)
    }
    /// The skin as its author made it.
    fn untouched(&self) -> Result<Gameplay, String> {
        let mut v = compose(self.skin.as_deref(), &Sources::default(), None)?;
        v.preview_background(self.background.as_deref());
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
        self.find_kept();
        self.panel.message = ritsu_lang::tr("skin.saved").into();
        Ok(())
    }

    /// Writes the skin with its changes in a file of this profile, then opens
    /// it. What a skin file cannot say stays in the changes of the new one.
    fn save_as(&mut self, name: &str, ui: &mut ritsu_client::Client) -> Result<(), String> {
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
        self.refresh_skins(Some(&file))?;
        self.switch_skin(file, ui)?;
        self.panel.message = ritsu_lang::fill("skin.made", &[("name", &name)]);
        Ok(())
    }

    fn forget(&mut self, path: &Path) -> Result<(), String> {
        let mut designs = Designs::read(&self.root)?;
        if designs != self.saved {
            return Err(ritsu_lang::tr("skin.stale").into());
        }
        let key = source_key((!path.as_os_str().is_empty()).then_some(path));
        if key != self.key && designs.skins.remove(&key).is_some() {
            designs.persist(&self.root)?;
            self.saved = designs;
            self.find_kept();
        }
        Ok(())
    }

    fn update(
        &mut self,
        ctx: &Context,
        ui: &mut ritsu_client::Client,
        dirty_audio: &mut bool,
    ) -> Result<bool, String> {
        let current = self.saved.sources(&self.key);
        let dirty =
            self.sources != current || self.saved.recipe(&self.key) != self.recipe().as_deref();
        let old = self.sources.clone();
        let played = self.played();
        self.prepare(played)?;
        let timeline = self.timeline(played);
        let (until, hud) = (timeline.until, timeline.settings.show_hud);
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
            if let (Show::Map, Some(map)) = (self.show, &self.map) {
                // Past the introduction, where something happens.
                let first = map.chart.objects[0].start.max(0.);
                self.panel.time = first + (map.until - first) * 0.35;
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
                let files = Sources {
                    edits: self.sources.edits.clone(),
                    look: self.sources.look.clone(),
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
            self.save_as(&name, ui)?;
            *dirty_audio = true;
            ctx.request_repaint();
            return Ok(false);
        }
        if let Some(path) = switch {
            self.switch_skin(path, ui)?;
            *dirty_audio = true;
            ctx.request_repaint();
            return Ok(false);
        }
        if let Some(stage) = stage {
            self.stage(ctx, stage)?;
        }
        Ok(false)
    }

    /// Plays the skin under the hole the screen leaves for it.
    fn stage(&mut self, ctx: &Context, stage: Stage) -> Result<(), String> {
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
        // The made ones all have the same.
        let bpm = played.scene.map_or(self.bpm, |_| 120.);
        for game in std::iter::once(&mut self.visuals).chain(&mut self.before) {
            game.backdrop = backdrop;
            game.set_bpm(bpm);
            game.prepare(ctx);
        }
        let mut heads = std::mem::take(&mut self.heads);
        let parts = [
            (stage.mine, Some(&self.visuals)),
            (stage.skin, self.before.as_ref()),
        ];
        for (head, (clip, game)) in heads.iter_mut().zip(parts) {
            if let (Some(clip), Some(game)) = (clip, game) {
                let place = [stage.rect, clip];
                head.draw(
                    ctx,
                    self.timeline(played),
                    game,
                    place,
                    self.panel.time,
                    played,
                );
            }
        }
        self.heads = heads;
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
