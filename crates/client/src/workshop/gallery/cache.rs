//! Bound simultaneous archive reads, resident thumbnails and compressed source files
//! independently. Only visible rows ask for pictures. A stale request can finish
//! after a tab switch without being mistaken for the new selection.
use crate::skin::{Component, ComponentData, ComponentEdits};
use egui::{ColorImage, Context, TextureHandle};
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
};

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Key {
    source: Option<PathBuf>,
    component: Component,
    draft: Option<u64>,
}

impl Key {
    pub fn new(source: Option<&Path>, component: Component, draft: Option<u64>) -> Self {
        Self {
            source: source.map(Path::to_owned),
            component,
            draft,
        }
    }

    fn read(&self, draft: Option<ComponentData>) -> Result<ComponentData, String> {
        let base = self
            .source
            .as_deref()
            .ok_or_else(|| "No custom image".to_owned())
            .and_then(|path| ComponentData::read(path, self.component));
        match (base, draft) {
            (Ok(data), Some(draft)) => Ok(data.merged(&draft)),
            (_, Some(draft)) => Ok(draft),
            (data, None) => data,
        }
    }
}

#[derive(Clone)]
pub(super) struct Picture {
    pub texture: TextureHandle,
    pub fingerprint: u64,
    pub files: Arc<[String]>,
    pub layers: Arc<[String]>,
    pub data: Option<Arc<ComponentData>>,
}

pub(super) type Entry = Result<Picture, String>;
type Load = Result<(ComponentData, ColorImage), String>;

#[derive(Default)]
pub(super) struct Cache {
    entries: VecDeque<(Key, Entry)>,
    reading: Vec<(Key, Receiver<Load>)>,
}

impl Cache {
    pub fn loading(&self) -> bool {
        !self.reading.is_empty()
    }
    pub fn poll(&mut self, ctx: &Context) {
        self.reading.retain(|(key, rx)| {
            let result = match rx.try_recv() {
                Ok(done) => done,
                Err(TryRecvError::Disconnected) => Err("Could not read the component".into()),
                Err(TryRecvError::Empty) => return true,
            };
            let entry = result.map(|(data, image)| Picture {
                texture: ctx.load_texture("skin-component", image, egui::TextureOptions::LINEAR),
                fingerprint: data.fingerprint(),
                files: data.files().into(),
                layers: data.layers().into(),
                data: Some(Arc::new(data)),
            });
            self.entries.retain(|(k, _)| k != key);
            self.entries.push_front((key.clone(), entry));
            self.entries.truncate(128);
            let mut used = 0;
            for (_, entry) in &mut self.entries {
                if let Ok(picture) = entry
                    && let Some(data) = &picture.data
                {
                    used += data.bytes();
                    if used > 48 * 1024 * 1024 {
                        picture.data = None;
                    }
                }
            }
            false
        });
    }

    pub fn get(
        &mut self,
        ctx: &Context,
        key: Key,
        edits: &ComponentEdits,
        need_files: bool,
    ) -> Option<Entry> {
        if let Some(index) = self.entries.iter().position(|(k, _)| *k == key) {
            let pair = self.entries.remove(index)?;
            let entry = pair.1.clone();
            self.entries.push_front(pair);
            if !need_files || !matches!(&entry,Ok(pic) if pic.data.is_none()) {
                return Some(entry);
            }
        }
        if self.reading.len() < 2 && !self.reading.iter().any(|(k, _)| *k == key) {
            let draft = key.draft.and_then(|_| edits.draft(key.component));
            let (tx, rx) = mpsc::channel();
            self.reading.push((key.clone(), rx));
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let result = key.read(draft).and_then(|data| {
                    let image = data.preview(192).ok_or("Image unavailable")?;
                    Ok((data, image))
                });
                let _ = tx.send(result);
                ctx.request_repaint();
            });
        }
        None
    }
}
