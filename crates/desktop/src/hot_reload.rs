use ritsu_client::{Client, MenuUpdate};
use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, SyncSender},
    time::Duration,
};

const FILES: [&str; 3] = ["motion.json", "silk.png", "circle.png"];
type Change = (usize, Result<MenuUpdate, String>);

pub(super) struct Watcher {
    next_poll: f64,
    poll: SyncSender<()>,
    changes: Receiver<Change>,
    errors: [Option<String>; 3],
}

fn read(path: &Path, name: &str) -> Result<MenuUpdate, String> {
    let limit = if name == "motion.json" {
        4096
    } else {
        16 * 1024 * 1024
    };
    let mut bytes = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("File too large".into());
    }
    if name == "motion.json" {
        return MenuUpdate::motion(&bytes);
    }
    let mut reader = image::ImageReader::with_format(Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().map_err(|e| e.to_string())?.into_rgba8();
    Ok(if name == "circle.png" {
        MenuUpdate::circle(image)
    } else {
        MenuUpdate::silk(image)
    })
}

impl Watcher {
    pub fn new(dir: PathBuf) -> Result<Self, String> {
        if !dir.is_dir() {
            return Err("Run --hot-reload from the Ritsu Rust workspace root".into());
        }
        let (poll, requests) = mpsc::sync_channel(1);
        let (send, changes) = mpsc::sync_channel(3);
        std::thread::Builder::new()
            .name("menu-reload".into())
            .spawn(move || {
                let mut versions = [None; 3];
                while requests.recv().is_ok() {
                    for (i, name) in FILES.into_iter().enumerate() {
                        let path = dir.join(name);
                        let stamp = fs::metadata(&path)
                            .ok()
                            .map(|m| (m.modified().ok(), m.len()));
                        if versions[i] == Some(stamp) {
                            continue;
                        }
                        versions[i] = Some(stamp);
                        if send.send((i, read(&path, name))).is_err() {
                            return;
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            next_poll: 0.,
            poll,
            changes,
            errors: Default::default(),
        })
    }

    pub fn frame(&mut self, ctx: &egui::Context, client: &mut Client) {
        if !client.is_home() {
            return;
        }
        let now = ctx.input(|i| i.time);
        if now >= self.next_poll {
            self.next_poll = now + 0.2;
            let _ = self.poll.try_send(());
        }
        ctx.request_repaint_after(Duration::from_secs_f64((self.next_poll - now).max(0.)));
        for (index, change) in self.changes.try_iter() {
            let name = FILES[index];
            self.errors[index] = match change {
                Ok(update) => {
                    client.apply_menu_update(ctx, update);
                    None
                }
                Err(error) => Some(format!("{name}: {error}")),
            };
        }
        if self.errors.iter().any(Option::is_some) {
            egui::Area::new(egui::Id::new("hot-reload-errors"))
                .order(egui::Order::Tooltip)
                .interactable(false)
                .fixed_pos(egui::pos2(12., 12.))
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        for error in self.errors.iter().flatten() {
                            ui.label(error);
                        }
                    });
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn edits_recover_without_restarting_the_watcher() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let motion = dir.join("motion.json");
        let valid = include_bytes!("../../client/assets/menu/motion.json");
        fs::write(&motion, valid).unwrap();
        for name in ["silk.png", "circle.png"] {
            image::RgbaImage::new(8, 8).save(dir.join(name)).unwrap();
        }
        let watcher = Watcher::new(dir.into()).unwrap();
        let next = || {
            watcher
                .changes
                .recv_timeout(Duration::from_secs(5))
                .unwrap()
        };
        watcher.poll.send(()).unwrap();
        assert!(matches!(next(), (0, Ok(MenuUpdate::Motion(_)))));
        assert!(matches!(next(), (1, Ok(MenuUpdate::Silk(_)))));
        assert!(matches!(next(), (2, Ok(MenuUpdate::Circle(_, _)))));
        fs::write(&motion, "{").unwrap();
        fs::write(dir.join("silk.png"), b"partial").unwrap();
        watcher.poll.send(()).unwrap();
        assert!(matches!(next(), (0, Err(_))));
        assert!(matches!(next(), (1, Err(_))));
        fs::write(&motion, valid).unwrap();
        image::RgbaImage::new(16, 16)
            .save(dir.join("silk.png"))
            .unwrap();
        watcher.poll.send(()).unwrap();
        assert!(matches!(next(), (0, Ok(MenuUpdate::Motion(_)))));
        assert!(matches!(next(), (1, Ok(MenuUpdate::Silk(img))) if img.size == [16, 16]));
    }
}
