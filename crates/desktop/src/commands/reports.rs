use super::*;
use ritsu_contracts::profiles::{Book, Play, PlayConfig};
use std::{
    collections::{BTreeSet, HashMap},
    io::Read,
};

fn projection(book: &Book, id: &str, amount: f64, reach: bool) -> Result<String, String> {
    if !amount.is_finite() || amount <= 0. || amount > 1e7 {
        return Err("Enter a positive PP value up to 10 million".into());
    }
    let summary = book.summary();
    let mut scores = Vec::new();
    let mut previous: f64 = 0.;
    for i in summary.best {
        let p = &book.plays[i];
        let pp = p.pp.unwrap_or_default();
        if p.map == id {
            previous = pp;
        } else {
            scores.push(pp);
        }
    }
    let total = |pp: f64| {
        let pp = pp.max(previous);
        let at = scores.partition_point(|x| *x > pp);
        let weighted = scores[..at]
            .iter()
            .copied()
            .chain([pp])
            .chain(scores[at..].iter().copied())
            .rev()
            .fold(0., |sum, p| p + sum * 0.95);
        weighted + (417. - 1. / 3.) * (1. - 0.995_f64.powf((scores.len() + 1) as f64))
    };
    if reach {
        if amount <= summary.pp {
            return Ok("Already reached".into());
        }
        let (mut lo, mut hi) = (0., amount);
        for _ in 0..55 {
            let mid = (lo + hi) * 0.5;
            if total(mid) < amount {
                lo = mid
            } else {
                hi = mid
            }
        }
        Ok(format!(
            "Required eligible play ≈ {:.2} pp for {amount:.2} pp",
            (hi * 100.).ceil() / 100.
        ))
    } else {
        Ok(format!(
            "Assuming an eligible play · {:.2} ➡ {:.2} pp",
            summary.pp,
            total(amount)
        ))
    }
}

fn pins(dir: &std::path::Path) -> Result<BTreeSet<String>, String> {
    match std::fs::read(dir.join("marked-scores.json")) {
        Ok(data) => serde_json::from_slice(&data).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn key(p: &Play, i: usize) -> String {
    format!("{}-{}-{i}", p.map, p.unix_seconds)
}
fn score(p: &Play) -> String {
    let pp = p.pp.map_or("—".into(), |v| format!("{v:.1} pp"));
    format!(
        "{} · {} · {:.2}% · {} · {pp}",
        p.title,
        p.mods_label(),
        p.accuracy,
        p.score
    )
}

// Match RitsuLocalCommandFamilies.recommendRitsuMaps. The book has no star
// snapshots, so use the current browser's known ratings for recorded plays.
fn recommendations(library: &Library, book: &Book) -> (f64, Vec<(usize, f64)>) {
    let mut ids = HashMap::new();
    let mut sources = HashMap::new();
    for play in &book.plays {
        if !play.map.is_empty() {
            *ids.entry(play.map.as_str()).or_insert(0_u64) += 1;
        }
        if !play.source.is_empty() {
            *sources.entry(play.source.as_str()).or_insert(0_u64) += 1;
        }
    }
    let mut total = 0.;
    let mut count = 0;
    let mut candidates = Vec::new();
    let mut seen = BTreeSet::new();
    for (i, (map, id)) in library.maps.iter().zip(&library.ids).enumerate() {
        let Some(stars) = map
            .difficulty
            .map(|d| d.stars)
            .filter(|s| s.is_finite() && *s > 0.)
        else {
            continue;
        };
        if map.catalogue.converted || (!id.is_empty() && !seen.insert(id.as_str())) {
            continue;
        }
        let plays = if id.is_empty() {
            library
                .files
                .get(i)
                .and_then(|path| path.file_name()?.to_str())
                .and_then(|name| sources.get(name))
        } else {
            ids.get(id.as_str())
        };
        if let Some(&n) = plays {
            total += stars * n as f64;
            count += n;
        } else {
            candidates.push((i, stars));
        }
    }
    let target = if count == 0 { 3. } else { total / count as f64 };
    candidates.sort_by(|a, b| (a.1 - target).abs().total_cmp(&(b.1 - target).abs()));
    candidates.truncate(20);
    (target, candidates)
}

impl App {
    pub(super) fn command_report(&mut self, name: &str, args: &str) -> Result<Report, String> {
        let mut r = Report {
            title: format!("/{name}"),
            ..Default::default()
        };
        if !self.modes.active() && matches!(name, "scores" | "whatif" | "reach") {
            self.lib.select_linked(self.selected)?;
        }
        let mode = self.modes.mode;
        let library = self.browser_library();
        let selected = self.browser_selected();
        let history = if let Some(mode) = mode.filter(|_| {
            !matches!(
                name,
                "map find" | "simulate map" | "compare profile" | "compare top"
            )
        }) {
            Some(crate::profiles::native::History::load(
                &self.lib.dir,
                mode,
                crate::profiles::native::Sources::new(self, mode),
            )?)
        } else {
            None
        };
        let book = history
            .as_ref()
            .map_or_else(|| self.ui.command_book(), |h| &h.book);
        let id = library.ids.get(selected).map_or("", String::as_str);
        if let Some(mode) = mode {
            r.title.push_str(&format!(" · {mode:?}"));
        }
        let choice = |i: usize| {
            if history.is_some() {
                let p = &book.plays[i];
                p.replay.as_ref().map_or(Choice::Info, |file| {
                    Choice::Native(p.map.clone(), file.clone())
                })
            } else {
                Choice::Score(i)
            }
        };
        let mark_key = |p: &Play, i: usize| match (mode, &p.replay) {
            (Some(m), Some(file)) => format!("{m:?}/{}/{file}", p.map),
            _ => key(p, i),
        };
        let map_name = |i: usize| {
            let m = &self.browser_library().maps[i];
            format!("{} — {} [{}]", m.artist, m.title, m.version)
        };
        match name {
            "whatif" | "reach" => r.rows.push((
                projection(
                    book,
                    id,
                    args.parse().map_err(|_| "Enter PP after the command")?,
                    name == "reach",
                )?,
                Choice::Info,
            )),
            "strains" => {
                let map = self.calculator_map(self.selected, &self.config, None)?;
                let rosu_pp::any::Strains::Osu(s) = rosu_pp::Difficulty::new()
                    .mods(self.config.mods)
                    .clock_rate(self.config.rate())
                    .checked_strains(&map)
                    .map_err(|_| "Cannot calculate this map")?
                else {
                    return Err("Choose an osu!standard difficulty".into());
                };
                r.title = map_name(self.selected);
                r.graph = vec![s.aim, s.speed];
            }
            "map find" | "simulate map" => {
                if args.is_empty() {
                    return Err("Enter a title or a set ID after the command".into());
                }
                let q = args.to_lowercase();
                let set = q.split_once("/beatmapsets/").map_or(q.as_str(), |(_, s)| {
                    s.split(['#', '?', '/']).next().unwrap_or_default()
                });
                for (i, map) in self.browser_library().maps.iter().enumerate() {
                    let title = map_name(i);
                    if title.to_lowercase().contains(&q)
                        || map.catalogue.set_id.as_deref() == Some(set)
                    {
                        r.rows.push((title, Choice::Map(i, name == "simulate map")));
                        if r.rows.len() == 100 {
                            break;
                        }
                    }
                }
            }
            "recommend" => {
                let (target, candidates) = recommendations(library, book);
                if candidates.is_empty() {
                    return Err("No unplayed native difficulties with known star ratings".into());
                }
                r.title.push_str(&format!(" · Unplayed near {target:.2} ★"));
                for (i, s) in candidates {
                    r.rows
                        .push((format!("{s:.2} ★   {}", map_name(i)), Choice::Map(i, false)));
                }
            }
            "compare profile" | "compare top" => {
                let root = self.lib.dir.parent().ok_or("No profiles folder")?;
                for (dir, label) in crate::preferences::profiles(root) {
                    let b = if let Some(m) = mode {
                        crate::profiles::native::History::load(
                            &root.join(dir),
                            m,
                            crate::profiles::native::Sources::new(self, m),
                        )?
                        .book
                    } else {
                        crate::profiles::read(&root.join(dir))?
                    };
                    let summary = b.summary();
                    r.rows.push((
                        format!(
                            "{label} · {:.2} pp · {:.2}% · {} plays",
                            summary.pp,
                            summary.accuracy,
                            b.plays.len()
                        ),
                        Choice::Info,
                    ));
                    if name == "compare top" {
                        for &i in summary.best.iter().take(5) {
                            let p = &b.plays[i];
                            let line = mode.map_or_else(
                                || score(p),
                                |m| format!("{} · {}", p.title, super::modes::score_line(m, p)),
                            );
                            r.rows.push((line, Choice::Info));
                        }
                    }
                }
            }
            "mostplayed" => {
                let mut counts = HashMap::new();
                for (i, p) in book.plays.iter().enumerate() {
                    let row = counts.entry(&p.map).or_insert((0usize, i));
                    row.0 += 1;
                    row.1 = i;
                }
                let mut rows: Vec<_> = counts.into_values().collect();
                rows.sort_by_key(|row| std::cmp::Reverse(*row));
                for (count, i) in rows.into_iter().take(100) {
                    r.rows.push((
                        format!("{count} plays · {}", book.plays[i].title),
                        choice(i),
                    ));
                }
            }
            "recent" | "compare" | "compare score" | "history" | "top" | "scores" | "pinned"
            | "mapper top" | "nochoke" => {
                let marked = pins(&self.lib.dir)?;
                let mut rows: Vec<usize> = (0..book.plays.len()).collect();
                match name {
                    "top" => rows = book.summary().best,
                    "scores" | "compare" | "compare score" => {
                        rows.retain(|&i| book.plays[i].map == id);
                        rows.sort_by_key(|&i| std::cmp::Reverse(book.plays[i].score));
                    }
                    "mapper top" | "pinned" => {
                        if name == "mapper top" {
                            if args.is_empty() {
                                return Err("Enter a mapper name after the command".into());
                            }
                            let q = args.to_lowercase();
                            let ids: BTreeSet<_> = library
                                .maps
                                .iter()
                                .zip(&library.ids)
                                .filter(|(m, id)| {
                                    !id.is_empty() && m.creator.to_lowercase().contains(&q)
                                })
                                .map(|(_, id)| id)
                                .collect();
                            rows.retain(|&i| ids.contains(&book.plays[i].map));
                        } else {
                            rows.retain(|&i| marked.contains(&mark_key(&book.plays[i], i)));
                        }
                        rows.sort_by(|&a, &b| {
                            book.plays[b]
                                .pp
                                .partial_cmp(&book.plays[a].pp)
                                .unwrap_or(std::cmp::Ordering::Equal)
                        });
                    }
                    _ => rows.sort_by_key(|&i| std::cmp::Reverse(book.plays[i].unix_seconds)),
                }
                if name == "recent" {
                    rows.truncate(1);
                }
                for i in rows {
                    let p = &book.plays[i];
                    let prefix = if marked.contains(&mark_key(p, i)) {
                        "★ "
                    } else {
                        ""
                    };
                    r.rows.push((
                        if let Some(h) = &history {
                            format!(
                                "{prefix}{} · {} · {}× · {} miss · {}",
                                h.grades[i],
                                p.title,
                                p.combo,
                                p.misses,
                                super::modes::score_line(h.mode, p)
                            )
                        } else {
                            format!("{prefix}{}", score(p))
                        },
                        if name == "nochoke" {
                            if let Some(h) = &history {
                                if h.failed[i] {
                                    continue;
                                }
                                let Some(path) = h.maps.get(&p.map) else {
                                    continue;
                                };
                                Choice::NativeCombo(Box::new(p.clone()), path.clone())
                            } else {
                                Choice::FullCombo(i)
                            }
                        } else {
                            choice(i)
                        },
                    ));
                }
            }
            _ => return Err("Unknown command".into()),
        }
        Ok(r)
    }
    pub(super) fn toggle_native_mark(&self, id: &str, file: &str) -> Result<(), String> {
        let mode = self.modes.mode.ok_or("Mode changed")?;
        self.toggle_key(format!("{mode:?}/{id}/{file}"))
    }
    pub(super) fn toggle_mark(&self, i: usize) -> Result<(), String> {
        let p = self
            .ui
            .command_book()
            .plays
            .get(i)
            .ok_or("Score unavailable")?;
        self.toggle_key(key(p, i))
    }
    fn toggle_key(&self, key: String) -> Result<(), String> {
        let mut marks = pins(&self.lib.dir)?;
        if !marks.remove(&key) {
            marks.insert(key);
        }
        atomic(
            &self.lib.dir.join("marked-scores.json"),
            &serde_json::to_vec(&marks).map_err(|e| e.to_string())?,
        )
    }
    fn calculator_map(
        &self,
        index: usize,
        config: &PlayConfig,
        check: Option<&str>,
    ) -> Result<rosu_pp::Beatmap, String> {
        let mut bytes = Vec::new();
        std::fs::File::open(self.lib.source(index)?)
            .and_then(|f| f.take(8_000_001).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes.len() > 8_000_000
            || check.is_some_and(|id| blake3::hash(&bytes).to_hex().as_str() != id)
        {
            return Err("Map changed or exceeds calculator size limit".into());
        }
        let mut map = rosu_pp::Beatmap::from_bytes(&bytes).map_err(|e| e.to_string())?;
        difficulty::apply_stats(&mut map, config);
        Ok(map)
    }
    pub(super) fn full_combo(&self, i: usize) -> Result<Report, String> {
        let p = self
            .ui
            .command_book()
            .plays
            .get(i)
            .ok_or("Score unavailable")?;
        let index = self
            .lib
            .ids
            .iter()
            .position(|id| id == &p.map)
            .ok_or("Load the score's difficulty first")?;
        let config = p.replay_config()?;
        if !config.supports_pp() {
            return Err("PP unavailable for these mods".into());
        }
        let map = self.calculator_map(index, &config, Some(&p.map))?;
        let pp = rosu_pp::osu::OsuPerformance::new(&map)
            .mods(config.mods)
            .clock_rate(config.rate())
            .lazer(true)
            .accuracy(p.accuracy)
            .misses(0)
            .checked_calculate()
            .map_err(|_| "PP unavailable")?
            .pp;
        Ok(Report {
            title: p.title.clone(),
            rows: vec![(
                format!("Estimated FC at {:.2}% · {pp:.2} pp", p.accuracy),
                Choice::Info,
            )],
            ..Default::default()
        })
    }
}

pub(super) fn graph(ui: &mut egui::Ui, lines: &[Vec<f64>], labels: &[&str]) {
    for (line, name, color) in lines
        .iter()
        .zip(if labels.is_empty() {
            &["Aim", "Speed"][..]
        } else {
            labels
        })
        .zip([
            Color32::LIGHT_RED,
            Color32::LIGHT_BLUE,
            Color32::LIGHT_GREEN,
            Color32::YELLOW,
        ])
        .map(|((l, n), c)| (l, n, c))
    {
        let max = line.iter().copied().fold(0., f64::max);
        ui.colored_label(
            color,
            format!("{name} · peak {max:.1} · {:.1}s", line.len() as f64 * 0.4),
        );
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 75.), egui::Sense::hover());
        let points = line
            .iter()
            .enumerate()
            .map(|(i, v)| {
                egui::pos2(
                    rect.left() + rect.width() * i as f32 / line.len() as f32,
                    rect.bottom() - rect.height() * (v / max.max(0.01)) as f32,
                )
            })
            .collect();
        ui.painter()
            .add(egui::Shape::line(points, egui::Stroke::new(1.5_f32, color)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recommendations_weight_plays_and_skip_unknown_converted_and_played() {
        let temp = tempfile::tempdir().unwrap();
        let mut library = Library::new(temp.path().join("profile"));
        let file = temp.path().join("pulse.osu");
        std::fs::write(&file, include_bytes!("../../../../fixtures/pulse.osu")).unwrap();
        std::fs::write(temp.path().join("pulse.wav"), b"dummy").unwrap();
        library.scan(temp.path()).unwrap();
        let map = library.maps[0].clone();
        library.maps = vec![map; 6];
        library.ids = ["a", "b", "c", "d", "e", "f"].map(String::from).to_vec();
        for (map, stars) in library.maps.iter_mut().zip([6., 3., 5., 3.1, 0., 4.99]) {
            map.difficulty = Some(ritsu_contracts::Difficulty {
                stars,
                ..Default::default()
            });
        }
        library.maps[5].catalogue.converted = true;
        let mut book = Book::default();
        assert_eq!(recommendations(&library, &book).1[0], (1, 3.));
        for id in ["a", "a", "b"] {
            book.plays.push(Play {
                map: id.into(),
                ..Default::default()
            });
        }
        assert_eq!(
            recommendations(&library, &book),
            (5., vec![(2, 5.), (3, 3.1)])
        );
    }

    #[test]
    fn projection_replaces_same_difficulty_and_rejects_nonfinite() {
        let mut book = Book::default();
        book.plays.push(Play {
            map: "a".into(),
            score: 1,
            pp: Some(100.),
            ..Default::default()
        });
        assert!(projection(&book, "a", 80., false)
            .unwrap()
            .contains("102.08 ➡ 102.08"));
        assert!(projection(&book, "a", f64::NAN, false).is_err());
    }
}
