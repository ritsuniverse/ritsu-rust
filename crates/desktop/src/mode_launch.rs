//! Bridge shared Song Select to the existing native gameplay sessions.
use crate::{mode_index::Source, App, Audio, Screen};
use egui::{Context, Key};
use ritsu_contracts::profiles::Ruleset;
use ritsu_core::mania::{DS, KEY_MODS};
use rosu_map::section::general::GameMode;

pub(super) const CONVERSION_MODS: u32 = KEY_MODS | DS;

pub(super) fn mods(mode: Ruleset) -> &'static [(u32, &'static str)] {
    match mode {
        Ruleset::Taiko => crate::taiko::MODS,
        Ruleset::Catch => crate::catch::MODS,
        Ruleset::Mania => crate::mania_ui::MODS,
        Ruleset::Osu => &[],
    }
}

pub(super) fn toggle(mode: Ruleset, bits: u32, bit: u32) -> u32 {
    if !mods(mode).iter().any(|&(flag, _)| flag == bit) {
        return bits;
    }
    if mode == Ruleset::Mania {
        crate::mania_ui::toggle(bits, bit)
    } else {
        crate::native_hub::toggle(bits, bit)
    }
}

pub(super) fn speed_bits(mods: u32, rate: f64) -> u32 {
    use ritsu_contracts::mods::{DT, HT, NC};
    (mods & !(NC | HT))
        | if rate > 1. {
            DT
        } else if rate < 1. {
            HT
        } else {
            0
        }
}

pub(super) struct Request {
    pub source: Source,
    pub mods: u32,
    pub rate: f64,
    pub advanced: bool,
    pub local: Option<std::path::PathBuf>,
    /// The results of `local`, without watching it.
    pub results: bool,
}

impl App {
    pub(super) fn launch_mode(
        &mut self,
        mode: Ruleset,
        source: Source,
        mods: u32,
        advanced: bool,
        audio: &mut Audio,
    ) -> Result<(), String> {
        self.launch_request(
            mode,
            Request {
                source,
                mods,
                rate: if self.modes.mode == Some(mode) && self.mode_bits() == mods {
                    self.mode_rate()
                } else {
                    ritsu_contracts::mods::native_rate(mods)
                },
                advanced,
                local: None,
                results: false,
            },
            audio,
        )
    }

    pub(super) fn launch_request(
        &mut self,
        mode: Ruleset,
        request: Request,
        audio: &mut Audio,
    ) -> Result<(), String> {
        let source = &request.source;
        let mods = request.mods;
        ritsu_contracts::mods::validate_native_rate(mods, request.rate)?;
        if self.screen != Screen::Select
            || self.launch.is_some()
            || self.link.busy()
            || self.practice.is_some()
            || self.catch.is_some()
            || self.mania.is_some()
        {
            return Err("Song Select is busy".into());
        }
        let expected = match mode {
            Ruleset::Osu => return Err("Use standard play for osu!".into()),
            Ruleset::Taiko => {
                ritsu_core::taiko::validate_mods(mods)?;
                GameMode::Taiko
            }
            Ruleset::Catch => {
                ritsu_core::catch::validate_mods(mods)?;
                GameMode::Catch
            }
            Ruleset::Mania => {
                ritsu_core::mania::validate_mods(mods)?;
                if matches!(source, Source::Native(_)) && mods & CONVERSION_MODS != 0 {
                    return Err("Key mods and Dual Stages require a standard conversion".into());
                }
                GameMode::Mania
            }
        };
        match source {
            Source::Native(entry) if entry.mode != expected => {
                return Err("Wrong native mode".into())
            }
            Source::Convert(i) if *i >= self.lib.maps.len() => {
                return Err("Difficulty unavailable".into())
            }
            _ => {}
        }
        let request = Some(request);
        audio.stop();
        match mode {
            Ruleset::Taiko => self.practice = Some(crate::native_hub::Hub::prepare(self, request)),
            Ruleset::Catch => self.catch = Some(crate::native_hub::Hub::prepare(self, request)),
            Ruleset::Mania => self.prepare_mania(request),
            Ruleset::Osu => unreachable!(),
        }
        Ok(())
    }
}

/// Keep the advanced controls hidden even when asynchronous preparation fails.
pub(super) fn waiting(ctx: &Context, message: &str) -> bool {
    let mut back = ctx.input(|i| i.key_pressed(Key::Escape));
    egui::CentralPanel::default().show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.3);
            if message.is_empty() {
                ui.spinner();
                ui.label(ritsu_lang::tr("hub.loading"));
                ctx.request_repaint_after(std::time::Duration::from_millis(32));
            } else {
                ui.heading(ritsu_lang::tr("hub.failed"));
                ui.label(ritsu_lang::said(message));
            }
            back |= ui.button(ritsu_lang::tr("hub.select")).clicked();
        });
    });
    back
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picker_switches_exclusive_mods() {
        for mode in [Ruleset::Taiko, Ruleset::Catch, Ruleset::Mania] {
            for &(a, _) in mods(mode) {
                assert_eq!(toggle(mode, a, a), 0);
                for &(b, _) in mods(mode) {
                    let bits = toggle(mode, a, b);
                    match mode {
                        Ruleset::Taiko => ritsu_core::taiko::validate_mods(bits),
                        Ruleset::Catch => ritsu_core::catch::validate_mods(bits),
                        Ruleset::Mania => ritsu_core::mania::validate_mods(bits),
                        _ => unreachable!(),
                    }
                    .unwrap();
                }
            }
        }
        assert_eq!(toggle(Ruleset::Mania, 1 << 15 | DS, 1 << 16), 1 << 16 | DS);
        assert_eq!(toggle(Ruleset::Catch, 576, 256), 256);
    }
}
