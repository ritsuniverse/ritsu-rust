//! Offline workshop. A session owns its simulation and never enters App::start,
//! consumes live inputs, starts audio or writes to the score store.
pub(super) mod check;
mod inventory;
pub(crate) use inventory::{choices, edit_label, index_skins, restore_hidden, select_skin};
#[cfg(test)]
mod tests;

use super::*;
use egui::Rect;
use ritsu_client::{
    fragments::Editor,
    workshop::{Intent, Panel, Project, SoundEdits, Sources},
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
        Sources {
            edits: self
                .skins
                .get(key)
                .map(|s| s.hud.clone())
                .unwrap_or_default(),
            components: self
                .skins
                .get(key)
                .map(|s| s.components.clone())
                .unwrap_or_default(),
            sounds: self
                .skins
                .get(key)
                .map(|s| s.sounds.clone())
                .unwrap_or_default(),
            layout: self.layout.clone(),
            prefer_skin: self.prefer_skin,
            retouches: self.skins.get(key).and_then(|e| e.retouches.clone()),
            progress_group: self.skins.get(key).and_then(|e| e.progress_group),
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
    compose(skin, &sources, None, editor.as_ref())
}

// The player, workshop draft and a freshly opened profile resolve the same
// stack. Only the draft can supply a map override for local inspection.
fn compose(
    skin: Option<&Path>,
    sources: &Sources,
    map: Option<&Path>,
    editor: Option<&Editor>,
) -> Result<Gameplay, String> {
    let mut game = Gameplay::from_sources(skin, sources, map)?;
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
}
impl Timeline {
    fn snapshot<'a>(&'a self, game: &'a Game, objects: &'a [Object]) -> GameplaySnapshot<'a> {
        GameplaySnapshot {
            mods: self.chart.mods,
            config: &self.chart.config,
            settings: &self.settings,
            stats: &game.stats,
            replay: true,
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
    recorded: bool,
}

impl Head {
    fn draw(
        &mut self,
        ctx: &Context,
        timeline: &Timeline,
        visuals: &Gameplay,
        rect: Rect,
        ms: f64,
        recorded: bool,
    ) {
        // Quantise only the preview clock. Rebuilding at fixed 120 Hz gives
        // both views exactly the same history regardless of the window FPS.
        let target = (ms * 0.12).round() as u32;
        if self.rect != Some(rect)
            || self.recorded != recorded
            || self.tick.is_some_and(|t| t > target)
        {
            *self = Self {
                rect: Some(rect),
                recorded,
                ..Default::default()
            };
            self.game.allow_failure_playback = true;
        }
        let frames = if recorded {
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
    title: String,
    local_map: Option<PathBuf>,
    saved: Designs,
    sources: Sources,
    editor: Option<Editor>,
    editor_error: String,
    pub(super) panel: Panel,
    skins: Vec<PathBuf>,
    timeline: Timeline,
    visuals: Gameplay,
    heads: [Head; 2],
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
        let mut editor_error =
            "Choose a Legacy skin with scorebar-bg.png to edit its artwork.".to_owned();
        let mut editor = skin.and_then(|p| Editor::open(p).map_err(|e| editor_error = e).ok());
        let mut panel = Panel::default();
        panel.versions = saved.versions.get(&key).cloned().unwrap_or_default();
        if let (Some(e), Some(recipe)) = (&mut editor, saved.recipe(&key)) {
            if let Err(msg) = e.restore(recipe) {
                panel.message = format!("{msg} Save to replace the old recipe.");
            }
        }
        let mut visuals = compose(skin, &sources, None, editor.as_ref())?;
        visuals.preview_background(background);
        let skin_name = skin
            .and_then(|path| {
                if path.is_dir() {
                    path.file_name()
                } else {
                    path.file_stem()
                }
            })
            .map(|p| p.to_string_lossy().trim().to_owned())
            .unwrap_or_else(|| "Built-in Argon".into());
        panel.export_name = "Ritsu edit".into();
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

impl Session {
    pub fn open(app: &mut App) -> Result<Self, String> {
        let index = app.selected;
        app.lib.select_linked(index)?;
        let file = app
            .lib
            .files
            .get(index)
            .ok_or("Select a difficulty first")?;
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
        let (chart, map) = if let Some(store) = app.lib.linked_for(index) {
            (
                Chart::load_with_config(
                    &store.resolve(file)?,
                    Some((PathBuf::new(), app.lib.covers[index].clone())),
                    &config,
                )?,
                None,
            )
        } else {
            (
                Chart::load_with_config(file, None, &config)?,
                file.parent().map(Path::to_owned),
            )
        };
        if app.lib.ids[index] != chart.id {
            return Err("Map changed. Reopen its folder.".into());
        }
        let recorded = if let Some(record) = record {
            record.validate(&chart.id, chart.info.duration_ms)?;
            Some(record.frames)
        } else {
            None
        };
        let mut session = Self::new(
            app.lib.dir.clone(),
            app.skin_source.clone(),
            chart,
            map,
            recorded,
            app.settings.clone(),
        )?;
        session.panel.library = true;
        Ok(session)
    }

    fn new(
        root: PathBuf,
        skin: Option<PathBuf>,
        chart: Chart,
        local_map: Option<PathBuf>,
        recorded: Option<Vec<Frame>>,
        settings: Settings,
    ) -> Result<Self, String> {
        if !(1.0..=3_600_000.).contains(&chart.info.duration_ms) {
            return Err("Workshop previews support maps up to one hour.".into());
        }
        let generated = trace::generate(&chart, "clean");
        let saved = Designs::read(&root)?;
        let Loaded {
            key,
            sources,
            editor,
            editor_error,
            mut panel,
            visuals,
            skin_name,
        } = Loaded::open(&saved, skin.as_deref(), chart.background.as_deref())?;
        let mut settings = settings;
        if !settings.show_hud {
            if panel.message.is_empty() {
                panel.message = "HUD preview enabled. Your gameplay setting is unchanged.".into();
            }
            settings.show_hud = true;
        }
        let skins = inventory::catalogue(&root, skin.as_deref(), &saved, &mut panel);
        panel.recorded = recorded.is_some();
        let title = format!("{}   [{}]", chart.info.title, chart.info.version);
        let first = chart.objects[0].start.max(0.);
        panel.time = [
            first + (chart.info.duration_ms - first) * 0.35,
            first + (chart.info.duration_ms - first) * 0.7,
        ];
        Ok(Self {
            root,
            skins,
            skin,
            key,
            skin_name,
            title,
            local_map,
            saved,
            sources,
            editor,
            editor_error,
            panel,
            visuals,
            timeline: Timeline {
                chart,
                generated,
                recorded,
                settings,
            },
            heads: Default::default(),
        })
    }

    fn switch_skin(&mut self, path: PathBuf, ui: &mut ritsu_client::Client) -> Result<(), String> {
        let skin = (!path.as_os_str().is_empty()).then_some(path);
        if skin == self.skin {
            return Ok(());
        }

        // Load both before committing the preference. An unavailable source or
        // failed write must leave the previous editor (including undo) intact.
        let saved = Designs::read(&self.root)?;
        let mut next = Loaded::open(
            &saved,
            skin.as_deref(),
            self.timeline.chart.background.as_deref(),
        )?;
        let game = compose(skin.as_deref(), &next.sources, None, next.editor.as_ref())?;
        select_skin(&self.root, skin.as_deref())?;
        ui.install_visuals(game);
        next.panel.time = self.panel.time;
        next.panel.recorded = self.panel.recorded;
        next.panel.alternate = self.panel.alternate;
        next.panel.pair = self.panel.pair;
        next.panel.aspect = self.panel.aspect;
        next.panel.library = self.panel.library;
        next.panel.category = self.panel.category;
        next.panel.canvas.snap = self.panel.canvas.snap;
        self.skin = skin;
        self.saved = saved;
        self.key = next.key;
        self.skin_name = next.skin_name;
        self.sources = next.sources;
        self.editor = next.editor;
        self.editor_error = next.editor_error;
        self.panel = next.panel;
        self.visuals = next.visuals;
        self.heads = Default::default();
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
        let original = preview && self.panel.original;
        let sources = if original {
            Sources::default()
        } else {
            self.sources.clone()
        };
        let map = if preview && self.panel.map_preview && !original {
            self.local_map.as_deref()
        } else {
            None
        };
        let mut v = compose(
            self.skin.as_deref(),
            &sources,
            map,
            self.editor.as_ref().filter(|_| !original),
        )?;
        if preview {
            v.preview_background(self.timeline.chart.background.as_deref());
        }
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
            return Err("Choose a unique version name".into());
        }
        if Designs::read(&self.root)? != self.saved {
            return Err("Workshop changed on disk. Reopen before saving.".into());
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
        self.panel.message = format!("Saved version {name}");
        self.panel.versions.insert(name, version);
        Ok(())
    }
    fn save(&mut self, ui: &mut ritsu_client::Client) -> Result<(), String> {
        self.sources.edits.validate()?;
        if Designs::read(&self.root)? != self.saved {
            return Err("Workshop changed on disk. Reopen before saving.".into());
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
        self.panel.message = "Saved to this Ritsu profile.".into();
        Ok(())
    }

    fn output(&mut self, export: bool) -> Result<(), String> {
        let dir = self.root.join("exports");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        if export {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|e| e.to_string())?
                .as_millis();
            let file = dir.join(format!("Ritsu-{now}.osk"));
            self.panel.export_legacy(
                self.skin.as_deref().ok_or("Choose a Legacy skin first.")?,
                self.editor.as_ref(),
                &self.sources,
                &file,
            )?;
            self.panel.message = format!("Exported {}", file.display());
        } else {
            #[cfg(windows)]
            std::process::Command::new("explorer.exe")
                .arg(&dir)
                .spawn()
                .map_err(|e| e.to_string())?;
            self.panel.message = dir.display().to_string();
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
        let compare = self.panel.original;
        let map = self.panel.map_preview;
        let can_drag = self.visuals.default_bar_visible()
            && self.timeline.settings.show_hud
            && !replaces_artwork(&self.sources);
        let (intent, regions) = self.panel.show(
            ctx,
            Project {
                items: self.heads[0].state.hud_items(),
                item_view: self.heads[0].rect,
                title: &self.title,
                skin: &self.skin_name,
                skins: &self.skins,
                active_skin: self.skin.as_deref(),
                until: self.timeline.chart.info.duration_ms,
                sources: &mut self.sources,
                editor: self.editor.as_mut(),
                editor_error: &self.editor_error,
                dirty,
                has_recording: self.timeline.recorded.is_some(),
                local_map: self.local_map.is_some(),
                can_drag,
            },
        );
        if let Some(name) = self.panel.save_version.take() {
            self.save_version(name)?;
        }
        let switch = self.panel.switch_skin.take();
        let added = self.panel.browse_skin.take();
        if std::mem::take(&mut self.panel.refresh_skins) || added.is_some() {
            self.refresh_skins(added.as_deref())?;
        }
        // A transform changes only the live layout. Keep the replay clock,
        // textures and both sets of animation state alive during a drag.
        if old.edits != self.sources.edits && !self.panel.original {
            self.visuals.set_hud_edits(&self.sources.edits)?;
        }
        match intent {
            Intent::Close => return Ok(true),
            Intent::Refresh => {
                if old == self.sources
                    && compare == self.panel.original
                    && map == self.panel.map_preview
                    && !self.panel.original
                    && !replaces_artwork(&self.sources)
                    && self.editor.as_ref().is_some_and(moved)
                {
                    let editor = self.editor.as_ref().unwrap();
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
            Intent::Export => self.output(true)?,
            Intent::OutputFolder => self.output(false)?,
            Intent::None => {}
        }
        if let Some(path) = switch {
            self.switch_skin(path, ui)?;
            *dirty_audio = true;
            ctx.request_repaint();
            return Ok(false);
        }
        self.visuals.prepare(ctx);
        // Populate HUD layers once even when the library covers the stage.
        if self.panel.library && regions.is_empty() && self.heads[0].rect.is_none() {
            self.heads[0].draw(
                ctx,
                &self.timeline,
                &self.visuals,
                Rect::from_min_size(egui::pos2(-4096., -4096.), egui::vec2(1280., 720.)),
                0.,
                self.panel.recorded,
            );
            ctx.request_repaint();
        }
        for (i, rect) in regions.into_iter().enumerate() {
            self.heads[i].draw(
                ctx,
                &self.timeline,
                &self.visuals,
                rect,
                self.panel.time[i],
                self.panel.recorded,
            );
        }
        Ok(false)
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
