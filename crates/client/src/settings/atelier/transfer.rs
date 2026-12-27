//! A portable set contains only the named layout, never other profile data.
use ritsu_contracts::interface::InterfaceSettings;
use std::io::{Read, Write};

fn dialog() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("Ritsu interface", &["json"])
}

/// False when no file was chosen.
pub(super) fn import(settings: &mut InterfaceSettings) -> Result<bool, String> {
    let Some(path) = dialog().pick_file() else {
        return Ok(false);
    };
    let mut bytes = Vec::new();
    const LIMIT: u64 = 64 * 1024;
    std::fs::File::open(path)
        .and_then(|f| f.take(LIMIT + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > LIMIT {
        return Err("Interface files must be under 64 KiB.".into());
    }
    settings.import_set(&bytes).map_err(String::from)?;
    Ok(true)
}

pub(super) fn export(settings: &InterfaceSettings) -> Result<(), String> {
    let Some(path) = dialog().set_file_name("interface.json").save_file() else {
        return Ok(());
    };
    let bytes = settings.export_set().map_err(|e| e.to_string())?;
    let mut file = tempfile::NamedTempFile::new_in(path.parent().ok_or("Choose a local folder.")?)
        .map_err(|e| e.to_string())?;
    file.write_all(&bytes).map_err(|e| e.to_string())?;
    file.persist_noclobber(path).map_err(|e| {
        if e.error.kind() == std::io::ErrorKind::AlreadyExists {
            "Choose a new file name to preserve the existing file.".to_owned()
        } else {
            e.to_string()
        }
    })?;
    Ok(())
}
