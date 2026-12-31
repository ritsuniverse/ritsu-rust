//! One difficulty's immutable input for a background load.
use super::*;
use crate::bank;
use ritsu_framework::Audio;
use std::{collections::BTreeSet, sync::Arc, time::SystemTime};

#[derive(Clone, Debug, PartialEq, Eq)]
struct FileStamp {
    path: PathBuf,
    bytes: u64,
    modified: SystemTime,
    created: Option<SystemTime>,
}

impl FileStamp {
    fn read(path: PathBuf) -> Result<Self, String> {
        let metadata = path.metadata().map_err(|e| e.to_string())?;
        Ok(Self {
            path,
            bytes: metadata.len(),
            modified: metadata.modified().map_err(|e| e.to_string())?,
            created: metadata.created().ok(),
        })
    }
}

/// Compare within one chart and library revision. Presence matters too:
/// adding an override may displace a skin or stock sound on the next play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaStamp(Arc<[Option<FileStamp>]>);

impl MediaStamp {
    /// The first entry always identifies the original music file.
    pub fn same_music(&self, other: &Self) -> bool {
        self.0[0] == other.0[0]
    }
}

impl Library {
    /// No I/O. The linked sample table is shared only for the selected row.
    pub fn selection(&self, index: usize) -> Result<Self, String> {
        let map = self.maps.get(index).ok_or("Select a difficulty")?;
        Ok(Self {
            pager: None,
            linked: self
                .linked_for(index)
                .map(|s| s.selection(index))
                .transpose()?,
            maps: vec![map.clone()],
            covers: vec![self.covers[index].clone()],
            files: vec![self.files[index].clone()],
            ids: vec![self.ids[index].clone()],
            dir: self.dir.clone(),
            others: {
                let file = &self.files[index];
                let extra = self.others.get(file);
                let row = extra.map(|extra| (file.clone(), extra.clone()));
                Arc::new(row.into_iter().collect())
            },
            merged: true,
        })
    }

    pub(crate) fn source(&self, index: usize) -> Result<PathBuf, String> {
        let path = self.files.get(index).ok_or("Select a difficulty")?;
        if let Some(store) = self.linked_for(index) {
            return store.resolve(path);
        }
        let resolved = path.canonicalize().map_err(|e| e.to_string())?;
        if resolved != *path || !resolved.is_file() {
            return Err("Map path changed. Reopen its folder.".into());
        }
        Ok(resolved)
    }

    pub fn load_chart(&self, index: usize) -> Result<Chart, String> {
        self.load_chart_with_mods(index, 0)
    }

    pub fn load_chart_with_mods(&self, index: usize, mods: u32) -> Result<Chart, String> {
        self.load_chart_with_config(
            index,
            &ritsu_contracts::profiles::PlayConfig::standard(mods),
        )
    }
    pub fn load_chart_with_config(
        &self,
        index: usize,
        config: &ritsu_contracts::profiles::PlayConfig,
    ) -> Result<Chart, String> {
        let file = self.source(index)?;
        let media = self.linked_for(index).map(|s| s.media(index)).transpose()?;
        let mut chart = Chart::load_with_config(&file, media, config)?;
        chart.info.catalogue.online_offset_ms = self.maps[index].catalogue.online_offset_ms;
        Ok(chart)
    }

    pub fn prepare_hits(&self, index: usize, audio: &mut Audio) -> Result<(), String> {
        if let Some(store) = self.linked_for(index) {
            audio.prepare_linked_hits(&store.hits(index)?);
        } else {
            audio.prepare_hits(self.source(index)?.parent().ok_or("Missing folder")?);
        }
        Ok(())
    }

    /// Recheck the score identity even on filesystems with coarse timestamps.
    /// Re-resolve the original media references, including previously absent covers.
    pub fn matches_chart(&self, index: usize, chart: &Chart) -> Result<bool, String> {
        let file = self.source(index)?;
        if self.maps[index].catalogue.online_offset_ms != chart.info.catalogue.online_offset_ms
            || self.ids[index] != chart.id
            || Chart::content_id(&file)? != chart.id
        {
            return Ok(false);
        }
        let (audio, background) = match self.linked_for(index) {
            Some(store) => store.media(index)?,
            None => chart.local_media(&file)?,
        };
        Ok(audio == chart.audio && background == chart.background)
    }

    pub fn media_stamp(&self, index: usize, chart: &Chart) -> Result<MediaStamp, String> {
        let file = self.source(index)?;
        let base = file.parent().ok_or("Missing folder")?;
        let mut files = vec![
            Some(FileStamp::read(chart.audio.clone())?),
            chart.background.clone().map(FileStamp::read).transpose()?,
        ];
        let mut names = BTreeSet::new();
        if let Some(store) = self.linked_for(index) {
            for hit in store.hits(index)? {
                files.push(hit.map(FileStamp::read).transpose()?);
            }
        } else {
            names.extend([
                "normal-hitnormal",
                "normal-hitwhistle",
                "normal-hitfinish",
                "normal-hitclap",
            ]);
        }
        for sample in chart.samples.iter().flatten().flatten() {
            names.insert(sample.name.as_str());
        }
        for name in names.into_iter().filter(|name| bank::safe(name)) {
            for candidate in bank::candidates(name) {
                let path = match self.linked_for(index) {
                    Some(store) => store.sample(index, &candidate),
                    None => base
                        .join(candidate)
                        .canonicalize()
                        .ok()
                        .filter(|p| p.starts_with(base) && p.is_file()),
                };
                files.push(path.map(FileStamp::read).transpose()?);
            }
        }
        Ok(MediaStamp(files.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_is_one_owned_row_and_checks_current_content() {
        let dir = tempfile::tempdir().unwrap();
        let folder = demo(dir.path()).unwrap();
        let mut library = Library::new(dir.path().into());
        library.scan(&folder).unwrap();
        assert!(library.selection(library.maps.len()).is_err());
        library.save(1, 123, vec![Frame::default()]).unwrap();
        let row = library.selection(1).unwrap();
        assert_eq!(row.ids, [library.ids[1].clone()]);
        assert_eq!(row.files, [library.files[1].clone()]);
        assert_eq!(row.maps.len(), 1);
        assert_eq!(row.covers.len(), 1);
        drop(library);
        std::thread::spawn(move || {
            let chart = row.load_chart(0).unwrap();
            assert!(row.matches_chart(0, &chart).unwrap());
            assert_eq!(row.read(&chart).unwrap().best, 123);
            let mut data = fs::read(&row.files[0]).unwrap();
            data[0] ^= 1;
            fs::write(&row.files[0], data).unwrap();
            assert!(!row.matches_chart(0, &chart).unwrap());
            fs::remove_file(&row.files[0]).unwrap();
            assert!(row.matches_chart(0, &chart).is_err());
        })
        .join()
        .unwrap();
    }

    #[test]
    fn retry_rechecks_music_background_and_sound_overrides() {
        let dir = tempfile::tempdir().unwrap();
        let folder = demo(dir.path()).unwrap();
        let path = folder.join("pulse.osu");
        let text = fs::read_to_string(&path).unwrap().replace(
            "[TimingPoints]",
            "[Events]\n0,0,\"cover.jpg\",0,0\n\n[TimingPoints]",
        );
        fs::write(path, text).unwrap();
        let mut library = Library::new(dir.path().into());
        library.scan(&folder).unwrap();
        let chart = library.load_chart(0).unwrap();
        assert!(chart.background.is_none());
        let cover = folder.join("cover.jpg");
        fs::write(&cover, b"bg").unwrap();
        assert!(!library.matches_chart(0, &chart).unwrap());
        let chart = library.load_chart(0).unwrap();
        let stamp = || library.media_stamp(0, &chart).unwrap();
        let initial = stamp();
        assert_eq!(stamp(), initial);
        fs::write(cover, b"replacement").unwrap();
        let changed = stamp();
        assert_ne!(changed, initial);
        fs::write(folder.join("normal-hitnormal.ogg"), b"override").unwrap();
        let added = stamp();
        assert_ne!(added, changed);
        fs::write(&chart.audio, b"music").unwrap();
        assert_ne!(stamp(), added);
        fs::remove_file(&chart.audio).unwrap();
        assert!(library.matches_chart(0, &chart).is_err());
    }
}
