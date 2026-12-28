//! Profile names are display data. Only generated IDs are used in paths.
use super::*;
use ritsu_contracts::LocalAction;
use std::{fs, path::Path};

mod maintenance;
mod setup;
mod switching;
pub(super) use setup::Setup;
pub(super) const FIRST: &str = "local-001";
pub(super) fn valid(id: &str) -> bool {
    id == FIRST
        || (id.len() == 38
            && id.starts_with("local-")
            && id[6..].bytes().all(|b| b.is_ascii_hexdigit()))
}
pub(super) fn check_directory(dir: &Path) -> Result<(), String> {
    match fs::symlink_metadata(dir) {
        Ok(meta) if meta.is_dir() && !meta.is_symlink() => {
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    return Err("Profile directory is a reparse point".into());
                }
            }
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        _ => Err("Invalid or redirected profile directory".into()),
    }
}
pub(super) fn current(root: &Path) -> PathBuf {
    fs::read_to_string(root.join("active-profile.txt"))
        .ok()
        .filter(|id| {
            valid(id)
                && check_directory(&root.join(id)).is_ok()
                && root.join(id).join("name.txt").is_file()
        })
        .map_or_else(|| root.join(FIRST), |id| root.join(id))
}
pub(super) fn profiles(root: &Path) -> Vec<(String, String)> {
    let first = fs::read_to_string(root.join(FIRST).join("name.txt"))
        .unwrap_or_else(|_| "Local".to_owned());
    let mut list = vec![(FIRST.to_owned(), first)];
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let id = entry.file_name().to_string_lossy().into_owned();
        if id == FIRST
            || !valid(&id)
            || check_directory(&entry.path()).is_err()
            || !entry.file_type().is_ok_and(|t| t.is_dir())
        {
            continue;
        }
        if let Ok(name) = fs::read_to_string(entry.path().join("name.txt")) {
            list.push((id, name));
        }
    }
    list[1..].sort_by(|a, b| a.1.cmp(&b.1));
    if let Some(order) = fs::read(root.join("profile-order.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Vec<String>>(&b).ok())
    {
        list.sort_by_key(|(id, _)| order.iter().position(|k| k == id).unwrap_or(usize::MAX));
    }
    list
}
fn validate_name<'a>(root: &Path, name: &'a str, except: Option<&str>) -> Result<&'a str, String> {
    let name = name.trim();
    if name.is_empty()
        || name.chars().count() > 32
        || name.chars().any(char::is_control)
        || profiles(root)
            .iter()
            .any(|(id, s)| Some(id.as_str()) != except && s.to_lowercase() == name.to_lowercase())
    {
        return Err("Choose a unique profile name (1–32 characters)".into());
    }
    Ok(name)
}
pub(super) fn create(
    root: &Path,
    name: &str,
    goal: Option<(ritsu_contracts::profiles::Ruleset, speedrun::Goal)>,
) -> Result<PathBuf, String> {
    let name = validate_name(root, name, None)?;
    let seed = format!("{:?}:{}", std::time::SystemTime::now(), std::process::id());
    let id = format!("local-{}", &blake3::hash(seed.as_bytes()).to_hex()[..32]);
    let dir = root.join(id);
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    // Publish the profile to the picker only after its goal has been saved.
    if let Some((mode, goal)) = goal {
        goal.save_new(&dir, mode)?;
    }
    atomic(&dir.join("name.txt"), name.as_bytes())?;
    Ok(dir)
}
pub(super) fn rename(root: &Path, id: &str, name: &str) -> Result<(), String> {
    if !profiles(root).iter().any(|(known, _)| known == id) {
        return Err("Unknown profile".into());
    }
    let name = validate_name(root, name, Some(id))?;
    atomic(&root.join(id).join("name.txt"), name.as_bytes())
}
/// Its files may still be read for a moment, and Windows then refuses.
fn put_away(from: &Path, to: &Path) -> Result<(), String> {
    let mut left = 20;
    loop {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) if left == 0 => return Err(e.to_string()),
            Err(_) => left -= 1,
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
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
            .and_then(|n| n.strip_prefix("v3-").or_else(|| n.strip_prefix("v2-")))
            .and_then(|n| n.strip_suffix(".json"))
        else {
            continue;
        };
        if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            skipped += 1;
            continue;
        }
        // An existing v3 supersedes its v2 predecessor without modifying it.
        if lib.path(id) != entry.path() {
            continue;
        }
        let Ok(record) = lib.read_id(id, f64::MAX) else {
            skipped += 1;
            continue;
        };
        if import.is_some() {
            let dest = profile.join(&file);
            if Library::new(profile.to_owned()).path(id).exists() {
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
        self.init_presets();
        if let Err(e) = self.speedrun.load(&self.lib.dir) {
            self.error = Some(format!("Speedrun unavailable. {e}"));
        }
        let searches = self.lib.dir.join("searches.json");
        if searches.exists() {
            match fs::read(searches)
                .map_err(|e| e.to_string())
                .and_then(|bytes| serde_json::from_slice(&bytes).map_err(|e| e.to_string()))
            {
                Ok(saved) => self.ui.set_searches(saved),
                Err(e) => {
                    self.searches_readonly = true;
                    self.ui.warn(format!(
                        "Could not load searches · changes are temporary · {e}"
                    ));
                }
            }
        }
        let avatar = self.lib.dir.join("profile-picture.png");
        if avatar.is_file() {
            if let Err(e) = self.profile_picture(&avatar, false) {
                self.error = Some(e);
            }
        }
        if let Err(e) = self.load_profile_book() {
            self.error = Some(format!("Profile history unavailable. {e}"));
        }
        if let (Some(root), Some(id)) = (self.lib.dir.parent(), self.lib.dir.file_name()) {
            self.ui
                .set_profiles(id.to_string_lossy().into_owned(), profiles(root));
        }
        self.load_sheet();
    }
    pub(super) fn activate_profile(
        &mut self,
        audio: &mut Audio,
        choose: impl FnOnce(&Path) -> Result<PathBuf, String>,
    ) -> Result<String, String> {
        self.activate_with_selection(audio, choose, false)
    }

    fn activate_with_selection(
        &mut self,
        audio: &mut Audio,
        choose: impl FnOnce(&Path) -> Result<PathBuf, String>,
        keep_selection: bool,
    ) -> Result<String, String> {
        let root = self.lib.dir.parent().ok_or("Missing profile root")?;
        if self.catalogue_busy() {
            return Err("Wait for the catalogue operation before switching profiles.".into());
        }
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
        let path = choose(root)?;
        if path == self.lib.dir {
            return Ok("Profile already active".into());
        }
        let mut next = if keep_selection {
            self.prepare_target(&path)?
        } else {
            let shared = self.link.share(&self.lib, self.selected);
            App::open(path.clone(), None, shared)?
        };
        self.speedrun.flush()?;
        atomic(
            &root.join("active-profile.txt"),
            path.file_name().unwrap().as_encoded_bytes(),
        )?;
        self.speedrun.deactivate();
        next.init_profiles();
        if keep_selection {
            next.ui.reveal_map();
            if self.settings.notify_profile {
                next.ui
                    .notify(format!("Switched to {}", next.ui.player_name()));
            }
        } else {
            next.ui.open_menu();
        }
        audio.stop();
        audio.end_jingle();
        settings::apply(&next.settings, audio);
        next.volume.panel = std::mem::take(&mut self.volume.panel);
        next.keep_guides(self);
        if !keep_selection {
            next.preview = std::mem::take(&mut self.preview);
            next.preview.follow(next.link.revision);
        }
        if !keep_selection && self.ui.profile_open() {
            next.ui.follow_profile_page(&mut self.ui);
        }
        *self = next;
        Ok("Profile activated".into())
    }

    pub(super) fn local_action(
        &mut self,
        cmd: LocalAction,
        audio: &mut Audio,
    ) -> Result<String, String> {
        let dir = &self.lib.dir;
        let root = dir.parent().ok_or("Missing profile root")?;
        match cmd {
            LocalAction::RestoreDifficulties => self.change_hidden(false),
            LocalAction::ImportFiles(paths) => {
                if self.screen != Screen::Select || self.launch.is_some() {
                    return Err("Open Song Select before importing files".into());
                }
                let count = paths.len();
                self.files.enqueue_batch(dir, paths);
                Ok(format!("{count} files queued · close settings to open"))
            }
            LocalAction::ProfilePicture(path) => {
                self.profile_picture(&path, true)?;
                Ok("Profile picture updated".into())
            }
            LocalAction::ProfileEdit(edit) => {
                self.edit_profile_book(edit)?;
                self.page_changed();
                Ok("Profile updated".into())
            }
            LocalAction::RenameProfile(name) => {
                let active = dir
                    .file_name()
                    .and_then(|id| id.to_str())
                    .filter(|id| valid(id))
                    .ok_or("Unknown profile")?;
                let name = validate_name(root, &name, Some(active))?;
                atomic(&dir.join("name.txt"), name.as_bytes())?;
                self.ui.set_profiles(active.into(), profiles(root));
                Ok("Profile renamed".into())
            }
            LocalAction::ArchiveProfile(id) => {
                if id == FIRST
                    || !valid(&id)
                    || root.join(&id) == *dir
                    || !profiles(root).iter().any(|p| p.0 == id)
                {
                    return Err("Only inactive additional profiles can be archived".into());
                }
                let destination = root.join(format!("archived-{id}"));
                if destination.exists() {
                    return Err("Archive already exists".into());
                }
                put_away(&root.join(id), &destination)?;
                self.init_profiles();
                Ok(format!("Profile kept in {}", destination.display()))
            }
            LocalAction::IndexSkins(path) => {
                if self.screen != Screen::Select || self.workshop.is_some() {
                    return Err("Return to the menu before adding skins.".into());
                }
                let count = workshop::index_skins(dir, &path)?;
                self.skins_ready = false;
                Ok(format!(
                    "{count} skin(s) found. Choose one under Current skin in Appearance."
                ))
            }
            LocalAction::Create(name) => {
                let like = Setup::of(self);
                self.activate_profile(audio, |root| {
                    let dir = create(root, &name, None)?;
                    like.set_up(&dir);
                    Ok(dir)
                })
            }
            LocalAction::Switch(id) => {
                // From its page, the page of the other one follows.
                let page = self.ui.profile_open();
                let mode = self.modes.mode.unwrap_or_default();
                let done = self.activate_profile(audio, |root| {
                    if profiles(root).iter().any(|p| p.0 == id) {
                        Ok(root.join(id))
                    } else {
                        Err("Unknown profile".into())
                    }
                })?;
                if page {
                    self.switch_mode(mode)?;
                }
                Ok(done)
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
            LocalAction::CreateTarget(name) => {
                let target = create(root, &name, None)?;
                Setup::of(self).set_up(&target);
                let active = dir
                    .file_name()
                    .and_then(|n| n.to_str())
                    .ok_or("Unknown profile")?;
                self.ui.set_profiles(active.into(), profiles(root));
                Ok(format!(
                    "Created {}. Select this profile in a switch rule.",
                    fs::read_to_string(target.join("name.txt")).map_err(|e| e.to_string())?
                ))
            }
            LocalAction::ImportPresets(_)
            | LocalAction::ExportPresets(_)
            | LocalAction::RestoreSkins
            | LocalAction::RebuildStatistics
            | LocalAction::RestorePresets => self.maintain(cmd),
            LocalAction::Offsets => backup_offsets(dir),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_rename_and_archive_keep_scores_and_reject_untrusted_ids() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let mut app = App::new(root.join(FIRST), None).unwrap();
        let mut audio = Audio::default();
        app.local_action(LocalAction::RenameProfile("Player".into()), &mut audio)
            .unwrap();
        assert_eq!(profiles(root)[0].1, "Player");
        app.local_action(LocalAction::Create("Other".into()), &mut audio)
            .unwrap();
        let id = app
            .lib
            .dir
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        assert!(app
            .local_action(LocalAction::RenameProfile(" PLAYER ".into()), &mut audio)
            .is_err());
        assert!(app
            .local_action(LocalAction::ArchiveProfile(id.clone()), &mut audio)
            .is_err());
        assert!(app
            .local_action(LocalAction::ArchiveProfile("../other".into()), &mut audio)
            .is_err());
        app.lib.save(0, 123, vec![Frame::default()]).unwrap();
        let record = app.lib.path(&app.lib.ids[0]);
        app.local_action(LocalAction::Switch(FIRST.into()), &mut audio)
            .unwrap();
        app.local_action(LocalAction::ArchiveProfile(id.clone()), &mut audio)
            .unwrap();
        assert_eq!(profiles(root).len(), 1);
        assert!(root
            .join(format!("archived-{id}"))
            .join(record.file_name().unwrap())
            .is_file());
    }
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
        assert!(create(root, "../PLAYER", None).is_err());
        assert!(app
            .local_action(LocalAction::Switch("../bad".into()), &mut audio)
            .is_err());
        app.local_action(LocalAction::Switch(FIRST.into()), &mut audio)
            .unwrap();
        assert!(app.lib.has(0));
        assert_eq!(current(root), root.join(FIRST));
    }
    #[test]
    fn transfer_uses_latest_replay_and_preserves_existing_legacy_records() {
        let temp = tempfile::tempdir().unwrap();
        let app = App::new(temp.path().join("local-001"), None).unwrap();
        let mut lib = app.lib;
        let id = lib.ids[0].clone();
        let v2 = lib.path(&id);
        let old = serde_json::json!({"version":2, "map":id, "best":5, "last":3, "mods":8, "frames":[Frame::default()]});
        fs::write(&v2, old.to_string()).unwrap();
        lib.save(0, 12, vec![Frame::default()]).unwrap();
        let other = tempfile::tempdir().unwrap();
        replay_transfer(other.path(), Some(&lib.dir), false).unwrap();
        let received = Library::new(other.path().to_owned());
        assert_eq!(received.read_id(&id, 1000.).unwrap().last, 12);
        assert_eq!(fs::read_dir(other.path()).unwrap().count(), 1);
        let existing = tempfile::tempdir().unwrap();
        let destination = existing.path().join(v2.file_name().unwrap());
        fs::copy(&v2, &destination).unwrap();
        replay_transfer(existing.path(), Some(&lib.dir), false).unwrap();
        assert_eq!(fs::read_to_string(destination).unwrap(), old.to_string());
        assert_eq!(fs::read_dir(existing.path()).unwrap().count(), 1);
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
            mods: Some(0),
            config: None,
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
