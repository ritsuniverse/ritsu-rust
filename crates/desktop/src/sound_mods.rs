//! Muted / MetronomeBeat adapted from osu! (ppy Pty Ltd, MIT).
//! Tempo scale follows Modosu (Azuuryy) / MOsu (p-720), GPL-3.0.
use super::{App, Audio, Screen};

#[derive(Default)]
pub(super) struct Mix {
    last: Option<f64>,
    fade: Option<Fade>,
}

struct Fade {
    start: f64,
    from: f32,
    to: f32,
}

impl Fade {
    fn value(&self, now: f64) -> f32 {
        let remaining = (1. - (now - self.start) / 500.).clamp(0., 1.) as f32;
        self.to + (self.from - self.to) * remaining.powi(5)
    }
}

fn attenuation(combo: u32, limit: f64, inverse: bool) -> f32 {
    let fraction = if limit <= 0. && !inverse {
        1.
    } else {
        (f64::from(combo) / limit.max(1.)).min(1.) as f32
    };
    if inverse {
        1. - fraction
    } else {
        fraction
    }
}

// Scale is in quarter-beat units. The MVP timing table assumes four beats
// per bar. Only emit the most recent crossing, never a burst after a seek.
fn tick(beats: &[(f64, f64)], first: f64, last: f64, now: f64, scale: f64) -> Option<bool> {
    let index = beats
        .partition_point(|&(ms, _)| ms <= now)
        .saturating_sub(1);
    let &(origin, length) = beats.get(index)?;
    if now < first - 4. * length || length <= 0. || !length.is_finite() {
        return None;
    }
    let period = length * 4. / scale;
    let n = ((now - origin) / period).floor();
    let at = origin + n * period;
    (last < at && now - at <= 80.).then_some((n as i64).rem_euclid(scale as i64) == 0)
}

impl App {
    pub(super) fn mix_mods(&mut self, audio: &mut Audio) {
        let mix = &mut self.sound_mods;
        let music = self.settings.music;
        let effects = self.settings.effects;
        let Some(chart) = self.chart.as_ref().filter(|chart| {
            matches!(self.screen, Screen::Playing | Screen::Paused)
                && (chart.config.active("MU")
                    || chart.config.active("ME")
                    || chart.config.active("TP"))
        }) else {
            if mix.fade.take().is_some() {
                audio.set_volumes(music, effects);
            }
            mix.last = None;
            return;
        };
        let config = &chart.config;
        let now = self.loader.display.unwrap_or(self.game.input.ms);
        let last = mix.last.replace(now);
        let muted = config.active("MU");
        let dim = if muted {
            let target = attenuation(
                self.game.stats.combo,
                config.value("MU", "mute_combo_count"),
                config.value("MU", "inverse_muting") != 0.,
            );
            if last.is_none_or(|t| now < t || now - t > 500.) {
                mix.fade = None;
            }
            let fade = mix.fade.get_or_insert(Fade {
                start: now,
                from: target,
                to: target,
            });
            let current = fade.value(now);
            if fade.to != target {
                *fade = Fade {
                    start: now,
                    from: current,
                    to: target,
                };
            }
            current
        } else {
            if mix.fade.take().is_some() {
                audio.set_volumes(music, effects);
            }
            0.
        };
        let explicit = config.active("ME");
        let volume = if explicit || (config.active("TP") && config.value("TP", "metronome") != 0.) {
            1.
        } else if config.value("MU", "enable_metronome") != 0. {
            dim
        } else {
            0.
        };
        if volume > 0.
            && self.screen == Screen::Playing
            && !self.loader.armed
            && self.failure.is_none()
        {
            let scale = if explicit {
                config.value("ME", "tempo_scale").round().clamp(1., 16.)
            } else {
                4.
            };
            let first = chart.objects.first().map_or(0., |o| o.start);
            if let Some(accent) = tick(&chart.beats, first, last.unwrap_or(now - 1.), now, scale) {
                // Capture unattenuated effects gain just for the metronome.
                if muted {
                    audio.set_volumes(music * (1. - dim), effects);
                }
                audio.hit_skin(usize::from(accent), 0.65 * volume);
            }
        }
        if muted {
            let gain = 1. - dim;
            let hits = if config.value("MU", "affects_hit_sounds") != 0. {
                gain
            } else {
                1.
            };
            audio.set_volumes(music * gain, effects * hits);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mute_threshold_and_inverse_are_bounded() {
        assert_eq!(attenuation(0, 0., false), 1.);
        assert_eq!(attenuation(0, 0., true), 1.);
        assert_eq!(attenuation(25, 100., false), 0.25);
        assert_eq!(attenuation(25, 100., true), 0.75);
        assert_eq!(attenuation(120, 100., true), 0.);
        let fade = Fade {
            start: 100.,
            from: 0.,
            to: 1.,
        };
        assert_eq!(fade.value(100.), 0.);
        assert_eq!(fade.value(350.), 0.96875);
        assert_eq!(fade.value(600.), 1.);
    }

    #[test]
    fn ticks_follow_tempo_and_do_not_repeat_on_pause_or_rewind() {
        let timings = [(0., 500.), (2300., 400.)];
        let beat = |a, b, s| tick(&timings, 2200., a, b, s);
        assert_eq!(beat(-1., 0., 4.), None);
        assert_eq!(beat(245., 255., 8.), Some(false));
        assert_eq!(beat(245., 255., 4.), None);
        assert_eq!(beat(1995., 2010., 8.), Some(true));
        assert_eq!(beat(2290., 2305., 4.), Some(true));
        assert_eq!(beat(2690., 2700., 4.), Some(false));
        assert_eq!(beat(2700., 2700., 4.), None);
        assert_eq!(beat(2700., 2300., 4.), None);
        assert_eq!(beat(1000., 2690., 4.), None);
    }
}
