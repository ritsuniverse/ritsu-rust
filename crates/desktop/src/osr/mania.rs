//! Legacy mania stores held columns in MouseX (ManiaReplayFrame, ppy, MIT).
//! External statistics are never turned into a local score.
use super::{
    block, err, string, validate_identity, Reader, LAZER_VERSION, MAX_FILE, MAX_FRAMES, MAX_TEXT,
    MAX_TICKS, UNIX_EPOCH_TICKS,
};
use super::{json, native, PlayConfig};
use crate::mania_scores::{Score, Strike};
use ritsu_core::mania::validate_mods;
use std::fmt::Write;

fn lazer_mods(text: &str) -> Result<PlayConfig, String> {
    native::decode(text, crate::mania_ui::MODS)
}
pub(crate) fn decode(raw: &[u8]) -> Result<(PlayConfig, Vec<Strike>), String> {
    if raw.len() > MAX_FILE {
        return Err("Replay too large".into());
    }
    let mut r = Reader(raw);
    if r.bytes()? != [3] {
        return Err("Expected an osu!mania replay".into());
    }
    let version = r.number()?;
    if version == 0 || version > LAZER_VERSION {
        return Err("Unsupported replay version".into());
    }
    validate_identity(r.string(32)?, r.string(1024)?)?;
    r.string(1024)?;
    r.take(6 * 2 + 4 + 2 + 1)?; // Counts, score, combo and full combo flag.
    let bits = r.number()?;
    r.string(4 << 20)?;
    if u64::from_le_bytes(r.bytes()?) > MAX_TICKS {
        return Err("Invalid replay timestamp".into());
    }
    let text = r.block(MAX_TEXT)?;
    if version >= 20140721 {
        r.take(8)?;
    } else if version >= 20121008 {
        r.take(4)?;
    }
    let config = if version >= 30000001 {
        lazer_mods(&r.block(256 << 10)?)?
    } else {
        PlayConfig::standard(bits)
    };
    validate_mods(config.mods)?;
    if !r.0.is_empty() {
        return Err("Unexpected replay data".into());
    }
    Ok((config, parse(&text)?))
}
fn parse(text: &str) -> Result<Vec<Strike>, String> {
    let mut events = vec![];
    let mut ms = 0.;
    let mut ended = false;
    let mut previous = 0;
    let mut last = None;
    for (i, row) in text.trim_end_matches(',').split(',').enumerate() {
        let mut fields = row.split('|');
        let mut field = || fields.next().ok_or("Incomplete Mania frame");
        let delta = field()?;
        let x = field()?.parse::<f64>().map_err(err)?;
        let y = field()?.parse::<f64>().map_err(err)?;
        field()?.parse::<i64>().map_err(err)?;
        if ended || fields.next().is_some() || !y.is_finite() || !x.is_finite() {
            return Err("Invalid Mania frame".into());
        }
        if delta == "-12345" {
            ended = true;
            continue;
        }
        ms += delta.parse::<f64>().map_err(err)?.round_ties_even();
        if i >= MAX_FRAMES || !(-86_400_000.0..=86_400_000.0).contains(&ms) {
            return Err("Invalid Mania replay time or length".into());
        }
        if i < 2 && [x, y] == [256., -500.] {
            continue;
        }
        if last.is_some_and(|t| ms < t) {
            continue;
        }
        last = Some(ms);
        if x != f64::from(x as u32) {
            return Err("Invalid Mania key mask".into());
        }
        let mask = x as u32;
        if mask != previous {
            events.push(Strike(ms, mask));
            previous = mask;
        }
    }
    if last.is_none_or(|t| ms < t) {
        return Err("No valid Mania timeline".into());
    }
    Ok(events)
}
pub(crate) fn encode(s: &Score, events: &[Strike]) -> Result<Vec<u8>, String> {
    let ticks = s
        .time
        .checked_mul(10_000_000)
        .and_then(|n| n.checked_add(UNIX_EPOCH_TICKS))
        .filter(|n| *n <= MAX_TICKS)
        .ok_or("Invalid replay date")?;
    let mut out = vec![3];
    let config = native::config(s.mods, s.clock_rate())?;
    let extended = !config.parameters.is_empty();
    out.extend(if extended { LAZER_VERSION } else { 20250101u32 }.to_le_bytes());
    string(&mut out, &s.md5);
    string(&mut out, "Local");
    string(
        &mut out,
        &format!(
            "{:x}",
            md5::compute(format!("ritsu-{}-Local-{ticks}", s.md5))
        ),
    );
    for n in [s.great, s.ok, s.meh, s.perfect, s.good, s.miss] {
        out.extend(u16::try_from(n).map_err(err)?.to_le_bytes());
    }
    out.extend(i32::try_from(s.score).map_err(err)?.to_le_bytes());
    out.extend(u16::try_from(s.combo).map_err(err)?.to_le_bytes());
    out.push(u8::from(!s.failed && s.miss == 0));
    out.extend(s.mods.to_le_bytes());
    string(&mut out, "");
    out.extend(ticks.to_le_bytes());
    let mut text = String::new();
    let mut previous = 0;
    if events.is_empty() {
        text.push_str("0|0|0|0,");
    }
    for &Strike(ms, mask) in events {
        let t = ms.round_ties_even() as i32;
        let delta = t - previous;
        // A literal -12345 is reserved for the seed trailer.
        if delta == -12345 {
            text.push_str("-12345.0");
        } else {
            write!(text, "{delta}").unwrap();
        }
        write!(text, "|{mask}|0|0,").unwrap();
        previous = t;
    }
    text.push_str("-12345|0|0|0,");
    block(&mut out, &text)?;
    out.extend(0u64.to_le_bytes());
    if extended {
        native::append(
            &mut out,
            &config,
            crate::mania_ui::MODS,
            json!({"perfect":s.perfect,"great":s.great,"good":s.good,"ok":s.ok,"meh":s.meh,"miss":s.miss}),
            json!({"perfect":s.perfect+s.great+s.good+s.ok+s.meh+s.miss}),
        )?;
    }
    if out.len() > MAX_FILE {
        return Err("Replay too large".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mania_legacy_frames_take_columns_from_x() {
        let frames =
            parse("25|256|-500|0,-25|256|-500|0,100|9|0|31,0|1|0|0,200|0|0|4,-12345|0|0|42,")
                .unwrap();
        assert_eq!(frames, [Strike(100., 9), Strike(100., 1), Strike(300., 0)]);
        for invalid in [
            "0|-1|0|0,",
            "0|1.5|0|0,",
            "NaN|0|0|0,",
            "0|0|0|0,-12345|0|0|42,1|0|0|0,",
        ] {
            assert!(parse(invalid).is_err());
        }
    }
    #[test]
    fn mania_lazer_key_mods_settings_and_unknowns() {
        assert_eq!(
            lazer_mods(
                r#"{"mods":[{"acronym":"4K"},{"acronym":"MR","settings":{}},{"acronym":"NC"}]}"#
            )
            .unwrap()
            .mods,
            (1 << 15) | (1 << 30) | 576
        );
        assert_eq!(
            lazer_mods(r#"{"mods":[{"acronym":"DT","settings":{"speed_change":1.2}}]}"#)
                .unwrap()
                .rate(),
            1.2
        );
        for invalid in [
            r#"{"mods":[{"acronym":"HT","settings":{"speed_change":1.2}}]}"#,
            r#"{"mods":[{"acronym":"DT","settings":{"speed_change":1.2,"other":true}}]}"#,
            r#"{"mods":[{"acronym":"DT","settings":{"speed_change":2.1}}]}"#,
            r#"{"mods":[{"acronym":"HD","settings":{"speed_change":1.25}}]}"#,
            r#"{"mods":[{"acronym":"NC"},{"acronym":"DT"}]}"#,
        ] {
            assert!(lazer_mods(invalid).is_err());
        }
        assert!(lazer_mods(r#"{"mods":[{"acronym":"XX"}]}"#).is_err());
    }
}
