//! Project immutable score headers into a temporary per-mode book. Only
//! explicit PP edits go into the sidecar. The recordings stay untouched.
use crate::{native_maps, preferences, App};
use ritsu_contracts::profiles::{mode_grade, Book, Play, Ruleset, PP_VERSION};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::{Path, PathBuf},
};

fn folder(mode: Ruleset) -> Result<&'static str, String> {
    match mode {
        Ruleset::Taiko => Ok("taiko-v1"),
        Ruleset::Catch => Ok("catch-v1"),
        Ruleset::Mania => Ok("mania-v1"),
        Ruleset::Osu => Err("Standard scores use the profile book".into()),
    }
}

#[derive(Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Overrides {
    excluded: BTreeSet<String>,
    estimates: BTreeMap<String, (u32, f64)>,
    maps: BTreeSet<String>,
    included: BTreeSet<String>,
    sets: BTreeSet<String>,
    ranked: bool,
    modified: bool,
    metadata: BTreeMap<String, Metadata>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Metadata {
    title: String,
    set: Option<String>,
    status: Option<i32>,
}

fn key(path: &Path) -> Option<String> {
    Some(format!(
        "{}/{}",
        path.parent()?.file_name()?.to_str()?,
        path.file_name()?.to_str()?
    ))
}
impl Overrides {
    fn path(dir: &Path, mode: Ruleset) -> Result<PathBuf, String> {
        preferences::check_directory(dir)?;
        Ok(dir.join(format!("profile-pp-{}.json", folder(mode)?)))
    }
    pub(crate) fn read(dir: &Path, mode: Ruleset) -> Result<Self, String> {
        let path = Self::path(dir, mode)?;
        match path.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Ok(m) if m.is_file() => {
                let reader =
                    std::io::BufReader::new(fs::File::open(path).map_err(|e| e.to_string())?);
                serde_json::from_reader(reader)
                    .map_err(|e| format!("Invalid local PP settings: {e}"))
            }
            _ => Err("Invalid local PP settings path".into()),
        }
    }
    pub(crate) fn estimate(&self, path: &Path, original: Option<f64>) -> Option<f64> {
        key(path)
            .and_then(|k| self.estimates.get(&k))
            .map(|(_, pp)| *pp)
            .or(original)
    }
}

#[derive(Default)]
pub(crate) struct Sources {
    enabled: bool,
    projected: Vec<(String, PathBuf, ritsu_contracts::MapInfo)>,
    link: Option<PathBuf>,
    folder: Option<PathBuf>,
    standard: Vec<(PathBuf, bool, ritsu_contracts::MapInfo)>,
    store: Option<crate::lazer::Store>,
}
impl Sources {
    /// Without saved settings, neither map status nor set membership can
    /// affect PP. Avoid copying and scanning the library after each play.
    pub fn for_total(app: &App, mode: Ruleset) -> Self {
        if Overrides::path(&app.lib.dir, mode).is_ok_and(|p| {
            p.symlink_metadata()
                .is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound)
        }) {
            Self::default()
        } else {
            Self::new(app, mode)
        }
    }

    pub fn new(app: &App, mode: Ruleset) -> Self {
        let projected = app
            .modes
            .projection
            .as_ref()
            .filter(|_| app.modes.mode == Some(mode))
            .map(|lib| {
                lib.ids
                    .iter()
                    .zip(&lib.files)
                    .zip(&lib.maps)
                    .filter(|(_, info)| !info.catalogue.converted)
                    .map(|((id, path), info)| (id.clone(), path.clone(), info.clone()))
                    .collect()
            })
            .unwrap_or_default();
        Self {
            enabled: true,
            projected,
            link: app.link.root.clone(),
            folder: app.native_folder.clone(),
            standard: app
                .lib
                .files
                .iter()
                .zip(&app.lib.maps)
                .enumerate()
                .map(|(i, (p, m))| (p.clone(), app.lib.linked_for(i).is_some(), m.clone()))
                .collect(),
            store: app.lib.linked.clone(),
        }
    }
    fn resolve(
        self,
        dir: &Path,
        mode: Ruleset,
        mut wanted: BTreeSet<String>,
    ) -> HashMap<String, (Metadata, PathBuf)> {
        let mut maps = HashMap::new();
        if !self.enabled || wanted.is_empty() {
            return maps;
        }
        let descriptor = match mode {
            Ruleset::Taiko => crate::taiko_maps::MODE,
            Ruleset::Catch => crate::catch_maps::MODE,
            Ruleset::Mania => crate::mania_maps::MODE,
            Ruleset::Osu => return maps,
        };
        let mut add = |id: String, m: &ritsu_contracts::MapInfo, path: PathBuf| {
            maps.insert(
                id,
                (
                    Metadata {
                        title: format!("{} · {} [{}]", m.artist, m.title, m.version),
                        set: m.catalogue.set_id.clone(),
                        status: m.catalogue.status,
                    },
                    path,
                ),
            );
        };
        for (id, path, info) in self.projected {
            if wanted.remove(&id) {
                add(id, &info, path);
            }
        }
        if wanted.is_empty() {
            return maps;
        }
        if let Ok(entries) = native_maps::scan(
            descriptor,
            dir,
            self.link.as_deref(),
            self.folder.as_deref(),
        ) {
            for entry in entries {
                if wanted.remove(&entry.id()) {
                    add(entry.id(), &entry.info, entry.path);
                }
            }
        }
        for (file, linked, m) in self.standard {
            if wanted.is_empty() {
                break;
            }
            let path = if linked {
                self.store.as_ref().and_then(|s| s.resolve(&file).ok())
            } else {
                file.canonicalize().ok().filter(|p| *p == file)
            };
            let Some(path) = path else { continue };
            let Some(bytes) = native_maps::bytes(&path) else {
                continue;
            };
            let id = blake3::hash(&bytes).to_hex().to_string();
            if wanted.remove(&id) {
                add(id, &m, path);
            }
        }
        maps
    }
}

pub(crate) struct History {
    pub mode: Ruleset,
    pub book: Book,
    pub hits: u64,
    pub failed: Vec<bool>,
    pub grades: Vec<&'static str>,
    pub maps: HashMap<String, PathBuf>,
    overrides: Overrides,
    dir: PathBuf,
}

impl History {
    pub fn load(dir: &Path, mode: Ruleset, sources: Sources) -> Result<Self, String> {
        let overrides = Overrides::read(dir, mode)?;
        let root = dir.join(folder(mode)?);
        preferences::check_directory(&root)?;
        let mut rows = vec![];
        let mut hits = 0;
        if root.try_exists().map_err(|e| e.to_string())? {
            for entry in fs::read_dir(root).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                let id = entry.file_name().to_string_lossy().into_owned();
                if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
                    continue;
                }
                preferences::check_directory(&entry.path())?;
                macro_rules! read_headers {
                    ($module:ident,$s:ident,$hits:expr,$keys:expr,$grade:expr) => {
                        for ($s, path) in crate::$module::list(dir, &id)? {
                            let Some(k) = key(&path) else { continue };
                            hits += $hits.into_iter().map(u64::from).sum::<u64>();
                            let pp = if $s.failed {
                                None
                            } else {
                                overrides.estimate(&path, $s.pp)
                            };
                            rows.push((
                                Play {
                                    map: id.clone(),
                                    score: $s.score.into(),
                                    mods: $s.mods,
                                    native_rate: $s.rate,
                                    accuracy: $s.acc,
                                    combo: $s.combo,
                                    misses: $s.miss,
                                    unix_seconds: $s.time,
                                    pp,
                                    pp_version: overrides.estimates.get(&k).map(|v| v.0),
                                    excluded: overrides.excluded.contains(&k),
                                    replay: Some(
                                        path.file_name().unwrap().to_string_lossy().into_owned(),
                                    ),
                                    ..Default::default()
                                },
                                $s.failed,
                                $keys,
                                $grade,
                            ));
                        }
                    };
                }
                match mode {
                    Ruleset::Taiko => {
                        read_headers!(
                            taiko_scores,
                            s,
                            [s.great, s.ok],
                            None,
                            mode_grade(mode, s.acc, s.miss, s.failed)
                        );
                    }
                    Ruleset::Catch => {
                        read_headers!(
                            catch_scores,
                            s,
                            [s.fruits, s.droplets, s.tiny],
                            None,
                            mode_grade(mode, s.acc, s.miss, s.failed)
                        );
                    }
                    Ruleset::Mania => {
                        read_headers!(
                            mania_scores,
                            s,
                            [s.perfect, s.great, s.good, s.ok, s.meh],
                            Some(s.keys),
                            s.grade()
                        );
                    }
                    Ruleset::Osu => unreachable!(),
                }
            }
        }
        rows.sort_by(|(a, ..), (b, ..)| {
            (a.unix_seconds, &a.map, &a.replay).cmp(&(b.unix_seconds, &b.map, &b.replay))
        });
        let maps = sources.resolve(
            dir,
            mode,
            rows.iter().map(|(p, ..)| p.map.clone()).collect(),
        );
        let mut book = Book {
            excluded_maps: overrides.maps.clone(),
            included_maps: overrides.included.clone(),
            excluded_sets: overrides.sets.clone(),
            ranked_only: overrides.ranked,
            exclude_modified: overrides.modified,
            ..Default::default()
        };
        let mut failed = vec![];
        let mut grades = vec![];
        for (mut p, fail, keys, grade) in rows {
            grades.push(grade);
            if let Some(meta) = maps
                .get(&p.map)
                .map(|v| &v.0)
                .or_else(|| overrides.metadata.get(&p.map))
            {
                p.title = meta.title.clone();
                p.set = meta.set.clone();
                p.map_status = meta.status;
            } else {
                p.title = format!("Difficulty {}", &p.map[..12]);
            }
            if let Some(n) = keys {
                p.title.push_str(&format!(" · {n}K"));
            }
            failed.push(fail);
            book.plays.push(p);
        }
        Ok(Self {
            book,
            hits,
            mode,
            failed,
            grades,
            overrides,
            dir: dir.to_owned(),
            maps: maps.into_iter().map(|(k, (_, p))| (k, p)).collect(),
        })
    }
    pub fn save(&mut self, book: Book) -> Result<(), String> {
        let mut next = Overrides::read(&self.dir, self.mode)?;
        if next != self.overrides || book.plays.len() != self.book.plays.len() {
            return Err("Score settings changed. Refresh the profile.".into());
        }
        next.maps = book.excluded_maps.clone();
        next.included = book.included_maps.clone();
        next.sets = book.excluded_sets.clone();
        next.ranked = book.ranked_only;
        next.modified = book.exclude_modified;
        for (old, p) in self.book.plays.iter().zip(&book.plays) {
            let name = p.replay.as_deref().ok_or("Missing score reference")?;
            let k = format!("{}/{name}", p.map);
            if old.excluded != p.excluded {
                if p.excluded {
                    next.excluded.insert(k.clone());
                } else {
                    next.excluded.remove(&k);
                }
            }
            if old.pp != p.pp || old.pp_version != p.pp_version {
                next.estimates
                    .insert(k, (PP_VERSION, p.pp.ok_or("Missing estimate")?));
            }
            if self.maps.contains_key(&p.map) {
                let title = if self.mode == Ruleset::Mania {
                    p.title.rsplit_once(" · ").map_or(p.title.as_str(), |v| v.0)
                } else {
                    &p.title
                };
                next.metadata.insert(
                    p.map.clone(),
                    Metadata {
                        title: title.into(),
                        set: p.set.clone(),
                        status: p.map_status,
                    },
                );
            }
        }
        crate::library::atomic(
            &Overrides::path(&self.dir, self.mode)?,
            &serde_json::to_vec(&next).map_err(|e| e.to_string())?,
        )?;
        self.overrides = next;
        self.book = book;
        Ok(())
    }
}

/// Re-run the recorded inputs with the original mods and verified source.
/// Never substitute a similar chart or estimate a partial play.
pub(crate) fn recalculate(mode: Ruleset, dir: &Path, source: &Path, p: &Play) -> Option<f64> {
    if p.pp_version.is_some_and(|v| v > PP_VERSION) || source.canonicalize().ok()? != source {
        return None;
    }
    let bytes = native_maps::bytes(source)?;
    if blake3::hash(&bytes).to_hex().as_str() != p.map {
        return None;
    }
    let root = dir.join(folder(mode).ok()?);
    preferences::check_directory(&root).ok()?;
    let map = root.join(&p.map);
    preferences::check_directory(&map).ok()?;
    let filename = p.replay.as_deref()?;
    if Path::new(filename).file_name()?.to_str()? != filename || filename.contains(':') {
        return None;
    }
    let path = map.join(filename);
    const END: f64 = 86_400_000.;
    macro_rules! checked {
        ($engine:ident,$replay:ident) => {
            if $replay.mods != p.mods
                || $replay.rate
                    != p.native_rate
                        .unwrap_or_else(|| ritsu_contracts::mods::native_rate(p.mods))
                || $engine.failed()
                || u64::from($engine.score()) != p.score
                || $engine.max_combo() != p.combo
                || $engine.miss != p.misses
                || ($engine.accuracy() - p.accuracy).abs() > 1e-7
            {
                None
            } else {
                $engine.pp()
            }
        };
    }
    match mode {
        Ruleset::Taiko => {
            let r = crate::taiko_scores::read(&path, &p.map).ok()?;
            let mut e = ritsu_core::taiko::Engine::with_rate(&bytes, p.mods, r.rate).ok()?;
            for crate::taiko_scores::Strike(t, k, down) in r.events {
                if down {
                    e.hit(t, k)
                } else {
                    e.release(k)
                }
            }
            e.advance(END);
            checked!(e, r)
        }
        Ruleset::Catch => {
            let r = crate::catch_scores::read(&path, &p.map).ok()?;
            let mut e = ritsu_core::catch::Engine::with_rate(&bytes, p.mods, r.rate).ok()?;
            r.advance(&mut e, &mut 0, END);
            checked!(e, r)
        }
        Ruleset::Mania => {
            let r = crate::mania_scores::read(&path, &p.map).ok()?;
            let mut e = ritsu_core::mania::Engine::with_rate(&bytes, p.mods, r.rate).ok()?;
            if e.keys() != r.keys {
                return None;
            }
            for crate::mania_scores::Strike(t, mask) in r.events {
                e.input(t, mask);
            }
            e.advance(END);
            checked!(e, r)
        }
        Ruleset::Osu => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catch_scores, mania_scores, taiko_scores};
    use ritsu_contracts::profiles::Edit;
    #[test]
    fn native_pp_replays_all_three_modes_without_rewriting_recordings() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        for (number, mode) in [
            (1, Ruleset::Taiko),
            (2, Ruleset::Catch),
            (3, Ruleset::Mania),
        ] {
            let bytes=format!("osu file format v14\n[General]\nMode:{number}\n[Difficulty]\nHPDrainRate:5\nCircleSize:4\nOverallDifficulty:5\nSliderMultiplier:1.4\nSliderTickRate:1\n[TimingPoints]\n0,500,4,2,1,50,1,0\n[HitObjects]\n256,96,1000,1,0\n256,96,1500,1,0\n");
            let id = blake3::hash(bytes.as_bytes()).to_hex().to_string();
            let md5 = format!("{:x}", md5::compute(bytes.as_bytes()));
            let source = dir.join("chart.osu");
            fs::write(&source, &bytes).unwrap();
            let source = source.canonicalize().unwrap();
            let path = match mode {
                Ruleset::Taiko => {
                    let mut e =
                        ritsu_core::taiko::Engine::with_rate(bytes.as_bytes(), 64, 1.25).unwrap();
                    e.hit(1000., 1);
                    e.hit(1500., 2);
                    e.advance(2000.);
                    taiko_scores::Score::from_engine(&e, id, md5, 64)
                        .save(
                            dir,
                            &[
                                taiko_scores::Strike(1000., 1, true),
                                taiko_scores::Strike(1500., 2, true),
                            ],
                        )
                        .unwrap()
                }
                Ruleset::Catch => {
                    let mut e =
                        ritsu_core::catch::Engine::with_rate(bytes.as_bytes(), 64, 1.25).unwrap();
                    e.advance(2000.);
                    catch_scores::Score::from_engine(&e, id, md5, 64)
                        .save(dir, &[])
                        .unwrap()
                }
                Ruleset::Mania => {
                    let mut e =
                        ritsu_core::mania::Engine::with_rate(bytes.as_bytes(), 64, 1.25).unwrap();
                    e.input(1000., 4);
                    e.input(1100., 0);
                    e.input(1500., 4);
                    e.advance(2000.);
                    mania_scores::Score::from_engine(&e, id, md5, 64, 4)
                        .save(
                            dir,
                            &[
                                mania_scores::Strike(1000., 4),
                                mania_scores::Strike(1100., 0),
                                mania_scores::Strike(1500., 4),
                            ],
                        )
                        .unwrap()
                }
                _ => unreachable!(),
            };
            let original = fs::read(&path).unwrap();
            let load = || History::load(dir, mode, Sources::default()).unwrap();
            let mut h = load();
            let mut stale = load();
            assert_eq!(h.grades, ["SS"], "{mode:?}");
            assert!(!Overrides::path(dir, mode).unwrap().exists());
            assert_eq!(h.book.summary().best, [0], "{mode:?}");
            let mut edit = h.book.clone();
            let p = &mut edit.plays[0];
            assert_eq!(p.native_rate, Some(1.25));
            let pp = recalculate(mode, dir, &source, p).unwrap();
            assert!((pp - p.pp.unwrap()).abs() < 1e-8);
            fs::write(&source, b"changed").unwrap();
            assert_eq!(recalculate(mode, dir, &source, p), None);
            p.pp_version = Some(PP_VERSION);
            edit.edit(Edit::Score(0, false)).unwrap();
            h.save(edit).unwrap();
            assert!(stale.save(stale.book.clone()).is_err());
            let mut reopened = load();
            assert!(reopened.book.summary().history.is_empty());
            let mut edit = reopened.book.clone();
            assert_eq!(edit.plays[0].pp_version, Some(PP_VERSION));
            edit.edit(Edit::Score(0, true)).unwrap();
            edit.edit(Edit::Map(0, false)).unwrap();
            reopened.save(edit).unwrap();

            let last = load();
            assert_eq!(
                last.book.pp_reason(&last.book.plays[0]),
                Some("Difficulty excluded")
            );
            assert_eq!(fs::read(&path).unwrap(), original);
        }
        assert!(!dir.join(super::super::HISTORY).exists());
    }
    #[test]
    fn invalid_pp_settings_are_preserved() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let path = Overrides::path(dir, Ruleset::Taiko).unwrap();
        fs::write(&path, b"invalid").unwrap();
        assert!(History::load(dir, Ruleset::Taiko, Sources::default()).is_err());
        assert_eq!(fs::read(path).unwrap(), b"invalid");
        assert!(History::load(dir, Ruleset::Catch, Sources::default())
            .unwrap()
            .book
            .plays
            .is_empty());
    }
}
