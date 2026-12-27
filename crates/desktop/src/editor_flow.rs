use crate::{editor::Action, files, App, Audio, Context};
use std::path::Path;

pub(super) struct Playtest {
    pub app: App,
    _profile: tempfile::TempDir,
}

impl Playtest {
    fn new(parent: &App, path: &Path) -> Result<Box<Self>, String> {
        let profile = tempfile::tempdir().map_err(|e| e.to_string())?;
        let root = profile.path().to_owned();
        let mut app = App::new(root.clone(), None)?;
        app.lib = files::single(root, path)?;
        app.selected = 0;
        app.settings = parent.settings.clone();
        app.skin_source = parent.skin_source.clone();
        app.ui.set_skin(app.skin_source.as_deref())?;
        Ok(Box::new(Self {
            app,
            _profile: profile,
        }))
    }
}

impl App {
    pub(super) fn editor_frame(&mut self, ctx: &Context, audio: &mut Audio) {
        let selected = self.lib.maps.get(self.selected);
        let selected = selected.map(|map| format!("{} [{}]", map.title, map.version));
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        let Some(action) = editor.ui(ctx, audio, selected) else {
            return;
        };
        let result = match action {
            Action::Back => {
                audio.stop();
                self.editor = None;
                return;
            }
            Action::New => {
                ritsu_client::editor_audio_source().map_or(Ok(()), |p| editor.new_map(&p))
            }
            Action::ImportGenerated(path) => {
                if self.catalogue_busy() {
                    self.editor.as_mut().unwrap().mapper_busy();
                } else {
                    self.editor = None;
                    self.import_osz(path);
                }
                return;
            }
            Action::Fork => editor.fork(&self.lib, self.selected),
            Action::Export => {
                ritsu_client::editor_export_destination().map_or(Ok(()), |p| editor.export(&p))
            }
            Action::Test(path) => {
                audio.stop();
                Playtest::new(self, &path).and_then(|mut test| {
                    test.app.start(audio, false)?;
                    self.playtest = Some(test);
                    Ok(())
                })
            }
        };
        if let Err(message) = result {
            self.editor.as_mut().unwrap().message = message;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playtest_uses_a_disposable_profile() {
        let parent = tempfile::tempdir().unwrap();
        let app = App::new(parent.path().to_owned(), None).unwrap();
        let test = Playtest::new(&app, &app.lib.files[0]).unwrap();
        let root = test.app.lib.dir.clone();
        assert_ne!(root, app.lib.dir);
        assert_eq!(test.app.lib.ids, vec![app.lib.ids[0].clone()]);
        assert_eq!(test.app.lib.files.len(), 1);
        drop(test);
        assert!(!root.exists());
        assert!(app.lib.files[0].is_file());
    }
}
