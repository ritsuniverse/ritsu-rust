use super::{Editor, Layer};
use crate::SkinArchive;
use crate::workshop::{Panel, Sources};
use std::collections::BTreeMap;
use std::io::{Cursor, Write};
use std::path::Path;

pub(super) struct Files {
    prefix: String,
    files: BTreeMap<String, Vec<u8>>,
}

impl Files {
    pub fn load(path: &Path) -> Result<Self, String> {
        Self::read(path, |_| true)
    }
    /// The images of the scorebar alone. Their revision is not the one of the skin.
    pub fn scorebar(path: &Path) -> Result<Self, String> {
        Self::read(path, |name| {
            let name = name.to_lowercase();
            name.ends_with("scorebar-bg.png") || name.ends_with("scorebar-bg@2x.png")
        })
    }
    fn read(path: &Path, wanted: impl Fn(&str) -> bool) -> Result<Self, String> {
        let mut archive = SkinArchive::open(path)?;
        let names = archive.files().filter(|name| wanted(name));
        let names = names.map(str::to_owned).collect::<Vec<_>>();
        let mut files = BTreeMap::new();
        for name in names {
            let bytes = archive.read(&name, 96 * 1024 * 1024)?;
            files.insert(name, bytes);
        }
        Ok(Self {
            prefix: archive.prefix().to_owned(),
            files,
        })
    }

    pub fn revision(&self) -> String {
        let mut hash = blake3::Hasher::new();
        for (name, data) in &self.files {
            hash.update(name.as_bytes())
                .update(&[0])
                .update(&(data.len() as u64).to_le_bytes())
                .update(data);
        }
        hash.finalize().to_string()
    }

    fn key(&self, relative: &str) -> Option<&String> {
        let path = format!("{}{relative}", self.prefix).to_lowercase();
        self.files.keys().find(|name| name.to_lowercase() == path)
    }

    pub fn layer(&self, relative: &str, density: i32) -> Result<Option<Layer>, String> {
        self.key(relative)
            .map(|name| Layer::decode(name.clone(), &self.files[name], density))
            .transpose()
    }

    fn write(&self, file: &mut std::fs::File) -> std::io::Result<()> {
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (name, data) in &self.files {
            zip.start_file(name.as_str(), options)?;
            zip.write_all(data)?;
        }
        zip.finish()?.sync_all()
    }
}

/// Of the names, sizes and dates of its files, which are not read.
pub fn quick_revision(source: &Path) -> Option<String> {
    SkinArchive::inventory(source, true)
        .ok()
        .map(|files| files.manifest().0)
}
/// Of every file of the skin. Slow: it reads them all.
pub fn source_revision(source: &Path) -> Option<String> {
    Files::load(source).map(|files| files.revision()).ok()
}

// Replace the value only. Preserve the BOM, indentation, line endings, inline
// comments and every byte outside the unique General/Name value.
pub fn export_source(source: &Path, destination: &Path) -> Result<String, String> {
    if !destination
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("osk"))
        || destination
            .file_name()
            .is_none_or(|s| s.to_string_lossy().contains(':'))
    {
        return Err("Choose a new .osk file".into());
    }
    let parent = destination
        .parent()
        .ok_or("Missing destination")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(source.canonicalize().map_err(|e| e.to_string())?) {
        return Err("Choose a location outside the skin".into());
    }
    let files = Files::load(source)?;
    let mut tmp = tempfile::NamedTempFile::new_in(&parent).map_err(|e| e.to_string())?;
    files.write(tmp.as_file_mut()).map_err(|e| e.to_string())?;
    tmp.persist_noclobber(destination)
        .map_err(|e| format!("Choose an unused .osk path: {e}"))?;
    Ok(format!("Exported {}", destination.display()))
}
fn rename(ini: &mut Vec<u8>, name: &str) -> Result<(), String> {
    let text =
        std::str::from_utf8(ini).map_err(|_| "Cannot safely rename a non-UTF-8 skin.ini.")?;
    let text = text.trim_start_matches('\u{feff}');
    let mut offset = ini.len() - text.len();
    let mut general = false;
    let mut range = None;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let body = line.split("//").next().unwrap_or_default();
        let trimmed = body.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            general = trimmed.eq_ignore_ascii_case("[General]");
        }
        if general
            && let Some((key, value)) = body.split_once(':')
            && key.trim().eq_ignore_ascii_case("name")
        {
            if range.is_some() {
                return Err("Multiple names in skin.ini.".into());
            }
            let value = value.trim_end_matches(['\r', '\n']);
            let begin = start + key.len() + 1 + value.len() - value.trim_start().len();
            let old = value.trim();
            range = Some(begin..begin + old.len());
        }
    }
    let range = range.ok_or("Missing [General] Name in skin.ini.")?;
    ini.splice(range, name.bytes());
    Ok(())
}

pub(super) fn export(editor: &Editor, destination: &Path, name: &str) -> Result<(), String> {
    export_draft(
        &editor.source,
        Some(editor),
        &editor.revision,
        &Sources::default(),
        destination,
        name,
    )
}

impl Panel {
    // A skin without scorebar-bg has no Editor to remember its source revision.
    #[cfg(test)]
    pub fn remember_source(&mut self, source: &Path) {
        self.set_revision(source_revision(source));
    }
    pub fn set_revision(&mut self, revision: Option<String>) {
        self.export_revision = revision;
    }

    pub fn export_legacy(
        &self,
        source: &Path,
        editor: Option<&Editor>,
        edits: &Sources,
        destination: &Path,
    ) -> Result<(), String> {
        let revision = editor
            .map(|e| e.revision.as_str())
            .or(self.export_revision.as_deref())
            .ok_or("Cannot verify the original skin. Reopen it before exporting.")?;
        export_draft(
            source,
            editor,
            revision,
            edits,
            destination,
            &self.export_name,
        )
    }
}

fn export_draft(
    source: &Path,
    editor: Option<&Editor>,
    revision: &str,
    edits: &Sources,
    destination: &Path,
    name: &str,
) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty()
        || name.contains("//")
        || name.chars().any(char::is_control)
        || name.chars().count() > 100
    {
        return Err("Choose a single-line skin name (1–100 characters, no //).".into());
    }
    if !destination
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("osk"))
        || destination
            .file_name()
            .is_none_or(|s| s.to_string_lossy().contains(':'))
    {
        return Err("Choose a new .osk file.".into());
    }
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(source.canonicalize().map_err(|e| e.to_string())?) {
        return Err("Save the copy outside the source skin folder.".into());
    }
    let destination = parent.join(destination.file_name().ok_or("Missing file name.")?);
    let mut files = Files::load(source)?;
    if files.revision() != revision {
        return Err("The source changed. Reopen it before exporting.".into());
    }
    let ini = files.key("skin.ini").ok_or("Missing skin.ini.")?.clone();
    let mut contents = files.files.remove(&ini).expect("existing entry");
    rename(&mut contents, name)?;
    edits
        .components
        .bake(&files.prefix, &mut files.files, &mut contents)?;
    edits.sounds.bake(&files.prefix, &mut files.files)?;
    let (colours, _) = edits.look.split();
    if !colours.is_empty() {
        crate::skin::write_settings(&mut contents, "Colours", colours)?;
    }
    files.files.insert(ini, contents);
    if let Some(editor) = editor
        && editor.has_moves()
        && !edits
            .components
            .draft(crate::Component::Scorebar)
            .is_some_and(|d| d.has_layer("scorebar-bg"))
    {
        for layer in std::iter::once(&editor.primary).chain(&editor.secondary) {
            let mut png = Cursor::new(Vec::new());
            layer
                .bake(&editor.groups)?
                .write_to(&mut png, image::ImageFormat::Png)
                .map_err(|e| e.to_string())?;
            files.files.insert(layer.name.clone(), png.into_inner());
        }
    }
    let mut tmp = tempfile::Builder::new()
        .suffix(".osk")
        .tempfile_in(parent)
        .map_err(|e| e.to_string())?;
    files.write(tmp.as_file_mut()).map_err(|e| e.to_string())?;
    let expected = files.revision();
    drop(files);
    if Files::load(tmp.path())?.revision() != expected {
        return Err("Archive contents changed during export.".into());
    }
    let validated = crate::skin::Skin::load(tmp.path())?;
    if validated.name != name {
        return Err("Could not verify the exported skin name.".into());
    }
    tmp.persist_noclobber(destination)
        .map_err(|e| format!("Choose an unused .osk path: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Component, ComponentData};

    #[test]
    fn copied_background_supersedes_moves_in_nested_skin() {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().join("base.osk");
        let mut original = image::RgbaImage::new(32, 16);
        original.put_pixel(2, 2, image::Rgba([1, 4, 10, 255]));
        let mut png = Cursor::new(Vec::new());
        original
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&base).unwrap());
        for (name, bytes) in [
            ("MySkin/skin.ini", b"[General]\nName: Base\n".as_slice()),
            ("MySkin/Scorebar-bg@2x.PNG", png.get_ref().as_slice()),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
        let mut editor = Editor::open(&base).unwrap();
        editor.set_offset(0, [3, 0]).unwrap();
        let file = temp.path().join("import.png");
        let replacement = image::RgbaImage::from_pixel(13, 9, image::Rgba([8, 3, 7, 255]));
        replacement.save(&file).unwrap();
        let mut edits = Sources::default();
        edits
            .components
            .apply(&ComponentData::from_png(&file, Component::Scorebar, "scorebar-bg").unwrap())
            .unwrap();
        let dest = temp.path().join("copy.osk");
        export_draft(
            &base,
            Some(&editor),
            &editor.revision,
            &edits,
            &dest,
            "Copy",
        )
        .unwrap();
        let reopened = Editor::open(&dest).unwrap();
        assert_eq!(reopened.preview(true), replacement);
        assert!(
            SkinArchive::open(&dest)
                .unwrap()
                .files()
                .any(|file| file == "MySkin/scorebar-bg.png")
        );
        assert!(editor.has_moves());
        editor.verify_source().unwrap();
    }
}
