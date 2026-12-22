use super::*;
use ritsu_client::performance::PerformanceView;
use ritsu_framework::FrameMetrics;
use std::{collections::VecDeque, time::Instant};

#[derive(Default, Clone, Copy)]
struct Sample {
    at: f64,
    frame: f64,
    update: f64,
    metrics: FrameMetrics,
}
#[derive(Default)]
pub struct Monitor {
    start: Option<Instant>,
    previous: f64,
    queue: VecDeque<Sample>,
    last_report: f64,
    view: PerformanceView,
    override_mode: Option<Performance>,
}
impl Monitor {
    pub fn mode(&self, preferred: Performance) -> Performance {
        self.override_mode.unwrap_or(preferred)
    }
    fn toggle(&mut self, preferred: Performance) {
        self.override_mode = if self.override_mode.is_some() {
            None
        } else if preferred == Performance::Advanced {
            Some(Performance::Off)
        } else {
            Some(Performance::Advanced)
        };
    }
    pub fn reset_mode(&mut self) {
        self.override_mode = None
    }
    pub fn shortcut(&mut self, ctx: &Context, preferred: Performance) {
        if ctx.input(|i| {
            i.modifiers.ctrl
                && !i.modifiers.shift
                && !i.modifiers.alt
                && i.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::Key {
                            key: Key::F11,
                            pressed: true,
                            repeat: false,
                            ..
                        }
                    )
                })
        }) {
            self.toggle(preferred);
        }
    }
    pub fn present(
        &mut self,
        ctx: &Context,
        preferred: Performance,
        begin: Instant,
        metrics: FrameMetrics,
    ) {
        let mode = self.mode(preferred);
        if mode == Performance::Off {
            if self.start.take().is_some() {
                self.clear()
            }
            return;
        }
        let at = begin
            .duration_since(*self.start.get_or_insert(begin))
            .as_secs_f64()
            * 1000.;
        let frame = at - self.previous;
        self.previous = at;
        if frame > 0. {
            self.add(Sample {
                at,
                frame,
                update: begin.elapsed().as_secs_f64() * 1000.,
                metrics,
            });
        }
        ritsu_client::performance::show(ctx, mode, &self.view);
    }
    fn clear(&mut self) {
        self.queue.clear();
        self.previous = 0.;
        self.last_report = 0.;
        self.view = PerformanceView::default()
    }
    fn add(&mut self, s: Sample) {
        while self.queue.front().is_some_and(|v| s.at - v.at >= 5000.) || self.queue.len() >= 32768
        {
            self.queue.pop_front();
        }
        self.queue.push_back(s);
        if s.at - self.last_report < 100. && self.queue.len() > 1 {
            return;
        }
        self.last_report = s.at;
        let mut v = PerformanceView {
            history: vec![[0.; 6]; 100],
            ..Default::default()
        };
        let mut times = Vec::new();
        let mut total = 0.;
        let mut ticks = 0;
        let mut events = 0;
        for sample in &self.queue {
            let age = s.at - sample.at;
            let col = 99 - (age / 50.) as usize;
            let m = sample.metrics;
            let g = &mut v.history[col];
            g[0] = g[0].max(sample.frame as f32);
            g[1] = g[1].max(sample.update as f32);
            g[2] = g[2].max(m.worker_ms as f32);
            g[3] = g[3].max(m.queue_max.unwrap_or_default() as f32);
            g[4] = g[4].max(m.wait_ms as f32);
            g[5] = g[5].max(m.input_to_ui.unwrap_or_default() as f32);
            if age >= 1000. {
                continue;
            }
            times.push(sample.frame);
            total += sample.frame;
            ticks += m.ticks;
            events += m.events;
            if let Some(ms) = m.input_to_ui {
                v.latency = Some(ms.max(v.latency.unwrap_or_default()))
            }
            if let Some(q) = m.queue_max {
                v.input_ms = Some(q.max(v.input_ms.unwrap_or_default()))
            }
            v.update_ms += sample.update;
            v.pacer_ms += m.wait_ms;
            v.sim_ms += m.worker_ms;
        }
        times.sort_unstable_by(f64::total_cmp);
        let count = times.len() as f64;
        v.p99_ms = times[(count * 0.99).ceil() as usize - 1];
        v.max_ms = *times.last().unwrap();
        v.frame_ms = total / count;
        v.fps = 1000. / v.frame_ms;
        v.update_ms /= count;
        v.sim_ms /= count;
        v.pacer_ms /= count;
        v.ticks = ticks as f64 * 1000. / total;
        v.events = events as f64 * 1000. / total;
        v.buffer_ms = s.metrics.buffer_ms;
        v.cache_mb = s.metrics.samples_bytes as f64 / 1048576.;
        v.native = s.metrics.native;
        self.view = v;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_rate_then_stall_and_expiry() {
        let mut m = Monitor::default();
        for i in 1..=200 {
            m.add(Sample {
                at: i as f64 * 10.,
                frame: 10.,
                ..Default::default()
            })
        }
        assert_eq!(m.view.fps, 100.);
        assert_eq!(m.view.p99_ms, 10.);
        assert!(m.view.input_ms.is_none());
        m.add(Sample {
            at: 2200.,
            frame: 200.,
            metrics: FrameMetrics {
                queue_max: Some(2.5),
                ..Default::default()
            },
            ..Default::default()
        });
        assert_eq!(m.view.max_ms, 200.);
        assert_eq!(m.view.input_ms, Some(2.5));
        m.add(Sample {
            at: 3300.,
            frame: 10.,
            ..Default::default()
        });
        assert_eq!(m.view.max_ms, 10.);
        assert!(m.view.history.iter().any(|c| c[0] == 200.));
        m.add(Sample {
            at: 8300.,
            frame: 10.,
            ..Default::default()
        });
        assert!(!m.view.history.iter().any(|c| c[0] == 200.));
    }
    #[test]
    fn shortcut_restores_saved_choice() {
        let mut m = Monitor::default();
        for preferred in [
            Performance::Off,
            Performance::Basic,
            Performance::Fps,
            Performance::Advanced,
        ] {
            m.toggle(preferred);
            assert_ne!(m.override_mode, Some(preferred));
            m.toggle(preferred);
            assert_eq!(m.override_mode, None)
        }
    }
}
