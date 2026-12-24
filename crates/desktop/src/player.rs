//! Active local profile. Framing follows LocalBannerFraming.cs (MIT).
use super::{atomic, App, Audio, Context};
use egui::{vec2, Color32, Rect, Vec2};
use std::{
    io::{Cursor, Read},
    path::Path,
    sync::Arc,
};
const BANNER: &str = "profile-banner-v1.bin";
const LIMIT: u64 = 16 * 1024 * 1024;
#[derive(Clone)]
struct Banner {
    data: Arc<[u8]>,
    texture: egui::TextureHandle,
    focal: Vec2,
    zoom: f32,
}
fn read_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let mut buf = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut buf))
        .map_err(|e| e.to_string())?;
    if buf.len() as u64 > LIMIT {
        return Err("Choose a PNG or JPEG up to 16 MiB".into());
    }
    Ok(buf)
}
fn framing(area: Vec2, size: Vec2, zoom: f32, focus: Vec2) -> Rect {
    let draw = size * (area.x / size.x).max(area.y / size.y) * zoom.clamp(1., 4.);
    let margin = (area / draw * 0.5).min(Vec2::splat(0.5));
    let center = focus.max(margin).min(Vec2::splat(1.) - margin);
    Rect::from_center_size(center.to_pos2(), area / draw)
}
impl Banner {
    fn load(ctx: &Context, data: Vec<u8>) -> Result<Self, String> {
        let mut reader = image::ImageReader::new(Cursor::new(&data))
            .with_guessed_format()
            .map_err(|e| e.to_string())?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        limits.max_alloc = Some(128 * 1024 * 1024);
        reader.limits(limits);
        let img = reader
            .decode()
            .map_err(|_| "Invalid or oversized banner")?
            .thumbnail(2560, 1440)
            .into_rgba8();
        let pic = egui::ColorImage::from_rgba_unmultiplied(
            [img.width() as usize, img.height() as usize],
            img.as_raw(),
        );
        Ok(Self {
            texture: ctx.load_texture("local-banner", pic, egui::TextureOptions::LINEAR),
            data: data.into(),
            zoom: 1.,
            focal: Vec2::splat(0.5),
        })
    }
    fn read(ctx: &Context, root: &Path) -> Result<Option<Self>, String> {
        let path = root.join(BANNER);
        if !path.try_exists().map_err(|e| e.to_string())? {
            return Ok(None);
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(LIMIT + 17).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes == b"NONE" {
            return Ok(None);
        }
        if bytes.len() <= 16 || bytes.len() as u64 > LIMIT + 16 || &bytes[..4] != b"RBN1" {
            return Err("Invalid profile banner".into());
        }
        let value = |i: usize| f32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
        let (x, y, z) = (value(4), value(8), value(12));
        if !(0.0..=1.).contains(&x) || !(0.0..=1.).contains(&y) || !(1.0..=4.).contains(&z) {
            return Err("Invalid banner framing".into());
        }
        let mut b = Self::load(ctx, bytes.split_off(16))?;
        b.focal = vec2(x, y);
        b.zoom = z;
        Ok(Some(b))
    }
    fn save(&self, root: &Path) -> Result<(), String> {
        let mut b = b"RBN1".to_vec();
        for v in [self.focal.x, self.focal.y, self.zoom] {
            b.extend(v.to_le_bytes());
        }
        b.extend_from_slice(&self.data);
        atomic(&root.join(BANNER), &b)
    }
}
#[derive(Default)]
pub(super) struct Page {
    pub open: bool,
    admin: bool,
    loaded: bool,
    cover: Option<Banner>,
    draft: Option<Banner>,
    message: String,
}
impl Page {
    fn banner(&mut self, ui: &mut egui::Ui, root: &Path) -> Result<(), String> {
        if !self.loaded {
            self.loaded = true;
            self.cover = Banner::read(ui.ctx(), root)?;
        }
        let width = ui.available_width().max(1.);
        let editing = self.draft.is_some();
        let (rect, response) = ui.allocate_exact_size(
            vec2(width, (width / 5.).clamp(72., 180.)),
            if editing {
                egui::Sense::drag()
            } else {
                egui::Sense::hover()
            },
        );
        ui.painter()
            .rect_filled(rect, 8., Color32::from_rgb(57, 44, 86));
        if let Some(b) = self.draft.as_mut().or(self.cover.as_mut()) {
            let size = b.texture.size_vec2();
            let mut uv = framing(rect.size(), size, b.zoom, b.focal);
            if editing && response.dragged() {
                uv = framing(
                    rect.size(),
                    size,
                    b.zoom,
                    uv.center().to_vec2() - response.drag_delta() * uv.size() / rect.size(),
                );
                b.focal = uv.center().to_vec2();
            }
            ui.painter().image(b.texture.id(), rect, uv, Color32::WHITE);
        } else {
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "RITSU",
                egui::FontId::proportional(26.),
                Color32::from_white_alpha(160),
            );
        }
        let mut save = false;
        let mut cancel = false;
        let mut choose = false;
        let mut remove = false;
        ui.horizontal_wrapped(|ui| {
            if let Some(b) = &mut self.draft {
                ui.label("Drag to frame");
                ui.add(egui::Slider::new(&mut b.zoom, 1.0..=4.).text("Zoom"));
                save = ui.button("Save banner").clicked();
                cancel = ui.button("Cancel").clicked();
            } else {
                choose = ui.small_button("Change banner").clicked();
                if self.cover.is_some() {
                    if ui.small_button("Reframe").clicked() {
                        self.draft = self.cover.clone();
                    }
                    remove = ui.small_button("Remove banner").clicked();
                }
            }
        });
        if choose {
            if let Some(path) = ritsu_client::choose_profile_image() {
                self.draft = Some(Banner::load(ui.ctx(), read_bytes(&path)?)?);
                self.message.clear();
            }
        }
        if remove {
            atomic(&root.join(BANNER), b"NONE")?;
            self.cover = None;
        }
        if save {
            if let Some(b) = &self.draft {
                b.save(root)?;
                self.cover = self.draft.take();
                self.message.clear();
            }
        }
        if cancel {
            self.draft = None;
        }
        Ok(())
    }
}
impl App {
    pub(super) fn open_player(&mut self, compare: bool, admin: bool) {
        self.statistics = Default::default();
        self.statistics.mode = self.modes.mode;
        self.score_admin = Default::default();
        if compare {
            self.statistics.compare();
        }
        self.player.open = true;
        self.player.admin = admin;
        self.player.message.clear();
    }
    pub(super) fn player_frame(&mut self, ctx: &Context, audio: &mut Audio) {
        let mut close = false;
        let mut manage = false;
        let mut speed = false;
        let mut picked = None;
        let mut switch = None;
        let mut reorder = None;
        let size = ctx.screen_rect().size();
        let response = egui::Modal::new("local-player-page".into()).show(ctx, |ui| {
            ui.set_width((size.x - 52.).clamp(190., 950.));
            ui.horizontal_wrapped(|ui| {
                ui.heading("Local profile");
                if ui.button("Manage profiles").clicked() {
                    manage = true;
                }
                if ui.button("New speedrun").clicked() {
                    speed = true;
                }
                close = ui.button("Close").clicked();
            });
            egui::ScrollArea::vertical()
                .id_salt(("profile-content", self.player.admin))
                .max_height((size.y - 116.).max(96.))
                .show(ui, |ui| {
                    if let Err(e) = self.player.banner(ui, &self.lib.dir) {
                        self.player.message = e;
                    }
                    ui.horizontal_wrapped(|ui| {
                        if let Some(id) = self.ui.player_avatar(ctx) {
                            ui.image((id, Vec2::splat(52.)));
                        }
                        ui.heading(self.ui.player_name());
                        ui.label(&self.ui.command_book().country);
                        if ui.small_button("Change avatar").clicked() {
                            if let Some(path) = ritsu_client::choose_profile_image() {
                                self.player.message =
                                    self.profile_picture(&path, true).err().unwrap_or_default();
                            }
                        }
                        let (current, list) = self.ui.player_list();
                        if list.len() > 1 {
                            egui::ComboBox::from_id_salt("change-profile")
                                .selected_text("Switch profile")
                                .show_ui(ui, |ui| {
                                    for (index, (id, name)) in list.iter().enumerate() {
                                        ui.horizontal(|ui| {
                                            if ui
                                                .add_enabled(index > 0, egui::Button::new("↑"))
                                                .clicked()
                                            {
                                                reorder = Some((index, index - 1));
                                            }
                                            if ui
                                                .add_enabled(
                                                    index + 1 < list.len(),
                                                    egui::Button::new("↓"),
                                                )
                                                .clicked()
                                            {
                                                reorder = Some((index, index + 1));
                                            }
                                            if ui.selectable_label(id == current, name).clicked()
                                                && id != current
                                            {
                                                switch = Some(id.clone());
                                            }
                                        });
                                    }
                                });
                        }
                    });
                    if let Some(label) = self.ui.speedrun_label() {
                        ui.colored_label(Color32::LIGHT_GREEN, label);
                    }
                    if !self.profile_modes(ui) {
                        return;
                    }
                    if self.statistics.mode.is_none() {
                        let (pp, acc, n) = self.ui.profile_summary();
                        if self.settings.show_hit_accuracy {
                            if let Some(total) = self.ui.total_hit_accuracy() {
                                ui.label(format!("{total:.2}% total hit accuracy"));
                            }
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(
                                Color32::from_rgb(255, 131, 180),
                                format!(
                                    "osu!standard   {pp:.2} pp   ·   {acc:.2}%   ·   {n} plays"
                                ),
                            );
                            if let Some(rank) =
                                ritsu_contracts::profiles::ranks::estimate("osu", pp)
                            {
                                ui.label(format!("Estimated #{rank}"));
                            }
                        });
                    }
                    if !self.player.message.is_empty() {
                        ui.colored_label(Color32::LIGHT_RED, &self.player.message);
                    }
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .selectable_label(!self.player.admin, "Statistics and comparisons")
                            .clicked()
                        {
                            self.player.admin = false;
                            if self.statistics.mode.is_none() {
                                self.statistics = Default::default();
                            }
                        }
                        if ui
                            .selectable_label(self.player.admin, "Scores and PP")
                            .clicked()
                        {
                            self.player.admin = true;
                        }
                    });
                    picked = if self.player.admin {
                        self.score_admin_ui(ui)
                    } else {
                        self.statistics_ui(ui)
                    };
                });
        });
        if let Some((a, b)) = reorder {
            if let Err(e) = self.reorder_player(a, b) {
                self.player.message = e;
            }
        }
        let export = self.score_admin.export.take();
        if close || response.should_close() || manage || picked.is_some() || export.is_some() {
            self.player.draft = None;
            self.player.open = false;
            if manage {
                if !self.ui.settings_open() {
                    self.ui.open_settings(&self.settings);
                }
                self.ui.select_settings_category("Local profiles");
            }
            if let Some(i) = picked.or(export) {
                if let Some(h) = self.statistics.native() {
                    if let Some(p) = h.book.plays.get(i) {
                        if let Some(filename) = p.replay.clone() {
                            let action = ritsu_contracts::Action::NativeReplay(
                                h.mode,
                                p.map.clone(),
                                filename,
                                export.is_some(),
                            );
                            if let Err(e) = self.command(action, audio) {
                                self.ui.notify(e);
                            }
                        }
                    }
                } else {
                    self.ui.score_details(i);
                }
            }
        } else if speed || switch.is_some() {
            if !self.ui.can_leave_preferences(&self.settings) {
                self.player.message =
                    "Apply or cancel your settings before changing profiles.".into();
                return;
            }
            if let Some(id) = switch {
                if let Err(e) = self.local_action(ritsu_contracts::LocalAction::Switch(id), audio) {
                    self.player.message = e;
                }
            } else {
                self.player.open = false;
                self.player.draft = None;
                self.open_speedrun_for(
                    self.statistics
                        .mode
                        .unwrap_or(ritsu_contracts::profiles::Ruleset::Osu),
                );
            }
        }
    }
}

impl App {
    fn reorder_player(&mut self, a: usize, b: usize) -> Result<(), String> {
        let root = self.lib.dir.parent().ok_or("Missing profiles folder")?;
        let (current, list) = self.ui.player_list();
        let mut next = super::preferences::profiles(root);
        if next != list || a >= next.len() || b >= next.len() {
            return Err("Profile list changed. Reopen the profile.".into());
        }
        next.swap(a, b);
        let ids: Vec<_> = next.iter().map(|(id, _)| id).collect();
        atomic(
            &root.join("profile-order.json"),
            &serde_json::to_vec(&ids).map_err(|e| e.to_string())?,
        )?;
        self.ui.set_profiles(current.to_string(), next);
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn banner_framing_keeps_edges_covered_and_saves_per_profile() {
        for size in [vec2(1., 500.), vec2(500., 1.), vec2(1920., 1080.)] {
            for focus in [Vec2::ZERO, Vec2::splat(1.)] {
                let uv = framing(vec2(780., 160.), size, 3.8, focus);
                assert!(
                    uv.min.x >= -0.00001
                        && uv.min.y >= -0.00001
                        && uv.max.x <= 1.00001
                        && uv.max.y <= 1.00001
                );
            }
        }
        let tmp = tempfile::tempdir().unwrap();
        let ctx = Context::default();
        let mut data = Cursor::new(Vec::new());
        image::RgbaImage::new(60, 40)
            .write_to(&mut data, image::ImageFormat::Png)
            .unwrap();
        let mut banner = Banner::load(&ctx, data.into_inner()).unwrap();
        banner.focal = vec2(0.7, 0.2);
        banner.zoom = 2.3;
        banner.save(tmp.path()).unwrap();
        let copy = Banner::read(&ctx, tmp.path()).unwrap().unwrap();
        assert_eq!(copy.focal, banner.focal);
        assert_eq!(copy.zoom, banner.zoom);
        assert!(Banner::read(&ctx, &tmp.path().join("other"))
            .unwrap()
            .is_none());
        atomic(&tmp.path().join(BANNER), b"bad").unwrap();
        assert!(Banner::read(&ctx, tmp.path()).is_err());
    }
    #[test]
    fn profile_actions_draw_in_a_narrow_window_and_reordering_survives_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = App::new(tmp.path().join("local-001"), None).unwrap();
        let other = crate::preferences::create(tmp.path(), "New", None).unwrap();
        app.init_profiles();
        app.reorder_player(0, 1).unwrap();
        assert_eq!(
            crate::preferences::profiles(tmp.path())[0].0,
            other.file_name().unwrap().to_str().unwrap()
        );
        let ctx = Context::default();
        let mut audio = Audio::default();
        app.command(ritsu_contracts::Action::PlayerProfile, &mut audio)
            .unwrap();
        for (compare, admin) in [(false, false), (true, false), (false, true)] {
            app.open_player(compare, admin);
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(480., 360.))),
                ..Default::default()
            };
            let output = ctx.run(raw, |ctx| app.frame(ctx, &mut audio));
            assert!(!output.shapes.is_empty());
            assert!(app.player.open);
        }
    }
}
