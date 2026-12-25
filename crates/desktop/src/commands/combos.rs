//! What scores would give without their misses, worked out aside.
use super::*;
use ritsu_contracts::profiles::Ruleset;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

/// Between two updates of the rows.
const REFRESH: Duration = Duration::from_millis(120);

pub(super) struct Job {
    /// In the history on screen.
    pub score: usize,
    pub file: PathBuf,
    pub play: ritsu_contracts::profiles::Play,
    pub mode: Option<Ruleset>,
}
#[derive(Default)]
pub(super) struct Combos {
    /// Nothing when a score cannot be estimated.
    known: HashMap<usize, Option<f64>>,
    work: Option<mpsc::Receiver<(usize, Option<f64>)>>,
    shown: Option<Instant>,
    new: bool,
}
impl Combos {
    pub fn started(&self) -> bool {
        self.work.is_some() || !self.known.is_empty()
    }
    pub fn get(&self, score: usize) -> Option<f64> {
        self.known.get(&score).copied().flatten()
    }
    /// Closing the search stops the work: nobody listens any more.
    pub fn start(&mut self, jobs: Vec<Job>) {
        let (send, receive) = mpsc::channel();
        self.work = Some(receive);
        std::thread::spawn(move || {
            for job in jobs {
                let pp = estimate(&job).ok();
                if send.send((job.score, pp)).is_err() {
                    return;
                }
            }
        });
    }
}
fn estimate(job: &Job) -> Result<f64, String> {
    match job.mode {
        Some(mode) => modes::full_combo(mode, &job.play, &job.file),
        None => reports::full_combo(&job.play, &job.file),
    }
}

impl App {
    pub(super) fn poll_combos(&mut self, ctx: &Context) {
        let combos = &mut self.commands.combos;
        let Some(work) = &combos.work else { return };
        loop {
            match work.try_recv() {
                Ok((score, pp)) => {
                    combos.known.insert(score, pp);
                    combos.new = true;
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    combos.work = None;
                    combos.shown = None;
                    break;
                }
            }
        }
        let due = combos.shown.is_none_or(|at| at.elapsed() >= REFRESH);
        if combos.new && due {
            combos.new = false;
            combos.shown = Some(Instant::now());
            if self.commands.asked == "nochoke" {
                self.commands.finder.ask_again();
            }
        }
        if combos.work.is_some() || combos.new {
            ctx.request_repaint_after(REFRESH);
        }
    }
}
