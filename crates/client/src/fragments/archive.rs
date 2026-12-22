use super::{Editor, Layer};
use crate::SkinArchive;
use std::collections::BTreeMap;
use std::io::{Cursor, Write};
use std::path::Path;

pub(super) struct Files {
    prefix: String,
    files: BTreeMap<String, Vec<u8>>,
}

impl Files {
    pub fn load(path: &Path) -> Result<Self, String> {
        let mut archive = SkinArchive::open(path)?;
        let names = archive.files().map(str::to_owned).collect::<Vec<_>>();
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

// Replace the value only. Preserve the BOM, indentation, line endings, inline
// comments and every byte outside the unique General/Name value.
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
    if parent.starts_with(&editor.source) {
        return Err("Save the copy outside the source skin folder.".into());
    }
    let destination = parent.join(destination.file_name().ok_or("Missing file name.")?);
    let mut files = Files::load(&editor.source)?;
    if files.revision() != editor.revision {
        return Err("The source changed. Reopen it before exporting.".into());
    }
    let ini = files.key("skin.ini").ok_or("Missing skin.ini.")?.clone();
    rename(files.files.get_mut(&ini).expect("existing entry"), name)?;
    if editor.groups.iter().any(|g| g.offset != [0, 0]) {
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
