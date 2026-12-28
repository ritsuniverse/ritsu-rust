//! Plays, results and screens that the Interface Workshop shows without a
//! game: the selected beatmap with made-up numbers. Nothing of it is saved.
use crate::{Client, arrange, launch::Launch, settings::Seen, topbar, underlay};
use egui::{Context, Rect};
use ritsu_contracts::{
    Action, Kind, MapInfo, Object, ResultReport, Screen, Settings, Stats, View,
    profiles::page::Ask,
    run::{Cause, Clicks, Live, Mark, Past, Run},
    song_select::Score,
};
use std::sync::Arc;

/// Of the beatmap, where the made-up play is.
const AT: f64 = 0.42;

struct Sample {
    map: MapInfo,
    stats: Stats,
    objects: Vec<Object>,
    timing: Vec<(f64, f64)>,
    now: f64,
}

impl Sample {
    fn new(map: Option<&MapInfo>, whole: bool) -> Self {
        let map = map.cloned().unwrap_or_else(|| MapInfo {
            catalogue: Default::default(),
            source: String::new(),
            difficulty: None,
            favorite: false,
            title: "Ritsu".into(),
            artist: "Ritsu".into(),
            version: "Insane".into(),
            creator: "Ritsu".into(),
            duration_ms: 180_000.,
            count: 640,
            best: 0,
        });
        let count = (map.count.max(40) as f64 * if whole { 1. } else { AT }) as u32;
        let (n100, n50, misses) = (count / 40 + 1, count / 300, 2);
        let combo = count * 3 / 5;
        let stats = Stats {
            score: 612_480 + if whole { 351_207 } else { 0 },
            combo: count / 4,
            max_combo: combo,
            n300: count - n100 - n50 - misses,
            n100,
            n50,
            misses,
            ..Default::default()
        };
        let end = map.duration_ms.max(20_000.);
        // The same waves each time: the numbers do not jump between two frames.
        let timing = (0..count.min(900)).map(|i| {
            let x = f64::from(i);
            let part = x / f64::from(count.min(900)) * if whole { 1. } else { AT };
            (part * end, (x * 0.7).sin() * 9. + (x * 2.9).cos() * 7. - 2.)
        });
        let now = AT * end;
        Self {
            timing: timing.collect(),
            objects: objects(now),
            stats,
            now,
            map,
        }
    }
    fn run(&self, song: &ritsu_contracts::song_select::Song, player: &str, whole: bool) -> Run {
        let mut song = song.clone();
        if !song.scores.iter().any(|score| score.own) {
            let mut scores = song.scores.to_vec();
            scores.push(Score {
                player: player.into(),
                own: true,
                points: 934_120,
                accuracy: 97.61,
                combo: self.stats.max_combo * 9 / 10,
                misses: 4,
                pp: Some(203.4),
                grade: "A",
                ..Default::default()
            });
            song.scores = scores.into();
        }
        let past = [
            (0.31, 402_110, 96.2),
            (0.58, 640_230, 97.1),
            (1., 934_120, 97.61),
        ];
        let past = past.map(|(at, score, accuracy)| Past {
            at,
            score,
            accuracy,
            combo: self.stats.max_combo / 2,
            misses: 3,
            pp: (at >= 1.).then_some(203.4),
        });
        let end = if whole { self.now / AT } else { self.now };
        let marks = [(0.21, 0), (0.37, 100), (0.52, 50), (0.71, 0), (0.88, 100)];
        Run {
            player: player.into(),
            song,
            past: past.to_vec(),
            pauses: 1,
            marks: marks
                .map(|(at, grade)| Mark {
                    ms: at * end,
                    grade,
                })
                .to_vec(),
            cause: Cause::Health,
            queue: Some((3, self.map.title.clone())),
            ..Default::default()
        }
    }
}

const LIVE: Live = Live {
    pp: Some(148.2),
    stars: Some(4.86),
    ahead: Some(12_400),
};
impl crate::Gameplay {
    /// What the HUD says around a play, made up for a workshop.
    pub fn stand_in(&mut self, player: Option<&str>) {
        if player.is_some() == self.extras.is_some() {
            return;
        }
        self.extras = player.map(|player| {
            let run = Sample::new(None, false).run(&Default::default(), player, false);
            crate::gameplay::extras::Extras {
                run: Arc::new(run),
                live: LIVE,
                ..Default::default()
            }
        });
    }
}

/// A slider, then a few circles in its rhythm.
fn objects(now: f64) -> Vec<Object> {
    let object = |index: usize, pos, start: f64, end: f64, kind| Object {
        index,
        combo_start: now - 200.,
        decoy: None,
        flick: None,
        pos,
        start: now + start,
        end: now + end,
        kind,
        number: index + 1,
        combo_index: 0,
        map_colour: None,
        marks: Default::default(),
    };
    let path = (0..=24).map(|i| {
        let t = i as f32 / 24.;
        [
            120. + 150. * t,
            210. - 70. * (t * std::f32::consts::PI).sin(),
        ]
    });
    let slider = Kind::Slider {
        path: path.collect::<Vec<_>>().into(),
        repeats: 1,
        tick_positions: vec![],
    };
    vec![
        object(0, [120., 210.], -120., 260., slider),
        object(1, [330., 150.], 380., 380., Kind::Circle),
        object(2, [400., 230.], 520., 520., Kind::Circle),
        object(3, [310., 300.], 660., 660., Kind::Circle),
    ]
}

/// What the Interface Workshop shows, and where.
pub(crate) struct Scene {
    pub on: Seen,
    pub area: Rect,
    /// The player tries it: the pointer and the keys go to the screen.
    pub live: bool,
}

impl Client {
    /// Draws the screen inside the scene, and says where its parts are.
    pub(crate) fn stand_in(
        &mut self,
        ctx: &Context,
        view: &View<'_>,
        settings: &Settings,
        scene: &Scene,
    ) -> Vec<arrange::Seen> {
        let window = ctx.input_mut(|i| std::mem::replace(&mut i.screen_rect, scene.area));
        let part = scene.area.size() / window.size();
        let part = part.x.max(part.y).min(1.);
        let view = &View { settings, ..*view };
        if scene.live {
            topbar::smaller(part, || self.scene_screen(ctx, view, scene.on));
        } else {
            arrange::watch(ctx);
            let mut draw = || self.scene_screen(ctx, view, scene.on);
            let asked = topbar::smaller(part, || underlay(ctx, &mut draw));
            // The page asks once for what it shows.
            if matches!(asked, Action::Page(Ask::Read(_))) {
                self.asked = Some(asked);
            }
            // The game hides it.
            ctx.set_cursor_icon(egui::CursorIcon::Default);
        }
        let parts = arrange::parts(ctx);
        ctx.input_mut(|i| i.screen_rect = window);
        parts
    }

    fn scene_screen(&mut self, ctx: &Context, view: &View<'_>, on: Seen) -> Action {
        let map = view.maps.get(view.selected);
        let sample = |whole| Sample::new(map, whole);
        match on {
            Seen::Launch => {
                let sample = sample(false);
                let clicks = Clicks::new(&sample.timing, 1.);
                let page = Launch {
                    map: &sample.map,
                    cover: view.cover,
                    revision: view.library_revision,
                    config: view.config,
                    elapsed: 10.,
                    enabled: true,
                    replay: false,
                    clicks: clicks.as_ref(),
                    most: 500,
                    left: None,
                    progress: Some(0.4),
                };
                let mut settings = view.settings.clone();
                self.heading
                    .update_cover(ctx, view.cover, view.library_revision);
                crate::page(ctx, |ui| {
                    self.launch_screen(ui, &page, &mut settings, &mut 0);
                });
                arrange::restack(ctx, &view.settings.interface);
            }
            Seen::Play | Seen::Pause => {
                let screen = if on == Seen::Pause {
                    Screen::Paused
                } else {
                    Screen::Playing
                };
                self.with_sample(ctx, view, &sample(false), screen, LIVE);
            }
            Seen::Results => {
                self.with_sample(ctx, view, &sample(true), Screen::Results, Live::default());
            }
            _ => return self.screen(ctx, view),
        }
        Action::None
    }

    /// The last play of the player comes back untouched.
    fn with_sample(
        &mut self,
        ctx: &Context,
        view: &View<'_>,
        sample: &Sample,
        screen: Screen,
        live: Live,
    ) {
        let whole = screen == Screen::Results;
        let player = self.settings.host.local.player().to_owned();
        let run = sample.run(&self.about.song, &player, whole);
        let run = std::mem::replace(&mut self.run, Arc::new(run));
        let live = std::mem::replace(&mut self.live, live);
        let review = self.review.take();
        let report = self.scores.report.replace(ResultReport {
            pp: Some(214.7),
            pp_delta: 3.4,
            best: true,
            rank: 1,
            attempts: 4,
            previous_best: 934_120,
        });
        let maps = std::slice::from_ref(&sample.map);
        let shown = View {
            screen,
            stats: &sample.stats,
            maps,
            selected: 0,
            replay: false,
            can_replay: true,
            failure_progress: None,
            failed: false,
            time_ms: sample.now,
            first_hit_ms: 1000.,
            preempt_ms: 600.,
            radius: 32.,
            cursor: [190., 150.],
            objects: &sample.objects,
            timing: &sample.timing,
            windows: [36., 82., 128.],
            health: 0.82,
            break_progress: 0.,
            tracking: true,
            pressed: true,
            keys: 1,
            leaving: &[],
            beat: None,
            hits: &[],
            last_hit: None,
            error: None,
            ..*view
        };
        self.screen(ctx, &shown);
        self.run = run;
        self.live = live;
        self.review = review;
        self.scores.report = report;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_keeps_its_proportions_when_it_is_small() {
        let window = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280., 720.));
        let small = Rect::from_min_size(window.min, window.size() * 0.4);
        let unit = topbar::smaller(0.4, || topbar::unit(small));
        assert!((unit - topbar::unit(window) * 0.4).abs() < 0.001);
        // The game itself keeps a size that can be read.
        assert_eq!(topbar::unit(window), 7.4);
    }

    #[test]
    fn the_made_up_play_is_the_same_at_every_frame() {
        let [a, b] = [0, 1].map(|_| Sample::new(None, false));
        assert_eq!((a.stats.clone(), &a.timing), (b.stats, &b.timing));
        assert_eq!(a.now, 0.42 * 180_000.);
        let judged = a.stats.n300 + a.stats.n100 + a.stats.n50 + a.stats.misses;
        assert_eq!(judged as usize, a.timing.len());
        assert!(a.stats.max_combo >= a.stats.combo);
        let run = a.run(&Default::default(), "Me", false);
        assert_eq!(run.best().map(|score| score.points), Some(934_120));
        assert!(run.marks.iter().all(|mark| mark.ms <= a.now));
    }
}
