//! Works the pp of every play out again, on a thread that only reads. What it
//! found is written once the scores are checked to be the same.
use super::*;

pub(super) struct Preview {
    pub mode: Ruleset,
    pub dir: PathBuf,
    pub original: Book,
    pub changes: Vec<(usize, f64, Option<i32>)>,
    pub skipped: usize,
}
impl Preview {
    pub fn apply(&self, mut current: Book) -> Result<Book, String> {
        if current != self.original {
            return Err("The scores changed. Work the pp out again.".into());
        }
        for &(i, pp, status) in &self.changes {
            let play = &mut current.plays[i];
            play.pp = Some(pp);
            play.pp_version = Some(PP_VERSION);
            if play.map_status.is_none() {
                play.map_status = status;
            }
        }
        Ok(current)
    }
}

fn standard(play: &Play, map: &Library) -> Option<f64> {
    if play.pp_version.is_some_and(|version| version > PP_VERSION) {
        return None;
    }
    let config = play.replay_config().ok()?;
    let stats = play.stats.as_ref()?;
    if !config.supports_pp()
        || config.practice_only()
        || stats.score != play.score
        || stats.max_combo != play.combo
        || stats.misses != play.misses
    {
        return None;
    }
    profiles::estimate(map, 0, &play.map, &config, stats)
}

impl App {
    pub(super) fn estimate_again(&mut self) -> Result<(), String> {
        if self.page.job.is_some() {
            return Err("The pp are already being worked out.".into());
        }
        let mode = self.page.mode;
        let dir = self.lib.dir.clone();
        let builder = thread::Builder::new().name("profile-pp".into());
        let job = if mode == Ruleset::Osu {
            let book = profiles::read(&dir)?;
            self.same_plays(&book)?;
            let rows = Rows::new(&self.lib);
            let mut sources = HashMap::new();
            for play in &book.plays {
                if sources.contains_key(&play.map) {
                    continue;
                }
                let row = rows.find(&play.map, &play.source);
                if let Some(Ok(one)) = row.map(|row| self.lib.selection(row)) {
                    sources.insert(play.map.clone(), one);
                }
            }
            builder.spawn(move || {
                let plays = book.plays.iter().enumerate();
                let changes: Vec<_> = plays
                    .filter_map(|(i, play)| {
                        let map = sources.get(&play.map)?;
                        let pp = standard(play, map)?;
                        Some((i, pp, map.maps[0].catalogue.status))
                    })
                    .collect();
                Preview {
                    mode,
                    dir,
                    skipped: book.plays.len() - changes.len(),
                    original: book,
                    changes,
                }
            })
        } else {
            let history = self.page.history.as_ref();
            let history = history.ok_or("Wait for the scores to be read.")?;
            let (book, maps) = (history.book.clone(), history.maps.clone());
            let failed = history.failed.clone();
            builder.spawn(move || {
                let plays = book.plays.iter().enumerate();
                let changes: Vec<_> = plays
                    .filter(|(i, _)| !failed[*i])
                    .filter_map(|(i, play)| {
                        let source = maps.get(&play.map)?;
                        let pp = profiles::native::recalculate(mode, &dir, source, play)?;
                        Some((i, pp, play.map_status))
                    })
                    .collect();
                Preview {
                    mode,
                    dir,
                    skipped: book.plays.len() - changes.len(),
                    original: book,
                    changes,
                }
            })
        };
        self.page.job = Some(job.map_err(|e| e.to_string())?);
        self.ui.notify(ritsu_lang::tr("prof.estimating").into());
        Ok(())
    }

    pub(super) fn finish_estimates(&mut self) {
        if !self.page.job.as_ref().is_some_and(|job| job.is_finished()) {
            return;
        }
        let done = self.page.job.take().map(JoinHandle::join);
        let Some(Ok(preview)) = done else {
            self.ui.warn("The pp could not be worked out.".into());
            return;
        };
        match self.keep_estimates(&preview) {
            Ok(()) => {
                let done = ritsu_lang::count("prof.estimated", preview.changes.len());
                let kept = ritsu_lang::count("prof.estimate_kept", preview.skipped);
                let all = [done, kept];
                let said = if preview.skipped > 0 {
                    &all[..]
                } else {
                    &all[..1]
                };
                self.ui.notify(said.join(" "));
            }
            Err(e) => self.ui.warn(e),
        }
    }
    pub(super) fn keep_estimates(&mut self, preview: &Preview) -> Result<(), String> {
        if preview.dir != self.lib.dir {
            return Err("The profile changed. Work the pp out again.".into());
        }
        if preview.mode == Ruleset::Osu {
            let book = preview.apply(profiles::read(&self.lib.dir)?)?;
            self.save_profile_book(book)?;
            self.load_profile_book()?;
        } else {
            let sources = Sources::new(self, preview.mode);
            let mut history = History::load(&self.lib.dir, preview.mode, sources)?;
            let book = preview.apply(history.book.clone())?;
            history.save(book)?;
            self.speedrun.refresh(preview.mode);
        }
        self.page_changed();
        Ok(())
    }
}
