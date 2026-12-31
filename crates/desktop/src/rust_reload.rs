use ritsu_client::VisualPatch;
use std::{
    fs,
    path::PathBuf,
    sync::mpsc::{self, Receiver, SyncSender},
    time::Duration,
};

pub(super) struct RustWatcher {
    requests: SyncSender<()>,
    retire: mpsc::Sender<VisualPatch>,
    results: Receiver<Result<VisualPatch, String>>,
    error: Option<String>,
    next_poll: f64,
}

impl RustWatcher {
    pub fn new(path: PathBuf) -> Result<Self, String> {
        if !path.is_file() {
            return Err(format!("Missing {}", path.display()));
        }
        let (requests, polls) = mpsc::sync_channel(1);
        let (retire, retired) = mpsc::channel::<VisualPatch>();
        let (publish, results) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("rust-reload".into())
            .spawn(move || {
                let mut previous = None;
                while polls.recv().is_ok() {
                    for old in retired.try_iter() {
                        drop(old);
                    }
                    let source = fs::read_to_string(&path).map_err(|e| e.to_string());
                    if previous.as_ref() == Some(&source) {
                        continue;
                    }
                    previous = Some(source.clone());
                    let result = match source {
                        Ok(text) => {
                            std::thread::sleep(Duration::from_millis(100));
                            if fs::read_to_string(&path).as_ref().ok() != Some(&text) {
                                previous = None;
                                continue;
                            }
                            let patch = VisualPatch::compile(&text);
                            if fs::read_to_string(&path).as_ref().ok() != Some(&text) {
                                previous = None;
                                continue;
                            }
                            patch
                        }
                        Err(error) => Err(error),
                    };
                    if publish.send(result).is_err() {
                        return;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            requests,
            retire,
            results,
            error: None,
            next_poll: 0.,
        })
    }

    pub fn frame(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if let Ok(result) = self.results.try_recv() {
            match result {
                Ok(patch) => {
                    if let Some(old) = patch.install() {
                        let _ = self.retire.send(old);
                    }
                    self.error = None;
                }
                Err(error) => self.error = Some(error),
            }
            ctx.request_repaint();
        }
        if now >= self.next_poll {
            self.next_poll = now + 0.25;
            let _ = self.requests.try_send(());
        }
        if let Some(error) = &self.error {
            egui::Area::new(egui::Id::new("rust-reload-error"))
                .order(egui::Order::Tooltip)
                .interactable(false)
                .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(12., -12.))
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_max_width(640.);
                        ui.strong("Rust · visuals.rs");
                        ui.monospace(error);
                    });
                });
        }
    }
}

impl Drop for RustWatcher {
    fn drop(&mut self) {
        VisualPatch::clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{App, Audio};
    use egui::{vec2, Color32, Context, Pos2, RawInput, Rect, Shape};
    use std::time::Instant;

    #[test]
    fn saved_rust_changes_the_rendered_menu_without_recreating_the_app() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("visuals.rs");
        let source = include_str!("../../client/src/visuals.rs");
        let tint = |rgb| {
            format!(
                "pub fn menu_tint(_: f32) -> u32 {{ {rgb} }}\n{}",
                &source[source.find("pub fn menu_response").unwrap()..]
            )
        };
        fs::write(&file, tint("0x123456")).unwrap();
        let mut watcher = RustWatcher::new(file.clone()).unwrap();
        let mut app = App::new(temp.path().join("profile"), None).unwrap();
        app.ui.home();
        let mut audio = Audio::default();
        let ctx = Context::default();
        let mut time = 0.;
        let mut wait_for = |expected: Color32, broken: bool| {
            let start = Instant::now();
            loop {
                time += 0.3;
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.))),
                    time: Some(time),
                    ..Default::default()
                };
                let output = ctx.run(input, |ctx| {
                    watcher.frame(ctx);
                    app.frame(ctx, &mut audio);
                });
                if watcher.error.is_some() == broken && output.shapes.iter().any(|s| {
                    matches!(&s.shape, Shape::Mesh(mesh) if mesh.vertices.len() == 441 && mesh.vertices[0].color == expected)
                }) {
                    return;
                }
                assert!(
                    start.elapsed() < Duration::from_secs(15),
                    "reload timed out: {:?}",
                    watcher.error
                );
                std::thread::sleep(Duration::from_millis(15));
            }
        };
        let first = Color32::from_rgb(0x12, 0x34, 0x56);
        wait_for(first, false);
        fs::write(&file, "pub fn broken(").unwrap();
        wait_for(first, true);
        fs::write(&file, tint("0x654321")).unwrap();
        wait_for(Color32::from_rgb(0x65, 0x43, 0x21), false);
    }
}
