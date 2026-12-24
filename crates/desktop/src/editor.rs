//! Standard beatmap drafts. Only generated files inside this editor's private
//! directory are replaced. Playtests and export never update the saved draft.
mod controls;
mod document;
mod mapperatorinator;
use crate::library::{self, Library};
use document::{Document, Note};
use ritsu_framework::{preview::PreviewPlayer, Audio, PreparedAudio};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
};
use tempfile::TempDir;

pub(super) enum Action {
    Back,
    New,
    Fork,
    Export,
    Test(PathBuf),
    ImportGenerated(PathBuf),
}
pub(super) struct Editor {
    root: PathBuf,
    drafts: Vec<(String, PathBuf)>,
    session: Option<Session>,
    confirm: bool,
    mapper: mapperatorinator::panel::Panel,
    pub message: String,
}
struct Session {
    path: PathBuf,
    staging: Option<TempDir>,
    preview: Option<tempfile::TempPath>,
    audio: String,
    background: Option<String>,
    music: PreparedAudio,
    player: Option<PreviewPlayer>,
    cursor: i32,
    duration: i32,
    divisor: i32,
    selected: Option<usize>,
    tool: u32,
    doc: Document,
    saved: Option<Document>,
    undo: Vec<Document>,
    redo: Vec<Document>,
    grouping: bool,
}
fn err(e: impl ToString) -> String {
    e.to_string()
}
fn local(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|m| !m.file_type().is_symlink())
        && path.canonicalize().ok()
            == path
                .parent()
                .and_then(|p| p.canonicalize().ok())
                .map(|p| p.join(path.file_name().unwrap_or_default()))
}
fn read(path: &Path) -> Result<Document, String> {
    if path.metadata().map_err(err)?.len() > 8_000_000 {
        return Err("Map too large".into());
    }
    Document::parse(&fs::read_to_string(path).map_err(err)?)
}
const AUDIO: [&str; 6] = ["mp3", "ogg", "wav", "flac", "opus", "m4a"];
const IMAGE: [&str; 4] = ["png", "jpg", "jpeg", "webp"];
fn media(path: &Path, stem: &str, extensions: &[&str]) -> Option<String> {
    extensions
        .iter()
        .map(|ext| format!("{stem}.{ext}"))
        .find(|name| path.join(name).is_file() && local(&path.join(name)))
}
impl Editor {
    pub fn open(root: &Path) -> Self {
        let mut editor = Self {
            root: root.join("editor"),
            drafts: vec![],
            message: String::new(),
            session: None,
            confirm: false,
            mapper: Default::default(),
        };
        editor.refresh();
        editor
    }
    fn refresh(&mut self) {
        self.drafts.clear();
        if !self.root.exists() {
            return;
        }
        if !local(&self.root) {
            self.message = "Invalid editor directory".into();
            return;
        }
        let Ok(entries) = fs::read_dir(&self.root) else {
            self.message = "Cannot list drafts".into();
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let file = path.join("draft.osu");
            if entry.file_name().to_string_lossy().starts_with("map-")
                && local(&path)
                && file.is_file()
                && local(&file)
            {
                let title = read(&file)
                    .map(|d| {
                        format!(
                            "{}  /  {} [{}]   ·   {} objects",
                            d.fields[1],
                            d.fields[0],
                            d.fields[3],
                            d.notes.len()
                        )
                    })
                    .unwrap_or_else(|_| format!("Unreadable draft · {}", path.display()));
                self.drafts.push((title, path));
            }
        }
        self.drafts.sort();
    }
    /// Straight to the beatmap generator.
    pub fn open_mapper(&mut self) {
        self.mapper.open = true;
    }
    pub fn back(&mut self) -> bool {
        if self.mapper.open {
            self.mapper.back();
            return false;
        }
        if self.confirm {
            self.confirm = false;
            return false;
        }
        let Some(s) = self.session.as_mut() else {
            return true;
        };
        s.player = None;
        if s.saved.as_ref() != Some(&s.doc) {
            self.confirm = true
        } else {
            self.close()
        }
        false
    }
    fn close(&mut self) {
        self.session = None;
        self.message.clear();
        self.confirm = false;
        self.refresh()
    }
    pub fn new_map(&mut self, path: &Path) -> Result<(), String> {
        let mut doc = Document::parse("")?;
        doc.fields[0] = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        self.create(doc, path, None, path)
    }
    pub fn fork(&mut self, library: &Library, index: usize) -> Result<(), String> {
        let chart = library.load_chart(index)?;
        let source = library.source(index)?;
        if ritsu_core::Chart::content_id(&source)? != chart.id {
            return Err("Map changed. Refresh your library.".into());
        }
        let text = fs::read_to_string(&source).map_err(err)?;
        let mut doc = Document::parse(&text)?;
        doc.fields[3].push_str(" (edit)");
        let hint = text
            .lines()
            .filter_map(|s| s.split_once(':'))
            .find(|(k, _)| k.trim() == "AudioFilename")
            .map_or("", |(_, v)| v.trim());
        self.create(
            doc,
            &chart.audio,
            chart.background.as_deref(),
            Path::new(hint),
        )
    }
    fn create(
        &mut self,
        doc: Document,
        audio: &Path,
        bg: Option<&Path>,
        hint: &Path,
    ) -> Result<(), String> {
        fs::create_dir_all(&self.root).map_err(err)?;
        if !local(&self.root) {
            return Err("Invalid editor directory".into());
        }
        let temp = tempfile::Builder::new()
            .prefix("map-")
            .tempdir_in(&self.root)
            .map_err(err)?;
        let ext = hint
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if !AUDIO.contains(&ext.as_str()) {
            return Err("Unsupported track extension".into());
        }
        fs::copy(audio, temp.path().join(format!("track.{ext}"))).map_err(err)?;
        if let Some(bg) = bg {
            use std::io::Read;
            let mut head = [0; 12];
            fs::File::open(bg)
                .and_then(|mut f| f.read_exact(&mut head))
                .map_err(err)?;
            let ext = if head.starts_with(b"\x89PNG") {
                "png"
            } else if head.starts_with(b"RIFF") {
                "webp"
            } else {
                "jpg"
            };
            fs::copy(bg, temp.path().join(format!("cover.{ext}"))).map_err(err)?;
        }
        self.load(temp.path().to_owned(), doc, Some(temp))
    }
    fn load(
        &mut self,
        path: PathBuf,
        doc: Document,
        staging: Option<TempDir>,
    ) -> Result<(), String> {
        if self.session.is_some() {
            return Err("Close the current draft first".into());
        }
        if path.parent() != Some(self.root.as_path()) || !local(&self.root) || !local(&path) {
            return Err("Invalid draft folder".into());
        }
        let audio = media(&path, "track", &AUDIO).ok_or("Missing track")?;
        let background = media(&path, "cover", &IMAGE);
        let mut decoder = Audio::default();
        decoder.prepare_music(&path.join(&audio))?;
        let music = decoder.into_prepared()?;
        let duration = doc
            .notes
            .last()
            .map_or(180000, |n| n.end().saturating_add(5000).max(180000));
        self.session = Some(Session {
            path,
            preview: None,
            saved: staging.is_none().then(|| doc.clone()),
            staging,
            audio,
            background,
            music,
            player: None,
            cursor: 0,
            duration,
            divisor: 4,
            selected: None,
            tool: 1,
            doc,
            undo: vec![],
            redo: vec![],
            grouping: false,
        });
        self.message.clear();
        Ok(())
    }
    pub fn export(&mut self, path: &Path) -> Result<(), String> {
        let s = self.session.as_mut().ok_or("Open a draft")?;
        let data = s.playtest()?;
        s.preview = None;
        if !path
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("osz"))
        {
            return Err("Choose a new .osz filename".into());
        }
        let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Choose a folder")?)
            .map_err(err)?;
        let mut zip = zip::ZipWriter::new(tmp.as_file_mut());
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("draft.osu", opts).map_err(err)?;
        zip.write_all(data.as_bytes()).map_err(err)?;
        for name in std::iter::once(&s.audio).chain(s.background.iter()) {
            zip.start_file(name.as_str(), opts).map_err(err)?;
            std::io::copy(
                &mut fs::File::open(s.path.join(name)).map_err(err)?,
                &mut zip,
            )
            .map_err(err)?;
        }
        zip.finish().map_err(err)?;
        tmp.persist_noclobber(path).map_err(err)?;
        self.message = format!("Exported {}", path.display());
        Ok(())
    }
}
impl Session {
    fn encoded(&self) -> Result<String, String> {
        if !local(&self.path)
            || !local(&self.path.join(&self.audio))
            || self
                .background
                .as_ref()
                .is_some_and(|b| !local(&self.path.join(b)))
        {
            return Err("Draft media changed".into());
        }
        self.doc.encode(&self.audio, self.background.as_deref())
    }
    fn save(&mut self) -> Result<(), String> {
        let data = self.encoded()?;
        if !self.doc.notes.is_empty() {
            self.playtest()?;
            self.preview = None;
        }
        library::atomic(&self.path.join("draft.osu"), data.as_bytes())?;
        if let Some(temp) = self.staging.take() {
            self.path = temp.keep()
        }
        self.saved = Some(self.doc.clone());
        Ok(())
    }
    fn playtest(&mut self) -> Result<String, String> {
        let data = self.encoded()?;
        let mut file = tempfile::Builder::new()
            .prefix("playtest-")
            .suffix(".osu")
            .tempfile_in(&self.path)
            .map_err(err)?;
        file.write_all(data.as_bytes()).map_err(err)?;
        let file = file.into_temp_path();
        ritsu_core::Chart::load(&file)?;
        self.preview = Some(file);
        Ok(data)
    }
}
#[cfg(test)]
mod tests;

impl Editor {
    pub(super) fn mapper_busy(&mut self) {
        self.mapper.status = "Wait for the current import or catalogue operation.".into();
    }
}
