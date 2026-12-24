//! Commands for the projected library. Never interpret a projected row as a standard score.
use super::*;
use crate::{mode_index::Source, mode_launch};
use ritsu_contracts::profiles::{Play, Ruleset};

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
pub(super) fn score_line(mode: Ruleset, p: &Play) -> String {
    let pp = p.pp.map_or("—".into(), |v| format!("{v:.1} pp"));
    format!(
        "{} · {:.2}× · {:.2}% · {} · {pp}",
        label(mode, p.mods),
        p.native_rate
            .unwrap_or_else(|| ritsu_contracts::mods::native_rate(p.mods)),
        p.accuracy,
        p.score
    )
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
impl App {
    pub(super) fn mode_mod_command(
        &mut self,
        mode: Ruleset,
        args: &str,
    ) -> Result<Option<Report>, String> {
        if args.is_empty() {
            let mut r = Report {
                title: format!(
                    "{mode:?} · {:.2}× · {} · Choose a combination",
                    self.mode_rate(),
                    label(mode, self.mode_bits())
                ),
                ..Default::default()
            };
            r.rows
                .push(("Reset · NM".into(), Choice::Run("mods", "NM".into())));
            for &(bit, n) in mode_launch::mods(mode) {
                let combo = label(mode, mode_launch::toggle(mode, self.mode_bits(), bit));
                r.rows.push((format!("{n} → {combo}"), Choice::Toggle(bit)));
            }
            return Ok(Some(r));
        }
        let bits = parse_mods(mode, args)?;
        self.set_mode_bits(bits);
        self.ui.notify(format!("{mode:?} · {}", label(mode, bits)));
        Ok(None)
    }
    pub(super) fn native_fc(&self, p: &Play, path: &std::path::Path) -> Result<Report, String> {
        let mode = self.modes.mode.ok_or("Mode changed")?;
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
        let pp = attrs
            .performance()
            .mods(flags)
            .clock_rate(rate)
            .lazer(true)
            .accuracy(p.accuracy)
            .misses(0)
            .combo(max)
            .calculate()
            .pp();
        Ok(Report {
            title: format!("{} · {mode:?} · {:.2}×", p.title, rate),
            rows: vec![
                (score_line(mode, p), Choice::Info),
                (
                    format!("Estimated FC · target {:.2}% · {pp:.2} pp", p.accuracy),
                    Choice::Info,
                ),
            ],
            ..Default::default()
        })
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
        if matches!(name, "attributes" | "map") {
            let pp = d.max_pp.map_or("—".into(), |v| format!("{v:.2} pp"));
            let keys = m
                .catalogue
                .keys
                .map_or(String::new(), |n| format!(" · {n}K"));
            r.rows.push((
                format!(
                    "{} · {}{keys}",
                    m.artist,
                    if m.catalogue.converted {
                        "Converted"
                    } else {
                        "Native"
                    }
                ),
                Choice::Info,
            ));
            r.rows.push((
                format!(
                    "{:.2} ★ · {pp} · {}× · {:.2} BPM · {:.2}×",
                    d.stars, d.max_combo, d.bpm, d.clock_rate
                ),
                Choice::Info,
            ));
            r.rows.push((
                format!("{} objects · OD {:.1} · HP {:.1}", m.count, d.od, d.hp),
                Choice::Info,
            ));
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
            (r.labels, r.graph) = match calc
                .checked_strains(&map)
                .map_err(|_| "Cannot calculate strains")?
            {
                Strains::Taiko(s) => (
                    vec!["Colour", "Reading", "Rhythm", "Stamina"],
                    vec![s.color, s.reading, s.rhythm, s.stamina],
                ),
                Strains::Catch(s) => (vec!["Movement"], vec![s.movement]),
                Strains::Mania(s) => (vec!["Strain"], vec![s.strains]),
                _ => return Err("Mode changed".into()),
            };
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
                r.rows.push((
                    format!("Target {a:.2}% · {misses} miss · ≈ {pp:.2} pp\n{details}"),
                    Choice::Info,
                ));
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
