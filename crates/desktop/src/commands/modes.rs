//! Commands for the projected library. Never interpret a projected row as a standard score.
use super::*;
use crate::{mode_index::Source, mode_launch};
use ritsu_client::finder::Icon;
use ritsu_contracts::profiles::{Play, Ruleset};
use ritsu_framework::ui::drawing;

pub(super) fn label(mode: Ruleset, bits: u32) -> String {
    let names = mode_launch::mods(mode)
        .iter()
        .filter(|&&(b, _)| {
            bits & b == b && !(b == 64 && bits & 512 != 0 || b == 32 && bits & 16384 != 0)
        })
        .map(|&(_, n)| n)
        .collect::<Vec<_>>();
    if names.is_empty() {
        "NM".into()
    } else {
        names.join(" ")
    }
}
pub(crate) fn codes(mode: Ruleset, bits: u32) -> Vec<String> {
    let label = label(mode, bits);
    let codes = label.split(' ').filter(|code| *code != "NM");
    codes.map(Into::into).collect()
}
fn info(name: impl Into<String>, note: impl Into<String>) -> (Row, Choice) {
    let row = Row {
        note: note.into(),
        icon: Icon::Drawing(drawing::CALCULATOR),
        ..Row::new("answer", name.into())
    };
    (row, Choice::Info)
}

pub(super) fn parse_mods(mode: Ruleset, input: &str) -> Result<u32, String> {
    let mut bits = 0;
    if input.eq_ignore_ascii_case("NM") {
        return Ok(0);
    }
    for token in input.split([' ', ',', '+']).filter(|s| !s.is_empty()) {
        let &(flag, _) = mode_launch::mods(mode)
            .iter()
            .find(|(_, n)| n.eq_ignore_ascii_case(token))
            .ok_or_else(|| format!("Unknown {mode:?} mod: {token}"))?;
        let next = mode_launch::toggle(mode, bits, flag);
        if next != (bits | flag) || bits & flag != 0 {
            return Err(format!("Conflicting mods: {input}"));
        }
        bits = next;
    }
    if bits == 0 {
        return Err("Choose mods or enter NM".into());
    }
    match mode {
        Ruleset::Taiko => ritsu_core::taiko::validate_mods(bits)?,
        Ruleset::Catch => ritsu_core::catch::validate_mods(bits)?,
        Ruleset::Mania => ritsu_core::mania::validate_mods(bits)?,
        Ruleset::Osu => return Err("Use standard presets".into()),
    }
    Ok(bits)
}
/// The same accuracy, without the misses.
pub(super) fn full_combo(mode: Ruleset, p: &Play, path: &std::path::Path) -> Result<f64, String> {
    let data = crate::native_maps::bytes(path).ok_or("Difficulty unavailable")?;
    if blake3::hash(&data).to_hex().as_str() != p.map {
        return Err("Difficulty changed".into());
    }
    let game = match mode {
        Ruleset::Taiko => crate::taiko_maps::MODE.game,
        Ruleset::Catch => crate::catch_maps::MODE.game,
        Ruleset::Mania => crate::mania_maps::MODE.game,
        _ => return Err("Use standard score details".into()),
    };
    let converted = rosu_map::from_bytes::<rosu_map::section::general::General>(&data)
        .map_err(|e| e.to_string())?
        .mode
        == rosu_map::section::general::GameMode::Osu;
    let (map, flags, _) = crate::mode_index::calculator(&data, game, p.mods, converted)
        .ok_or("Cannot rate difficulty")?;
    let rate = p
        .native_rate
        .unwrap_or_else(|| ritsu_contracts::mods::native_rate(p.mods));
    let attrs = rosu_pp::Difficulty::new()
        .mods(flags)
        .clock_rate(rate)
        .checked_calculate(&map)
        .map_err(|_| "Cannot rate difficulty")?;
    let max = attrs.max_combo();
    Ok(attrs
        .performance()
        .mods(flags)
        .clock_rate(rate)
        .lazer(true)
        .accuracy(p.accuracy)
        .misses(0)
        .combo(max)
        .calculate()
        .pp())
}
impl App {
    pub(super) fn mode_mod_command(
        &mut self,
        mode: Ruleset,
        args: &str,
    ) -> Result<Option<Report>, String> {
        let bits = parse_mods(mode, args)?;
        self.set_mode_bits(bits);
        self.ui.note(format!("{mode:?} · {}", label(mode, bits)));
        Ok(None)
    }
    /// Each mod to turn on or off, or the combination that is typed.
    pub(super) fn combination_rows(&self, mode: Ruleset, text: &str) -> Result<Report, String> {
        let now = self.mode_bits();
        let line = |name: String, bits: u32| Row {
            icon: Icon::Drawing(drawing::MODS),
            chips: codes(mode, bits),
            ..Row::new("mods", name)
        };
        let mut report = Report {
            title: format!("{mode:?} · {} · {:.2}×", label(mode, now), self.mode_rate()),
            ..Default::default()
        };
        if !text.is_empty() {
            let bits = parse_mods(mode, text)?;
            let row = line(tr("command.use_mods").into(), bits);
            report.rows = vec![(row, Choice::Run("mods", text.into()))];
            return Ok(report);
        }
        if now != 0 {
            let row = line(tr("find.remove_mods").into(), 0);
            report.rows.push((row, Choice::Run("mods", "NM".into())));
        }
        for &(bit, name) in mode_launch::mods(mode) {
            let row = Row {
                keep: true,
                ..line(name.into(), mode_launch::toggle(mode, now, bit))
            };
            report.rows.push((row, Choice::Toggle(bit)));
        }
        Ok(report)
    }
    pub(super) fn mode_analysis(&self, name: &str, args: &str) -> Result<Report, String> {
        let mode = self.modes.mode.ok_or("Choose a mode")?;
        let lib = self.browser_library();
        let i = self.browser_selected();
        let m = lib.maps.get(i).ok_or("Select a difficulty first")?;
        let d = m.difficulty.ok_or("No difficulty available")?;
        let bits = self.mode_bits();
        let mut r = Report {
            title: format!(
                "{mode:?} · {} · {} [{}]",
                label(mode, bits),
                m.title,
                m.version
            ),
            ..Default::default()
        };
        if name == "map" {
            let pp = d.max_pp.map_or("—".into(), |v| format!("{v:.2} pp"));
            let keys = m
                .catalogue
                .keys
                .map_or(String::new(), |n| format!(" · {n}K"));
            let kind = if m.catalogue.converted {
                "Converted"
            } else {
                "Native"
            };
            let speed = format!("{:.2} BPM · {:.2}×", d.bpm, d.clock_rate);
            let objects = format!("OD {:.1} · HP {:.1} · {} objects", d.od, d.hp, m.count);
            r.rows = vec![
                info(
                    format!("★ {:.2} · {pp}", d.stars),
                    format!("{}×{keys}", d.max_combo),
                ),
                info(objects, speed),
                info(&m.artist[..], kind),
            ];
            return Ok(r);
        }
        let (bytes, converted) = match self.modes.source().ok_or("Refresh the library")? {
            Source::Native(entry) => (entry.read()?, false),
            Source::Convert(row) => (
                crate::native_maps::bytes(&self.lib.source(*row)?)
                    .ok_or("Cannot read difficulty")?,
                true,
            ),
        };
        if lib.ids.get(i) != Some(&blake3::hash(&bytes).to_hex().to_string()) {
            return Err("Difficulty changed. Refresh the list.".into());
        }
        let game = match mode {
            Ruleset::Taiko => crate::taiko_maps::MODE.game,
            Ruleset::Catch => crate::catch_maps::MODE.game,
            Ruleset::Mania => crate::mania_maps::MODE.game,
            Ruleset::Osu => return Err("Choose a native mode".into()),
        };
        let (map, flags, _) = crate::mode_index::calculator(&bytes, game, bits, converted)
            .ok_or("Unsupported difficulty")?;
        let calc = rosu_pp::Difficulty::new()
            .mods(flags)
            .clock_rate(self.mode_rate());
        if name == "strains" {
            use rosu_pp::any::Strains;
            let lines = match calc
                .checked_strains(&map)
                .map_err(|_| "Cannot calculate strains")?
            {
                Strains::Taiko(s) => vec![
                    ("Colour", s.color),
                    ("Reading", s.reading),
                    ("Rhythm", s.rhythm),
                    ("Stamina", s.stamina),
                ],
                Strains::Catch(s) => vec![("Movement", s.movement)],
                Strains::Mania(s) => vec![("Strain", s.strains)],
                _ => return Err("Mode changed".into()),
            };
            let lines = lines.into_iter().map(|(name, line)| (name.into(), line));
            r.graph = Some(Graph {
                lines: lines.collect(),
                step: reports::STRAIN,
            });
        } else {
            let attrs = calc
                .checked_calculate(&map)
                .map_err(|_| "Cannot calculate difficulty")?;
            let mut values = args.split_whitespace();
            let acc = values
                .next()
                .map(|s| s.trim_end_matches('%').replace(',', ".").parse::<f64>())
                .transpose()
                .map_err(|_| "Enter accuracy and optional miss count")?;
            let misses = values
                .next()
                .unwrap_or("0")
                .parse::<u32>()
                .map_err(|_| "Enter a whole miss count")?;
            let combo = values
                .next()
                .map(|s| s.trim_end_matches('x').parse::<u32>())
                .transpose()
                .map_err(|_| "Enter a whole combo")?;
            if combo.is_some() && mode == Ruleset::Mania {
                return Err("Combo does not affect Mania PP".into());
            }
            if values.next().is_some()
                || combo.is_some_and(|v| v > d.max_combo || v == 0)
                || acc.is_some_and(|x| !(0.0..=100.0).contains(&x))
                || misses as usize > m.count
            {
                return Err("Usage: /simulate [0–100] [misses] [combo]".into());
            }
            let targets = acc.map_or_else(|| vec![95., 97., 98., 99., 100.], |v| vec![v]);
            for a in targets {
                let mut model = attrs
                    .clone()
                    .performance()
                    .mods(flags)
                    .lazer(true)
                    .accuracy(a)
                    .misses(misses)
                    .clock_rate(self.mode_rate());
                if let Some(v) = combo {
                    model = model.combo(v);
                }
                let state = model.generate_state();
                let pp = model.calculate().pp();
                let details = match mode {
                    Ruleset::Taiko => format!(
                        "{}× · GREAT {} · OK {} · MISS {}",
                        state.max_combo, state.n300, state.n100, state.misses
                    ),
                    Ruleset::Catch => format!(
                        "{}× · Fruits {} · Droplets {} · Tiny {} · Tiny misses {} · Misses {}",
                        state.max_combo,
                        state.n300,
                        state.n100,
                        state.n50,
                        state.n_katu,
                        state.misses
                    ),
                    Ruleset::Mania => format!(
                        "MAX {} · 300 {} · 200 {} · 100 {} · 50 {} · MISS {}",
                        state.n_geki, state.n300, state.n_katu, state.n100, state.n50, state.misses
                    ),
                    Ruleset::Osu => unreachable!(),
                };
                let (mut row, choice) = info(format!("≈ {pp:.2} pp"), details);
                row.value = format!("{a:.2}%");
                r.rows.push((row, choice));
            }
        }
        Ok(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mods_round_trip_and_conflicts_do_not_silently_change_the_request() {
        for mode in [Ruleset::Taiko, Ruleset::Catch, Ruleset::Mania] {
            for &(bit, _) in mode_launch::mods(mode) {
                assert_eq!(parse_mods(mode, &label(mode, bit)).unwrap(), bit);
            }
            assert!(parse_mods(mode, "HT DT").is_err());
            assert!(parse_mods(mode, "DT NC").is_err());
            assert!(parse_mods(mode, "NM HD").is_err());
            assert_eq!(parse_mods(mode, "hd+dt").unwrap(), 72);
        }
        assert!(parse_mods(Ruleset::Mania, "4K 7K").is_err());
        assert!(parse_mods(Ruleset::Catch, "4K").is_err());
    }
}
