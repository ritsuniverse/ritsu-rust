//! What each of the best plays asks for, worked out aside for the skill card.
use super::{reports::beatmap, *};
use ritsu_contracts::profiles::{
    skills::{SkillCard, Worth, PLAYS},
    Play, PlayConfig,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::mpsc,
    time::{Duration, Instant},
};

/// Between two updates of the card.
const REFRESH: Duration = Duration::from_millis(150);

#[derive(Default)]
pub(super) struct Skills {
    work: Option<mpsc::Receiver<Option<Worth>>>,
    read: Vec<Worth>,
    missing: usize,
    of: usize,
    shown: Option<Instant>,
}
impl Skills {
    fn card(&self) -> SkillCard {
        SkillCard::new(&self.read, self.missing, self.of)
    }
    #[cfg(test)]
    pub(super) fn reads(&self) -> bool {
        self.work.is_some()
    }
}

/// The pp of a play as the game counts it, skill by skill.
fn worth(i: usize, p: &Play, file: &Path) -> Result<Worth, String> {
    let config = match &p.config {
        Some(_) => p.replay_config()?,
        None => PlayConfig::standard(p.mods),
    };
    if !config.supports_pp() {
        return Err("PP unavailable for these mods".into());
    }
    let map = beatmap(file, &config, Some(&p.map))?;
    let play = rosu_pp::osu::OsuPerformance::new(&map)
        .mods(config.mods)
        .clock_rate(config.rate())
        .lazer(true)
        .combo(p.combo);
    let play = match &p.stats {
        Some(stats) => play
            .n300(stats.n300)
            .n100(stats.n100)
            .n50(stats.n50)
            .misses(stats.misses)
            .large_tick_hits(stats.tick_hits)
            .slider_end_hits(stats.tail_hits),
        None => play.accuracy(p.accuracy).misses(p.misses),
    };
    let got = play.checked_calculate().map_err(|_| "PP unavailable")?;
    let parts = [got.pp_aim, got.pp_speed, got.pp_acc, got.pp_reading];
    if !parts.iter().all(|pp| pp.is_finite()) {
        return Err("PP unavailable".into());
    }
    let ends = map.hit_objects.first().zip(map.hit_objects.last());
    let length = ends.map_or(0., |(a, b)| b.start_time - a.start_time);
    Ok(Worth {
        play: i,
        pp: p.pp.unwrap_or(got.pp),
        parts,
        stars: got.stars(),
        bpm: map.bpm() * config.rate(),
        seconds: length / config.rate() / 1000.,
    })
}

impl App {
    pub(super) fn open_skills(&mut self) {
        let book = self.ui.command_book();
        let mut best = book.summary().best;
        best.truncate(PLAYS);
        let of = best.len();
        let mut rows = HashMap::new();
        for (i, id) in self.lib.ids.iter().enumerate() {
            rows.entry(id.as_str()).or_insert(i);
        }
        let jobs: Vec<(usize, Play, Option<PathBuf>)> = best
            .into_iter()
            .map(|i| {
                let play = book.plays[i].clone();
                let row = rows.get(play.map.as_str());
                let file = row.and_then(|row| self.lib.source(*row).ok());
                (i, play, file)
            })
            .collect();
        let (send, receive) = mpsc::channel();
        // Closing the card stops the work: nobody listens any more.
        std::thread::spawn(move || {
            for (i, play, file) in jobs {
                let worth = file.and_then(|file| worth(i, &play, &file).ok());
                if send.send(worth).is_err() {
                    return;
                }
            }
        });
        self.commands.skills = Skills {
            work: (of > 0).then_some(receive),
            of,
            ..Default::default()
        };
        self.ui.show_skills(self.commands.skills.card());
    }

    pub(super) fn poll_skills(&mut self, ctx: &Context) {
        let skills = &mut self.commands.skills;
        let Some(work) = &skills.work else { return };
        if !self.ui.skills_open() {
            *skills = Skills::default();
            return;
        }
        let mut over = false;
        loop {
            match work.try_recv() {
                Ok(Some(worth)) => skills.read.push(worth),
                Ok(None) => skills.missing += 1,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    over = true;
                    break;
                }
            }
        }
        if over || skills.shown.is_none_or(|at| at.elapsed() >= REFRESH) {
            skills.shown = Some(Instant::now());
            self.ui.show_skills(skills.card());
        }
        if over {
            skills.work = None;
        }
        ctx.request_repaint_after(REFRESH);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_play_is_read_skill_by_skill() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.osu");
        let mut text = String::from(
            "osu file format v14\n[General]\nMode: 0\n[Difficulty]\nHPDrainRate:5\nCircleSize:4\nOverallDifficulty:8\nApproachRate:9\nSliderMultiplier:1.4\nSliderTickRate:1\n[TimingPoints]\n0,333.33,4,2,1,60,1,0\n[HitObjects]\n",
        );
        for i in 0..200 {
            let (x, y) = (if i % 2 == 0 { 80 } else { 420 }, 60 + i % 5 * 60);
            text += &format!("{x},{y},{},1,0,0:0:0:0:\n", 1000 + i * 166);
        }
        std::fs::write(&file, &text).unwrap();
        let play = Play {
            map: blake3::hash(text.as_bytes()).to_hex().to_string(),
            accuracy: 99.,
            combo: 200,
            ..Default::default()
        };
        let worth = worth(3, &play, &file).unwrap();
        assert_eq!(worth.play, 3);
        assert!(worth.parts.iter().all(|pp| *pp >= 0.) && worth.parts[0] > 1.);
        assert!((worth.bpm - 180.).abs() < 1.);
        assert!((worth.seconds - 33.).abs() < 1.);
        // Another version of the beatmap is not this play.
        std::fs::write(&file, text + "\n").unwrap();
        assert!(super::worth(3, &play, &file).is_err());
    }
}
