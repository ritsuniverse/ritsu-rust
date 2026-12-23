//! Offline workshop. A session owns its simulation and never enters App::start,
//! consumes live inputs, starts audio or writes to the score store.
pub(super) mod check;
#[cfg(test)]
mod tests;

use super::*;
use egui::Rect;
use ritsu_client::{
    fragments::Editor,
    workshop::{Intent, Panel, Project, Sources},
    Gameplay, GameplayState,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

#[derive(Default, Serialize, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
struct SkinDraft {
    #[serde(
        default,
        skip_serializing_if = "ritsu_client::hud_edit::Edits::is_empty"
    )]
    hud: ritsu_client::hud_edit::Edits,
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
                if f.metadata().map_err(|e| e.to_string())?.len() > 4 * 1024 * 1024 {
                    return Err("Workshop document is too large".into());
                }
                serde_json::from_reader(f).map_err(|e| format!("Cannot read workshop-v1.json. {e}"))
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
        if bytes.len() > 4 * 1024 * 1024 {
            return Err("Workshop document is too large".into());
        }
        atomic(&root.join("workshop-v1.json"), &bytes)
    }
}

pub(super) fn saved_visuals(root: &Path, skin: Option<&Path>) -> Result<Gameplay, String> {
    let designs = Designs::read(root)?;
    let key = source_key(skin);
    let editor = if let (Some(recipe), Some(path)) = (designs.recipe(&key), skin) {
        let mut editor = Editor::open(path)?;
        editor.restore(recipe)?;
        Some(editor)
    } else {
        None
    };
    compose(skin, &designs.sources(&key), None, editor.as_ref())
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
            self.game.sounds.clear();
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
    panel: Panel,
    timeline: Timeline,
    visuals: Gameplay,
    heads: [Head; 2],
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
        let (chart, map) = if let Some(store) = &app.lib.linked {
            (
                Chart::load_with_media(
                    &store.resolve(file)?,
                    Some((PathBuf::new(), app.lib.covers[index].clone())),
                )?,
                None,
            )
        } else {
            (Chart::load(file)?, file.parent().map(Path::to_owned))
        };
        if app.lib.ids[index] != chart.id {
            return Err("Map changed. Reopen its folder.".into());
        }
        let recorded = if app.lib.has(index) {
            Some(app.lib.read(&chart)?.frames)
        } else {
            None
        };
        Self::new(
            app.lib.dir.clone(),
            app.skin_source.clone(),
            chart,
            map,
            recorded,
            app.settings.clone(),
        )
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
        let key = source_key(skin.as_deref());
        let sources = saved.sources(&key);
        let mut editor_error =
            "Choose a Legacy skin with scorebar-bg.png to edit its artwork.".to_owned();
        let mut editor = skin
            .as_deref()
            .and_then(|p| Editor::open(p).map_err(|e| editor_error = e).ok());
        let mut panel = Panel::default();
        let mut settings = settings;
        if !settings.show_hud {
            panel.message = "HUD preview enabled. Your gameplay setting is unchanged.".into();
            settings.show_hud = true;
        }
        if let (Some(e), Some(recipe)) = (&mut editor, saved.recipe(&key)) {
            if let Err(msg) = e.restore(recipe) {
                panel.message = format!("{msg} Save to replace the old recipe.");
            }
        }
        let mut visuals = compose(skin.as_deref(), &sources, None, editor.as_ref())?;
        visuals.preview_background(chart.background.as_deref());
        let skin_name = skin
            .as_deref()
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
        panel.report = visuals.diagnostic();
        panel.recorded = recorded.is_some();
        let title = format!("{}   [{}]", chart.info.title, chart.info.version);
        let first = chart.objects[0].start.max(0.);
        panel.time = [
            first + (chart.info.duration_ms - first) * 0.35,
            first + (chart.info.duration_ms - first) * 0.7,
        ];
        Ok(Self {
            root,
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
            self.editor
                .as_ref()
                .ok_or("No scorebar")?
                .export(&file, self.panel.export_name.trim())?;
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
        let (intent, regions) = self.panel.show(
            ctx,
            Project {
                items: self.heads[0].state.hud_items(),
                item_view: self.heads[0].rect,
                title: &self.title,
                skin: &self.skin_name,
                until: self.timeline.chart.info.duration_ms,
                sources: &mut self.sources,
                editor: self.editor.as_mut(),
                editor_error: &self.editor_error,
                dirty,
                has_recording: self.timeline.recorded.is_some(),
                local_map: self.local_map.is_some(),
                can_drag: self.visuals.default_bar_visible() && self.timeline.settings.show_hud,
            },
        );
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
        self.visuals.prepare(ctx);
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
    ) -> bool {
        self.update(ctx, ui, dirty_audio).unwrap_or_else(|e| {
            self.panel.message = e;
            false
        })
    }
}
fn moved(editor: &Editor) -> bool {
    editor.has_moves()
}
