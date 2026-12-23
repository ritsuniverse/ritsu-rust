//! Profile names are display data. Only generated IDs are used in paths.
use super::*;
use ritsu_contracts::LocalAction;
use std::{fs, path::Path};

const FIRST: &str = "local-001";
fn valid(id: &str) -> bool {
    id == FIRST
        || (id.len() == 38
            && id.starts_with("local-")
            && id[6..].bytes().all(|b| b.is_ascii_hexdigit()))
}
pub(super) fn current(root: &Path) -> PathBuf {
    fs::read_to_string(root.join("active-profile.txt"))
        .ok()
        .filter(|id| valid(id) && root.join(id).join("name.txt").is_file())
        .map_or_else(|| root.join(FIRST), |id| root.join(id))
}
fn profiles(root: &Path) -> Vec<(String, String)> {
    let mut list = vec![(FIRST.to_owned(), "Local".to_owned())];
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let id = entry.file_name().to_string_lossy().into_owned();
        if id == FIRST || !valid(&id) || !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        if let Ok(name) = fs::read_to_string(entry.path().join("name.txt")) {
            list.push((id, name));
        }
    }
    list[1..].sort_by(|a, b| a.1.cmp(&b.1));
    list
}
fn create(root: &Path, name: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > 24
        || name.chars().any(char::is_control)
        || profiles(root)
            .iter()
            .any(|(_, s)| s.to_lowercase() == name.to_lowercase())
    {
        return Err("Choose a unique profile name (1–24 characters)".into());
    }
    let seed = format!("{:?}:{}", std::time::SystemTime::now(), std::process::id());
    let id = format!("local-{}", &blake3::hash(seed.as_bytes()).to_hex()[..32]);
    let dir = root.join(id);
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    atomic(&dir.join("name.txt"), name.as_bytes())?;
    Ok(dir)
}
fn backup_offsets(dir: &Path) -> Result<String, String> {
    let mut files = vec![];
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if !entry.file_type().map_err(|e| e.to_string())?.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let id = name
            .strip_prefix("offset-")
            .and_then(|n| n.strip_suffix(".txt"));
        if id.is_some_and(|id| id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit())) {
            files.push(entry.path());
        }
    }
    if files.is_empty() {
        return Ok("No matching files in this profile".into());
    }
    let out = tempfile::Builder::new()
        .prefix("offset-backup-")
        .tempdir_in(dir)
        .map_err(|e| e.to_string())?
        .keep();
    for file in &files {
        let to = out.join(file.file_name().unwrap());
        fs::rename(file, to).map_err(|e| format!("Partial export to {}. {e}", out.display()))?;
    }
    Ok(format!("{} files in {}", files.len(), out.display()))
}
fn replay_transfer(profile: &Path, import: Option<&Path>, top: bool) -> Result<String, String> {
    use std::io::Write;
    let source = import.unwrap_or(profile);
    let lib = Library::new(source.to_owned());
    let mut files = Vec::new();
    let mut skipped = 0;
    for entry in fs::read_dir(source).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if !entry.file_type().map_err(|e| e.to_string())?.is_file() {
            continue;
        }
        let file = entry.file_name();
        let Some(id) = file
            .to_str()
            .and_then(|n| n.strip_prefix("v2-"))
            .and_then(|n| n.strip_suffix(".json"))
        else {
            continue;
        };
        if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            skipped += 1;
            continue;
        }
        let Ok(record) = lib.read_id(id, f64::MAX) else {
            skipped += 1;
            continue;
        };
        if import.is_some() {
            let dest = profile.join(&file);
            if dest.exists() {
                skipped += 1;
                continue;
            }
            let mut temp = tempfile::NamedTempFile::new_in(profile).map_err(|e| e.to_string())?;
            serde_json::to_writer(&mut temp, &record).map_err(|e| e.to_string())?;
            temp.flush().map_err(|e| e.to_string())?;
            temp.persist_noclobber(dest).map_err(|e| e.to_string())?;
        }
        files.push((record.last, file));
    }
    if import.is_some() {
        return Ok(format!(
            "Imported {} local replays. Skipped {skipped} existing or invalid files.",
            files.len()
        ));
    }
    if top {
        files.sort_unstable_by(|a, b| b.cmp(a));
        files.truncate(50);
    }
    if files.is_empty() {
        return Ok("No valid local replays to export".into());
    }
    let out = tempfile::Builder::new()
        .prefix("replays-")
        .tempdir_in(profile)
        .map_err(|e| e.to_string())?
        .keep();
    for (_, file) in &files {
        fs::copy(profile.join(file), out.join(file))
            .map_err(|e| format!("Partial export to {}. {e}", out.display()))?;
    }
    Ok(format!("{} replays in {}", files.len(), out.display()))
}

impl App {
    pub(super) fn init_profiles(&mut self) {
        if let (Some(root), Some(id)) = (self.lib.dir.parent(), self.lib.dir.file_name()) {
            self.ui
                .set_profiles(id.to_string_lossy().into_owned(), profiles(root));
        }
    }
    pub(super) fn local_action(
        &mut self,
        cmd: LocalAction,
        audio: &mut Audio,
    ) -> Result<String, String> {
        let dir = &self.lib.dir;
        let root = dir.parent().ok_or("Missing profile root")?;
        match cmd {
            LocalAction::Create(_) | LocalAction::Switch(_) => {
                let status = self.ui.profiler_status();
                if self.screen != Screen::Select
                    || self.link.busy()
                    || self.transfer.is_some()
                    || self.loader.pending()
                    || self.workshop.is_some()
                    || status.comparing
                    || status.exporting
                    || status.active.is_some()
                {
                    return Err("Finish the current operation before switching profile.".into());
                }
                let path = match cmd {
                    LocalAction::Create(name) => create(root, &name)?,
                    LocalAction::Switch(id) if profiles(root).iter().any(|p| p.0 == id) => {
                        root.join(id)
                    }
                    _ => return Err("Unknown profile".into()),
                };
                let mut next = App::new(path.clone(), None)?;
                next.init_profiles();
                next.ui.home();
                atomic(
                    &root.join("active-profile.txt"),
                    path.file_name().unwrap().as_encoded_bytes(),
                )?;
                audio.stop();
                settings::apply(&next.settings, audio);
                *self = next;
                Ok("Profile activated".into())
            }
            LocalAction::Open => {
                #[cfg(windows)]
                let program = "explorer.exe";
                #[cfg(target_os = "macos")]
                let program = "open";
                #[cfg(not(any(windows, target_os = "macos")))]
                let program = "xdg-open";
                std::process::Command::new(program)
                    .arg(dir)
                    .spawn()
                    .map_err(|e| e.to_string())?;
                Ok("Opened the current profile folder".into())
            }
            LocalAction::Diagnostics => {
                let text=format!("Ritsu Rust {}\nOS {}\nRenderer preference {:?}\nFPS limit {}\nVsync {}\nLinked library {}\nDifficulties {}\n",env!("CARGO_PKG_VERSION"),std::env::consts::OS,self.settings.renderer,self.settings.fps,self.settings.vsync,self.link.root.is_some(),self.lib.maps.len());
                let file = dir.join("diagnostics.txt");
                atomic(&file, text.as_bytes())?;
                Ok(format!("Saved {}", file.display()))
            }
            LocalAction::Ratings => {
                self.ratings = Default::default();
                self.filter_revision = self.filter_revision.wrapping_add(1);
                Ok("Ratings will refresh in Song Select".into())
            }
            LocalAction::ExportReplays | LocalAction::ExportTop | LocalAction::ImportReplays(_) => {
                if self.transfer.is_some() {
                    return Err("Replay transfer already running".into());
                }
                let top = matches!(cmd, LocalAction::ExportTop);
                let import = if let LocalAction::ImportReplays(path) = cmd {
                    Some(path)
                } else {
                    None
                };
                let profile = dir.clone();
                self.transfer = Some(std::thread::spawn(move || {
                    replay_transfer(&profile, import.as_deref(), top)
                }));
                Ok("Transferring local replays…".into())
            }
            LocalAction::Offsets => backup_offsets(dir),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_profiles_are_empty_and_never_resolve_display_names_as_paths() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let mut app = App::new(root.join(FIRST), None).unwrap();
        let mut audio = Audio::default();
        app.lib.save(0, 123, vec![Frame::default()]).unwrap();
        app.local_action(LocalAction::Create("../player".into()), &mut audio)
            .unwrap();
        assert_eq!(current(root), app.lib.dir);
        assert_eq!(app.lib.dir.parent(), Some(root));
        assert!(!app.lib.has(0));
        assert!(create(root, "../PLAYER").is_err());
        assert!(app
            .local_action(LocalAction::Switch("../bad".into()), &mut audio)
            .is_err());
        app.local_action(LocalAction::Switch(FIRST.into()), &mut audio)
            .unwrap();
        assert!(app.lib.has(0));
        assert_eq!(current(root), root.join(FIRST));
    }
    #[test]
    fn backup_and_export_are_scoped_to_the_current_profile() {
        let temp = tempfile::tempdir().unwrap();
        let d = temp.path();
        let id = "f".repeat(64);
        let offset = d.join(format!("offset-{id}.txt"));
        let replay = d.join(format!("v2-{id}.json"));
        for f in [&offset, &replay, &d.join("offset-note.txt")] {
            fs::write(f, "123").unwrap();
        }
        let lib = Library::new(d.to_owned());
        let record = Record {
            version: 2,
            map: id.clone(),
            best: 42,
            last: 42,
            frames: vec![Frame::default()],
        };
        fs::write(lib.path(&id), serde_json::to_vec(&record).unwrap()).unwrap();
        replay_transfer(d, None, true).unwrap();
        let other = tempfile::tempdir().unwrap();
        replay_transfer(other.path(), Some(d), false).unwrap();
        let target = other.path().join(replay.file_name().unwrap());
        assert_eq!(fs::read(&target).unwrap(), fs::read(&replay).unwrap());
        fs::write(&target, "existing").unwrap();
        replay_transfer(other.path(), Some(d), false).unwrap();
        assert_eq!(fs::read_to_string(target).unwrap(), "existing");
        backup_offsets(d).unwrap();
        assert!(replay.exists() && !offset.exists() && d.join("offset-note.txt").exists());
        assert_eq!(
            walkdir::WalkDir::new(d)
                .into_iter()
                .flatten()
                .filter(|e| e.file_type().is_file())
                .count(),
            4
        );
    }
}
