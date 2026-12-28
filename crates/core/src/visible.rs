use super::{active::Active, Chart, Game, Kind, Marks, Object, State};

/// The longest animation after a judgement, in milliseconds of the map: the
/// lighting of a hit (DrawableOsuJudgement, ppy, MIT).
const LINGER: f64 = 1400.;

/// When nothing is left on screen of an object that was judged to its end.
pub(super) fn gone(o: &Object, marks: &Marks) -> f64 {
    let judged = match o.kind {
        Kind::Slider { .. } => o.end,
        _ => marks.head.map_or(o.end, |head| head.at),
    };
    judged + LINGER
}

/// Private to one simulation. Retrying, rewinding a replay or rebuilding a
/// workshop head replaces the Game, including its projection of the chart.
#[derive(Default)]
pub(super) struct Visible {
    objects: Vec<Object>,
    leaving: Vec<Object>,
    ticks: Vec<Vec<[f32; 2]>>,
    chart: String,
    preempt: f64,
    at: Option<f64>,
    next_start: f64,
    next_tick: f64,
}

impl Game {
    /// Refresh only on a visibility boundary. Input and HUD state still advance
    /// independently on every simulation step, including at the same timestamp.
    pub fn prepare_objects(&mut self, chart: &Chart, now: f64) -> bool {
        let v = &mut self.visible;
        if v.chart == chart.id
            && v.preempt == chart.preempt
            && v.at.is_some_and(|at| {
                now == at || (now > at && now + chart.preempt < v.next_start && now < v.next_tick)
            })
        {
            return false;
        }
        v.rebuild(chart, now, &self.active, &self.states, &self.leaving);
        true
    }

    /// The last prepared list, borrowed alongside live game statistics.
    pub fn visible_objects(&self) -> &[Object] {
        &self.visible.objects
    }

    /// Those of the last prepared list that are judged to the end, for their
    /// last animation. A circle stays where it was hit.
    pub fn leaving_objects(&self) -> &[Object] {
        &self.visible.leaving
    }

    pub fn invalidate_objects(&mut self) {
        self.visible.invalidate();
    }

    pub fn clear_objects(&mut self) {
        self.visible = Visible::default();
    }

    pub fn render_objects(&self, chart: &Chart, now: f64) -> Vec<Object> {
        let mut v = Visible::default();
        v.rebuild(chart, now, &self.active, &self.states, &self.leaving);
        v.objects
    }
}

impl Visible {
    pub(super) fn invalidate(&mut self) {
        self.at = None;
    }

    fn rebuild(
        &mut self,
        chart: &Chart,
        now: f64,
        active: &Active,
        states: &[State],
        leaving: &[(usize, [f32; 2])],
    ) {
        if self.chart != chart.id {
            self.chart.clone_from(&chart.id);
        }
        self.preempt = chart.preempt;
        self.at = Some(now);
        self.next_start = f64::INFINITY;
        self.next_tick = f64::INFINITY;
        for old in self.objects.drain(..).rev() {
            if let Kind::Slider { tick_positions, .. } = old.kind {
                self.ticks.push(tick_positions);
            }
        }
        self.leaving.clear();
        for &(i, pos) in leaving {
            let (o, marks) = (&chart.objects[i], states[i].marks);
            let gone = gone(o, &marks);
            if gone <= now {
                continue;
            }
            self.next_tick = self.next_tick.min(gone);
            let kind = match &o.kind {
                Kind::Slider { path, repeats, .. } => Kind::Slider {
                    path: path.clone(),
                    repeats: *repeats,
                    tick_positions: Vec::new(),
                },
                kind => kind.clone(),
            };
            self.leaving.push(Object {
                pos,
                kind,
                marks,
                decoy: None,
                flick: None,
                ..*o
            });
        }
        for i in active.indices(chart.objects.len()) {
            let o = &chart.objects[i];
            if o.combo_start > now + chart.preempt {
                self.next_start = o.combo_start;
                break;
            }
            let state = states.get(i);
            if state.is_some_and(|s| s.done) {
                continue;
            }
            let kind = if let Kind::Slider { path, repeats, .. } = &o.kind {
                let mut tick_positions = self.ticks.pop().unwrap_or_default();
                tick_positions.clear();
                let span_duration = (o.end - o.start) / *repeats as f64;
                let span = ((now - o.start).max(0.) / span_duration).floor() as usize;
                let span_end = o.start + (span + 1) as f64 * span_duration;
                // Recheck just before a reversal to tolerate rounding between
                // the division above and the reconstructed span endpoint.
                self.next_tick = self.next_tick.min(span_end - 0.001);
                for &(t, p) in chart.checks[i].iter().skip(state.map_or(0, |s| s.next)) {
                    if t >= span_end - 0.001 {
                        break;
                    }
                    if t > now {
                        self.next_tick = self.next_tick.min(t);
                        tick_positions.push(p)
                    }
                }
                Kind::Slider {
                    path: path.clone(),
                    repeats: *repeats,
                    tick_positions,
                }
            } else {
                o.kind.clone()
            };
            self.objects.push(Object {
                kind,
                flick: o.flick.map(|mut arrow| {
                    arrow.rejected_at = state.and_then(|s| s.flick_rejected_at);
                    arrow
                }),
                marks: state.map_or(o.marks, |s| s.marks),
                decoy: o.decoy.filter(|_| !state.is_some_and(|s| s.decoy_hit)),
                ..*o
            });
        }
    }
}
