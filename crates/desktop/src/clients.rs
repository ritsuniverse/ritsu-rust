//! Taking the settings and the collections of another client of this computer.
//! Its files are only read, on a thread. The account it may hold is never looked
//! at, and what was taken can be given back while the card is open.
use super::{Action, App, Audio};
use ritsu_contracts::clients::{Ask, Found, State, Told};
use ritsu_contracts::{collections::Edit, Settings};
use settings::{Ini, Row};
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

pub(crate) mod collections;
mod settings;

#[derive(Clone, Debug, PartialEq)]
enum Files {
    Lazer {
        /// Where its library is.
        root: PathBuf,
        game: PathBuf,
        framework: PathBuf,
    },
    Stable {
        folder: PathBuf,
        config: PathBuf,
    },
}
#[derive(Clone, Debug, PartialEq)]
struct Client {
    name: &'static str,
    files: Files,
}

impl Client {
    fn path(&self) -> &Path {
        match &self.files {
            Files::Lazer { root, .. } => root,
            Files::Stable { folder, .. } => folder,
        }
    }
}

/// The settings of the clients made from osu!lazer, which can share a folder.
const GAMES: [(&str, &str, &str); 3] = [
    ("osu", "game.ini", "osu!lazer"),
    ("torii", "torii.ini", "Torii"),
    ("ritsu", "ritsu.ini", "Ritsu C#"),
];

/// The clients of one folder.
fn inside(base: &Path, user: Option<&str>) -> Vec<Client> {
    let moved = Ini::read(&base.join("storage.ini"));
    let moved = moved.text("FullPath").map(PathBuf::from);
    let root = moved.filter(|path| path.is_absolute() && crate::lazer::valid_root(path));
    let root = root.unwrap_or_else(|| base.to_owned());
    let mut all = vec![];
    if crate::lazer::valid_root(&root) {
        let own = base.join("framework.ini");
        let framework = if own.is_file() {
            own
        } else {
            root.join("framework.ini")
        };
        let ritsu = root.join("ritsu.ini").is_file();
        for (_, file, name) in GAMES {
            let game = root.join(file);
            // Ritsu is made from Torii and keeps its file.
            if game.is_file() && !(ritsu && file == "torii.ini") {
                all.push(Client {
                    name,
                    files: Files::Lazer {
                        root: root.clone(),
                        game,
                        framework: framework.clone(),
                    },
                });
            }
        }
    }
    let configs = std::fs::read_dir(base).into_iter().flatten().flatten();
    let configs = configs.filter_map(|entry| {
        let name = entry.file_name().into_string().ok()?;
        let of = name.strip_prefix("osu!.")?.strip_suffix(".cfg")?.to_owned();
        let time = entry.metadata().and_then(|m| m.modified()).ok()?;
        let mine = user.is_some_and(|user| user.eq_ignore_ascii_case(&of));
        Some((mine, time, entry.path()))
    });
    if let Some((_, _, config)) = configs.max() {
        all.push(Client {
            name: "osu!stable",
            files: Files::Stable {
                folder: base.to_owned(),
                config,
            },
        });
    }
    all
}

fn installed(roaming: Option<&Path>, local: Option<&Path>, user: Option<&str>) -> Vec<Client> {
    let mut all: Vec<Client> = vec![];
    for (folder, ini, _) in GAMES {
        for client in roaming.map_or(vec![], |base| inside(&base.join(folder), user)) {
            let game = |client: &Client| match &client.files {
                Files::Lazer { game, .. } => Some(game.clone()),
                Files::Stable { .. } => None,
            };
            let same = all.iter_mut().find(|other| game(other) == game(&client));
            match same {
                // The screen settings stay beside the client itself.
                Some(other) if game(&client).is_some_and(|g| g.ends_with(ini)) => *other = client,
                Some(_) => {}
                None => all.push(client),
            }
        }
    }
    all.extend(local.map_or(vec![], |base| inside(&base.join("osu!"), user)));
    all
}
fn found() -> Vec<Client> {
    let folder = |name| std::env::var_os(name).map(PathBuf::from);
    let user = std::env::var("USERNAME").ok();
    // Elsewhere, osu!lazer keeps its data where Ritsu does, and stable is not there.
    let (roaming, local) = if cfg!(windows) {
        (folder("APPDATA"), folder("LOCALAPPDATA"))
    } else {
        (crate::local_data_root(), None)
    };
    installed(roaming.as_deref(), local.as_deref(), user.as_deref())
}

/// What a client says, before it is compared with the settings of now.
enum Heard {
    Lazer(Ini, Ini, Vec<Row>),
    Stable(Ini, PathBuf),
}
fn hear(files: &Files) -> Result<Heard, String> {
    Ok(match files {
        Files::Lazer {
            root,
            game,
            framework,
        } => {
            let rows = crate::lazer::read_helper(root, Some("--settings"))?;
            let rows = serde_json::Deserializer::from_slice(&rows).into_iter();
            let rows = rows.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
            Heard::Lazer(Ini::open(game)?, Ini::read(framework), rows)
        }
        Files::Stable { folder, config } => Heard::Stable(Ini::open(config)?, folder.join("Skins")),
    })
}

/// The settings that were changed and are still as they were left go back.
fn given_back(now: &Settings, before: &Settings, after: &Settings) -> Option<Settings> {
    let value = |s: &Settings| serde_json::to_value(s).ok();
    let (mut to, old, new) = (value(now)?, value(before)?, value(after)?);
    for (name, value) in to.as_object_mut()? {
        if old.get(name) != new.get(name) && new.get(name) == Some(value) {
            *value = old.get(name)?.clone();
        }
    }
    let mut to: Settings = serde_json::from_value(to).ok()?;
    // These are not in the same file.
    to.map_offset_ms = now.map_offset_ms;
    to.native_keys = now.native_keys.clone();
    let (mine, old, new) = (&mut to.native_keys, &before.native_keys, &after.native_keys);
    if mine.taiko == new.taiko {
        mine.taiko = old.taiko;
    }
    if mine.catch == new.catch {
        mine.catch = old.catch;
    }
    if mine.mania == new.mania {
        mine.mania = old.mania.clone();
    }
    Some(to)
}

enum Undo {
    Settings {
        before: Box<Settings>,
        after: Box<Settings>,
        /// The skin of before, and the one that came.
        skin: Option<(Option<PathBuf>, PathBuf)>,
    },
    Collections,
}
enum Done {
    Settings(Heard),
    Collections(collections::Read),
}
#[derive(Default)]
pub(super) struct Clients {
    all: Vec<Client>,
    /// Folders the player showed.
    shown: Vec<PathBuf>,
    job: Option<JoinHandle<Result<Done, String>>>,
    told: Option<Told>,
    undo: Option<Undo>,
}

impl App {
    fn show_clients(&mut self) {
        let clients = self.clients.all.iter().map(|client| Found {
            name: client.name.into(),
            path: client.path().to_owned(),
        });
        self.ui.set_clients(State {
            clients: clients.collect(),
            reading: self.clients.job.is_some(),
            told: self.clients.told.clone(),
            can_undo: self.clients.undo.is_some(),
        });
    }

    pub(super) fn client_command(&mut self, ask: Ask, audio: &mut Audio) -> Result<(), String> {
        if self.clients.job.is_some() {
            return Ok(());
        }
        self.clients.told = None;
        match ask {
            Ask::Look => {
                self.clients.undo = None;
                self.look_for_clients(found());
            }
            Ask::Folder(path) => {
                if inside(&path, None).is_empty() {
                    self.clients.told = Some(Told::NoClient);
                } else {
                    self.clients.shown.push(path);
                    self.look_for_clients(found());
                }
            }
            Ask::Settings(at) => {
                if let Some(client) = self.clients.all.get(at).cloned() {
                    let job = move || hear(&client.files).map(Done::Settings);
                    self.clients.job = Some(std::thread::spawn(job));
                }
            }
            Ask::Collections(at) => {
                if let Some(client) = self.clients.all.get(at).cloned() {
                    let library = self.known_files();
                    let from = match client.files {
                        Files::Lazer { root, .. } => collections::From::Lazer {
                            extra: Some(root.join("ritsu").join("library.json")),
                            root,
                        },
                        Files::Stable { folder, .. } => collections::From::Stable {
                            file: folder.join("collection.db"),
                        },
                    };
                    let job = move || collections::read(&from, &library).map(Done::Collections);
                    self.clients.job = Some(std::thread::spawn(job));
                }
            }
            Ask::Undo => {
                if let Some(undo) = self.clients.undo.take() {
                    self.clients.told = Some(match self.give_back(undo, audio) {
                        Ok(()) => Told::Undone,
                        Err(e) => Told::Failed(e),
                    });
                }
            }
        }
        self.show_clients();
        Ok(())
    }

    fn look_for_clients(&mut self, mut all: Vec<Client>) {
        for path in &self.clients.shown {
            for client in inside(path, None) {
                if !all.contains(&client) {
                    all.push(client);
                }
            }
        }
        self.clients.all = all;
    }

    /// What the difficulties of the library are known by.
    fn known_files(&self) -> collections::Library {
        let sources = self.sources.iter().map(|source| source.path.clone());
        let roots = self.link.root.iter().cloned().chain(sources);
        let files = (0..self.lib.files.len()).filter_map(|i| {
            let key = crate::queue::key(&self.lib, i)?;
            let local = !key.starts_with("lazer:");
            local.then(|| (self.lib.files[i].clone(), key))
        });
        collections::Library {
            roots: roots.filter(|r| crate::lazer::valid_root(r)).collect(),
            files: files.collect(),
        }
    }

    pub(super) fn clients_frame(&mut self, ctx: &egui::Context, audio: &mut Audio) {
        let Some(job) = &self.clients.job else {
            return;
        };
        if !job.is_finished() || self.link.busy() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
            return;
        }
        let result = self.clients.job.take().unwrap().join();
        let result = result.unwrap_or_else(|_| Err("The client could not be read".into()));
        let told = result.and_then(|done| match done {
            Done::Settings(heard) => self.take_settings(heard, audio),
            Done::Collections(read) => self.take_collections(read),
        });
        self.clients.told = Some(told.unwrap_or_else(Told::Failed));
        self.show_clients();
        ctx.request_repaint();
    }

    fn put_settings(&mut self, next: Settings, audio: &mut Audio) -> Result<(), String> {
        if next == self.settings {
            return Ok(());
        }
        self.command(Action::Settings(next.clone()), audio)?;
        if self.settings == next {
            return Ok(());
        }
        let why = self.error.take();
        Err(why.unwrap_or_else(|| "The settings could not be saved".into()))
    }

    fn take_settings(&mut self, heard: Heard, audio: &mut Audio) -> Result<Told, String> {
        let before = self.settings.clone();
        let ((after, mut taken), skin) = match &heard {
            Heard::Lazer(game, framework, rows) => {
                // The list of its skins comes with the linked library.
                let skin = game.text("Skin").filter(|id| {
                    id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
                });
                let skin = skin.map(|id| {
                    let list = self.lib.dir.join("lazer-skins");
                    list.join(id).with_extension("lazerskin")
                });
                let skin = skin.filter(|path| path.is_file());
                (settings::lazer(&before, game, framework, rows), skin)
            }
            Heard::Stable(config, skins) => {
                let skin = config.text("Skin").filter(|name| {
                    !name.is_empty() && !name.contains(['/', '\\', ':']) && !name.starts_with('.')
                });
                let skin = skin.map(|name| skins.join(name));
                let skin = skin.filter(|path| path.is_dir());
                (settings::stable(&before, config), skin)
            }
        };
        self.put_settings(after.clone(), audio)?;
        let old = self.skin_source.clone();
        let skin = skin.filter(|path| old.as_ref() != Some(path));
        // A skin that cannot be read leaves the one in use.
        let skin = skin.filter(|path| {
            let _ = self.command(Action::Skin(Some(path.clone())), audio);
            self.in_play() || self.skin_source.as_ref() == Some(path)
        });
        taken += usize::from(skin.is_some());
        if taken > 0 {
            self.clients.undo = Some(Undo::Settings {
                before: before.into(),
                after: after.into(),
                skin: skin.map(|new| (old, new)),
            });
        }
        Ok(Told::Settings(taken))
    }

    fn take_collections(&mut self, read: collections::Read) -> Result<Told, String> {
        let revision = self.browser_revision();
        let library = self.modes.projection.as_ref().unwrap_or(&self.lib);
        if let Some(snapshot) = self.collections.sync(library, revision) {
            self.ui.set_collections(snapshot);
        }
        let mut made = read.collections.len();
        let folders = |c: &crate::collections::Brought| {
            let inner = c.folders.iter().flat_map(|f| f.files.iter().cloned());
            c.files.iter().cloned().chain(inner).collect::<Vec<_>>()
        };
        let keys: Vec<_> = read.collections.iter().flat_map(folders).collect();
        if self
            .collections
            .bring(library, revision, read.collections)?
        {
            self.clients.undo = Some(Undo::Collections);
            // Those of a large library are only read when they are needed.
            let hashes = keys.iter().filter_map(|key| key.strip_prefix("lazer:"));
            self.lib.pin_linked(hashes).map_err(|e| e.to_string())?;
        } else {
            made = 0;
        }
        Ok(Told::Collections {
            made,
            maps: read.maps,
            missing: read.missing,
        })
    }

    fn give_back(&mut self, undo: Undo, audio: &mut Audio) -> Result<(), String> {
        match undo {
            Undo::Settings {
                before,
                after,
                skin,
            } => {
                let next = given_back(&self.settings, &before, &after);
                let next = next.ok_or("The settings could not be saved")?;
                self.put_settings(next, audio)?;
                if let Some((old, new)) = skin {
                    if self.skin_source.as_ref() == Some(&new) {
                        self.command(Action::Skin(old), audio)?;
                    }
                }
                Ok(())
            }
            Undo::Collections => {
                let revision = self.browser_revision();
                let library = self.modes.projection.as_ref().unwrap_or(&self.lib);
                if let Some(snapshot) = self.collections.sync(library, revision) {
                    self.ui.set_collections(snapshot);
                }
                self.collections.edit(library, revision, Edit::Undo)?;
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn lazer(root: &Path, files: &[(&str, &str)]) {
        fs::create_dir_all(root.join("files")).unwrap();
        fs::write(root.join("client.realm"), "").unwrap();
        for (name, text) in files {
            fs::write(root.join(name), text).unwrap();
        }
    }

    #[test]
    fn every_client_is_found_once() {
        let tmp = tempfile::tempdir().unwrap();
        let (roaming, local) = (tmp.path().join("roaming"), tmp.path().join("local"));
        let (osu, torii, ritsu) = (
            roaming.join("osu"),
            roaming.join("torii"),
            roaming.join("ritsu"),
        );
        let ini = [("game.ini", ""), ("torii.ini", ""), ("framework.ini", "")];
        lazer(&osu, &ini);
        // Torii reads the folder of osu!lazer, with its own screen settings.
        let to = format!("FullPath = {}\n", osu.display());
        fs::create_dir_all(&torii).unwrap();
        fs::write(torii.join("storage.ini"), to).unwrap();
        fs::write(torii.join("framework.ini"), "").unwrap();
        lazer(&ritsu, &[("ritsu.ini", ""), ("torii.ini", "")]);
        let stable = local.join("osu!");
        fs::create_dir_all(&stable).unwrap();
        for name in ["osu!.cfg", "osu!.Me.cfg", "osu!.other.cfg"] {
            fs::write(stable.join(name), "").unwrap();
        }
        let all = installed(Some(&roaming), Some(&local), Some("me"));
        let names: Vec<_> = all.iter().map(|c| (c.name, c.path())).collect();
        let osu = osu.as_path();
        assert_eq!(
            names,
            [
                ("osu!lazer", osu),
                ("Torii", osu),
                ("Ritsu C#", &ritsu),
                ("osu!stable", &stable)
            ]
        );
        let screen = |i: usize| match &all[i].files {
            Files::Lazer { framework, .. } => framework.parent().unwrap().to_owned(),
            Files::Stable { config, .. } => config.clone(),
        };
        assert_eq!(screen(0), osu);
        assert_eq!(screen(1), torii);
        assert_eq!(screen(3), stable.join("osu!.Me.cfg"));
        assert!(installed(Some(tmp.path()), None, None).is_empty());
    }

    fn wait(app: &mut App) -> Told {
        let ctx = egui::Context::default();
        let mut audio = Audio::default();
        for _ in 0..2000 {
            app.clients_frame(&ctx, &mut audio);
            if app.clients.job.is_none() {
                return app.clients.told.clone().unwrap();
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("never read")
    }

    #[test]
    fn settings_and_collections_come_and_go_back() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = App::new(tmp.path().join("profile"), None).unwrap();
        let stable = tmp.path().join("stable");
        fs::create_dir_all(stable.join("Skins").join("Mine")).unwrap();
        let ini = "[General]\nName: Mine\n";
        fs::write(stable.join("Skins/Mine/skin.ini"), ini).unwrap();
        let config = "Username = someone\nPassword = secret\nVolumeMusic = 31\nSkin = Mine\n";
        fs::write(stable.join("osu!.me.cfg"), config).unwrap();
        let text = |s: &str| [&[11, s.len() as u8], s.as_bytes()].concat();
        let hash = format!("{:x}", md5::compute(fs::read(&app.lib.files[1]).unwrap()));
        let db = [
            &1i32.to_le_bytes()[..],
            &1i32.to_le_bytes(),
            &text("Streams"),
            &2i32.to_le_bytes(),
            &text(&hash),
            &text(&"0".repeat(32)),
        ];
        fs::write(stable.join("collection.db"), db.concat()).unwrap();

        let mut audio = Audio::default();
        let mut ask = |app: &mut App, ask| app.client_command(ask, &mut audio).unwrap();
        ask(&mut app, Ask::Folder(tmp.path().to_owned()));
        assert_eq!(app.clients.told, Some(Told::NoClient));
        ask(&mut app, Ask::Folder(stable.clone()));
        let at = app.clients.all.iter().position(|c| c.path() == stable);
        let at = at.unwrap();
        let (before, skin) = (app.settings.clone(), app.skin_source.clone());
        ask(&mut app, Ask::Settings(at));
        assert_eq!(wait(&mut app), Told::Settings(2));
        assert_eq!(app.settings.music, 0.31);
        assert_eq!(app.skin_source, Some(stable.join("Skins").join("Mine")));
        let saved = fs::read_to_string(app.lib.dir.join("settings.json")).unwrap();
        assert!(!saved.contains("secret") && !saved.contains("someone"));
        // What the player changed since is not touched.
        app.settings.dim = 0.42;
        ask(&mut app, Ask::Undo);
        assert_eq!(app.clients.told, Some(Told::Undone));
        assert_eq!(
            app.settings,
            Settings {
                dim: 0.42,
                ..before
            }
        );
        assert_eq!(app.skin_source, skin);

        let rows = |app: &mut App| {
            let mut store = crate::collections::Store::default();
            store.sync(&app.lib, app.browser_revision()).unwrap().rows
        };
        ask(&mut app, Ask::Collections(at));
        let told = |made| Told::Collections {
            made,
            maps: 1,
            missing: 1,
        };
        assert_eq!(wait(&mut app), told(1));
        let all = rows(&mut app);
        assert_eq!((all[0].name.as_str(), all.len()), ("Streams", 1));
        assert!(all[0].maps.contains(&1) && all[0].maps.len() == 1);
        // Nothing new the second time, so nothing to undo but the first.
        ask(&mut app, Ask::Collections(at));
        assert_eq!(wait(&mut app), told(0));
        ask(&mut app, Ask::Undo);
        assert!(rows(&mut app).is_empty());
        ask(&mut app, Ask::Undo);
        assert_eq!(app.clients.told, None);
    }
}
