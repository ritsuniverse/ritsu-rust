//! Only visible rows submit work. Bounded decoders, backlog and texture cache.
use crate::presentation::lazer::Cover;
use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, mpsc},
};
type Job = (PathBuf, Option<PathBuf>);
struct Worker {
    jobs: mpsc::SyncSender<Job>,
    results: mpsc::Receiver<(PathBuf, Option<ColorImage>)>,
}
fn decode(path: &Path, root: Option<&Path>) -> Option<ColorImage> {
    let file = path.canonicalize().ok()?;
    if root.is_some_and(|r| !file.starts_with(r)) {
        return None;
    }
    let info = file.metadata().ok()?;
    if !info.is_file() || info.len() > 32 * 1024 * 1024 {
        return None;
    }
    let mut reader = image::ImageReader::open(file)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().ok()?.thumbnail(320, 240).into_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        &img,
    ))
}
impl Worker {
    fn start(ctx: Context) -> Option<Self> {
        let (jobs, rx) = mpsc::sync_channel::<Job>(12);
        let (tx, results) = mpsc::sync_channel(12);
        let rx = Arc::new(Mutex::new(rx));
        let count = std::thread::available_parallelism().map_or(1, |n| n.get().min(3));
        for n in 0..count {
            let (rx, tx, ctx) = (rx.clone(), tx.clone(), ctx.clone());
            let worker = std::thread::Builder::new()
                .name(format!("ritsu-thumbnails-{n}"))
                .spawn(move || {
                    loop {
                        // Drop the queue lock before reading or decoding a file.
                        let next = rx.lock().unwrap().recv();
                        let Ok((path, root)) = next else { break };
                        let img = decode(&path, root.as_deref());
                        if tx.send((path, img)).is_err() {
                            break;
                        }
                        ctx.request_repaint();
                    }
                });
            if worker.is_err() {
                if n == 0 {
                    return None;
                }
                break;
            }
        }
        Some(Self { jobs, results })
    }
}
#[derive(Default)]
pub(crate) struct Cache {
    worker: Option<Worker>,
    revision: u32,
    pending: HashSet<PathBuf>,
    textures: HashMap<PathBuf, Option<TextureHandle>>,
    fifo: VecDeque<PathBuf>,
}
impl Cache {
    pub fn poll(&mut self, ctx: &Context, revision: u32) {
        if self.revision != revision {
            *self = Self {
                revision,
                ..Self::default()
            };
        }
        let Some(worker) = &self.worker else { return };
        for (path, img) in worker.results.try_iter().take(3) {
            self.pending.remove(&path);
            if self.fifo.len() >= 64
                && let Some(old) = self.fifo.pop_front()
            {
                self.textures.remove(&old);
            }
            self.fifo.push_back(path.clone());
            self.textures.insert(
                path,
                img.map(|img| crate::load_texture(ctx, "song-cover", img, TextureOptions::LINEAR)),
            );
        }
        if !self.pending.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(32));
        }
    }
    pub fn get(&mut self, ctx: &Context, map: &ritsu_contracts::Catalogue) -> Option<Cover> {
        let path = map.thumbnail.as_ref()?;
        if let Some(value) = self.textures.get(path) {
            return value.as_ref().map(Cover::of);
        }
        if !self.pending.contains(path) {
            if self.worker.is_none() {
                self.worker = Worker::start(ctx.clone());
            }
            if self
                .worker
                .as_ref()?
                .jobs
                .try_send((path.clone(), map.media_root.clone()))
                .is_ok()
            {
                self.pending.insert(path.clone());
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queued_thumbnails_return_once_even_for_missing_files() {
        let worker = Worker::start(Context::default()).unwrap();
        let paths: HashSet<_> = (0..12)
            .map(|n| PathBuf::from(format!("missing-thumbnail-{n}/cover.png")))
            .collect();
        for path in &paths {
            worker.jobs.send((path.clone(), None)).unwrap();
        }
        drop(worker.jobs);
        let mut received = HashSet::new();
        loop {
            match worker
                .results
                .recv_timeout(std::time::Duration::from_secs(5))
            {
                Ok((path, image)) => {
                    assert!(image.is_none());
                    assert!(received.insert(path));
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => panic!("thumbnail queue stalled"),
            }
        }
        assert_eq!(received, paths);
    }
}
