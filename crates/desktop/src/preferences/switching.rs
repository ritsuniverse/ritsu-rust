//! Profile rules are evaluated once, before a manual standard launch.
//! Never reuse a previous profile's scores, queue, settings or library link.
use super::*;

impl App {
    pub(crate) fn switch_for_play(&mut self, audio: &mut Audio) -> Result<(), String> {
        if self.synthetic
            || !self.settings.automatic_profile
            || self.screen != Screen::Select
            || self.playtest.is_some()
            || self.modes.active()
            || self.queue.blocks_profile_switch()
            || self.ui.speedrun_label().is_some()
        {
            return Ok(());
        }
        let Some(rule) = self
            .settings
            .profile_rules
            .iter()
            .find(|rule| rule.matches(&self.config))
        else {
            return Ok(());
        };
        let id = rule.target.clone();
        self.activate_with_selection(
            audio,
            |root| {
                if !valid(&id) || !profiles(root).iter().any(|p| p.0 == id) {
                    return Err(
                        "Switch rule targets an unavailable profile. Update it in Settings.".into(),
                    );
                }
                Ok(root.join(id))
            },
            true,
        )?;
        Ok(())
    }

    pub(super) fn prepare_target(&self, path: &Path) -> Result<App, String> {
        check_directory(path)?;
        settings::load(path)?;
        crate::profiles::read(path)?;
        let key = queue::key(&self.lib, self.selected).ok_or("Select a difficulty first")?;
        let folder = |name| -> Result<Option<PathBuf>, String> {
            match fs::read_to_string(path.join(name)) {
                Ok(s) => Ok((!s.trim().is_empty()).then(|| PathBuf::from(s.trim()))),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.to_string()),
            }
        };
        let linked = folder("lazer.txt")?;
        let local = folder("folder.txt")?;
        // Providing an explicit folder skips the background link restore. A
        // later asynchronous restore must never replace a map during a play.
        let mut next = App::new(
            path.into(),
            Some(local.clone().unwrap_or_else(|| path.join("demo-v1"))),
        )?;
        next.native_folder = local;
        if let Some(root) = linked {
            next.link.restore_cached(&mut next.lib, root)?;
        }
        let find = |lib: &Library| {
            (0..lib.maps.len()).find(|&i| queue::key(lib, i).as_ref() == Some(&key))
        };
        let roots = next.source_paths();
        if find(&next.lib).is_none() && !roots.is_empty() {
            let known = crate::sources::Known::new(&next.lib);
            let found = crate::sources::gather(path, &roots, known, &[])?;
            next.sources_found(found);
        }
        let row = find(&next.lib)
            .ok_or("The matching profile lacks this difficulty. Check its library or edit the switch rule.")?;
        next.lib.select_linked(row)?;
        next.selected = row;
        next.config = self.config.clone();
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_contracts::{mods, profiles::SwitchRule};

    #[test]
    fn switch_preserves_selected_map_and_mods_and_checks_target() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let mut app = App::new(root.join(FIRST), None).unwrap();
        let target = create(root, "Hidden", None).unwrap();
        app.settings.profile_rules.push(SwitchRule {
            target: target.file_name().unwrap().to_str().unwrap().into(),
            required: mods::HD,
            exact: true,
        });
        app.selected = 1;
        app.config.mods = mods::HD | mods::DT;
        let mut audio = Audio::default();
        app.switch_for_play(&mut audio).unwrap();
        app.settings.automatic_profile = true;
        app.switch_for_play(&mut audio).unwrap();
        assert_eq!(app.lib.dir, root.join(FIRST));
        app.settings.profile_rules[0].exact = false;
        let original = app.lib.ids[1].clone();
        app.lib.ids[1] = "different".into();
        assert!(app.switch_for_play(&mut audio).is_err());
        assert_eq!(current(root), root.join(FIRST));
        app.lib.ids[1] = original.clone();
        app.switch_for_play(&mut audio).unwrap();
        assert_eq!(current(root), target);
        assert_eq!(app.lib.ids[app.selected], original);
        assert_eq!(app.config.mods, mods::HD | mods::DT);
        assert!(!app.settings.automatic_profile);
    }
}
