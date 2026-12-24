//! Standard, Taiko and Catch replay transfer. Based on LegacyScoreEncoder/Decoder and
//! LegacyReplaySoloScoreInfo, copyright (c) ppy Pty Ltd, MIT licence.
//! Header statistics are supplied by the file and must never establish a local score.
pub(super) mod mania;
pub(super) mod native;
use super::replay_codec;
use ritsu_contracts::{
    presets::{self, Preset},
    profiles::PlayConfig,
    Stats,
};
use ritsu_core::Frame;
use serde_json::{json, Value};
use std::{fmt::Write as _, fs::File, io::Read, path::Path};

const MAX_FILE: usize = 32 << 20;
const MAX_TEXT: usize = 64 << 20;
const MAX_FRAMES: usize = 2_000_000;
const UNIX_EPOCH_TICKS: u64 = 621355968000000000;
const MAX_TICKS: u64 = 3155378975999999999;
const LAZER_VERSION: u32 = 30000019;

pub struct Replay {
    pub md5: String,
    pub player: String,
    pub unix_seconds: u64,
    pub config: PlayConfig,
    pub stats: Stats,
    pub frames: Vec<Frame>,
}

pub fn map_md5(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(err)?;
    let mut hash = md5::Context::new();
    if std::io::copy(&mut file.take(MAX_TEXT as u64 + 1), &mut hash).map_err(err)? > MAX_TEXT as u64
    {
        return Err("Beatmap too large".into());
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn err(e: impl std::fmt::Display) -> String {
    format!("Replay: {e}")
}

pub fn read_raw(path: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = vec![];
    File::open(path)
        .map_err(err)?
        .take(MAX_FILE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(err)?;
    if bytes.len() > MAX_FILE {
        return Err("Replay too large".into());
    }
    Ok(bytes)
}
pub fn unpack(bytes: &[u8]) -> Result<Vec<u8>, String> {
    super::replay_codec::unpack(bytes).map_err(|e| format!("Invalid ORR: {e:?}"))
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (data, rest) = self.0.split_at_checked(n).ok_or("Truncated replay")?;
        self.0 = rest;
        Ok(data)
    }

    fn bytes<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let mut b = [0; N];
        b.copy_from_slice(self.take(N)?);
        Ok(b)
    }
    fn word(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.bytes()?))
    }
    fn number(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.bytes()?))
    }

    fn string(&mut self, max: usize) -> Result<&'a str, String> {
        match self.bytes()? {
            [0] => return Ok(""),
            [11] => (),
            _ => return Err("Invalid replay string".into()),
        }
        let mut len = 0;
        for shift in (0..28).step_by(7) {
            let [byte] = self.bytes()?;
            len |= usize::from(byte & 127) << shift;
            if byte < 128 && len <= max {
                return std::str::from_utf8(self.take(len)?).map_err(err);
            }
            if byte < 128 {
                break;
            }
        }
        Err("Invalid replay string length".into())
    }

    fn block(&mut self, max: usize) -> Result<String, String> {
        let n = self.number()? as usize;
        let mut compressed = Reader(self.take(n)?);
        let source = compressed.0;
        compressed.take(5)?;
        let size = u64::from_le_bytes(compressed.bytes()?);
        if size != u64::MAX && size > max as u64 {
            return Err("Replay block too large".into());
        }
        let decoded = replay_codec::decode_frames(source)
            .map_err(|e| format!("Invalid LZMA replay block: {e:?}"))?;
        let out = String::from_utf8(decoded).map_err(err)?;
        if out.len() > max || (size != u64::MAX && out.len() as u64 != size) {
            return Err("Invalid replay block size".into());
        }
        Ok(out)
    }
}

fn validate_identity(md5: &str, player: &str) -> Result<(), String> {
    if md5.len() != 32 || !md5.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Missing or invalid beatmap MD5".into());
    }
    if player.len() > 1024 || player.chars().any(char::is_control) {
        return Err("Invalid replay player".into());
    }
    Ok(())
}

pub(super) const OTHER_MODE: &str = "Only osu!standard replays are supported";
pub fn decode_orr(blob: &[u8]) -> Result<Replay, String> {
    if blob.len() > MAX_FILE {
        return Err("Replay too large".into());
    }
    match replay_codec::decode(blob).map_err(|e| format!("Invalid ORR: {e:?}"))? {
        replay_codec::Decoded::Raw(data) => decode(data),
        replay_codec::Decoded::Parts { header, text, tail } => {
            if header.len() + tail.len() > MAX_FILE || text.len() > MAX_TEXT {
                return Err("Replay too large".into());
            }
            decode_parts(
                &header,
                Some((std::str::from_utf8(&text).map_err(err)?, &tail)),
            )
        }
    }
}

pub fn decode(data: &[u8]) -> Result<Replay, String> {
    let replay = decode_parts(data, None)?;
    if replay_codec::beatmap_md5(data).map_err(|e| format!("Invalid beatmap hash: {e:?}"))?
        != replay.md5
    {
        return Err("Beatmap identity mismatch".into());
    }
    Ok(replay)
}

// The same identity, mods, score and frame checks apply to both containers.
fn decode_parts<'a>(data: &'a [u8], parts: Option<(&str, &'a [u8])>) -> Result<Replay, String> {
    decode_mode(data, parts, Mode::Standard)
}

pub(super) fn decode_taiko(data: &[u8]) -> Result<Replay, String> {
    decode_mode(data, None, Mode::Taiko)
}

pub(super) fn decode_catch(data: &[u8]) -> Result<Replay, String> {
    decode_mode(data, None, Mode::Catch)
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Standard = 0,
    Taiko = 1,
    Catch = 2,
}

fn decode_mode<'a>(
    data: &'a [u8],
    parts: Option<(&str, &'a [u8])>,
    mode: Mode,
) -> Result<Replay, String> {
    if data.len() > MAX_FILE {
        return Err("Replay too large".into());
    }
    let mut r = Reader(data);
    if r.bytes()? != [mode as u8] {
        return Err(match mode {
            Mode::Standard => OTHER_MODE,
            Mode::Taiko => "Expected an osu!taiko replay",
            Mode::Catch => "Expected an osu!catch replay",
        }
        .into());
    }
    let version = r.number()?;
    if version == 0 || version > LAZER_VERSION {
        return Err("Unsupported replay version".into());
    }
    let md5 = r.string(32)?.to_ascii_lowercase();
    let player = r.string(1024)?.to_owned();
    validate_identity(&md5, &player)?;
    r.string(1024)?; // Replay checksum.
    let mut stats = Stats {
        n300: r.word()?.into(),
        n100: r.word()?.into(),
        n50: r.word()?.into(),
        ..Default::default()
    };
    r.word()?; // Geki.
    let katu = r.word()?;
    if mode == Mode::Catch {
        stats.tick_misses = katu.into();
    }
    stats.misses = r.word()?.into();
    stats.score = r.number()?.into();
    stats.max_combo = r.word()?.into();
    r.take(1)?;
    let bits = r.number()?;
    r.string(4 << 20)?; // HP graph.
    let ticks = u64::from_le_bytes(r.bytes()?);
    if ticks > MAX_TICKS {
        return Err("Invalid replay timestamp".into());
    }
    let unix_seconds = ticks.saturating_sub(UNIX_EPOCH_TICKS) / 10_000_000;
    let frames = if let Some((text, tail)) = parts {
        if !r.0.is_empty() {
            return Err("Unexpected ORR header data".into());
        }
        r = Reader(tail);
        parse_mode_frames(text, mode)?
    } else {
        parse_mode_frames(&r.block(MAX_TEXT)?, mode)?
    };
    if version >= 20140721 {
        r.take(8)?;
    } else if version >= 20121008 {
        r.take(4)?;
    }
    let config = if mode != Mode::Standard {
        let table = if mode == Mode::Taiko {
            super::taiko::MODS
        } else {
            super::catch::MODS
        };
        let config = if version >= 30000001 {
            native::decode(&r.block(256 << 10)?, table)?
        } else {
            PlayConfig::standard(bits)
        };
        if mode == Mode::Catch {
            ritsu_core::catch::validate_mods(config.mods)?;
        } else {
            super::taiko_engine::validate_mods(config.mods)?;
        }
        config
    } else if version >= 30000001 {
        let info: Value = serde_json::from_str(&r.block(256 << 10)?).map_err(err)?;
        // Reuse the preset converter for APIMod settings and seeds.
        let row = json!([{"Name":"Replay","ModsJson":info["mods"].to_string()}]);
        let (mut presets, _) = presets::import_json(row.to_string().as_bytes(), &[])?;
        let config = presets
            .pop()
            .ok_or("Invalid or unsupported lazer mods")?
            .config;
        let s = &info["statistics"];
        let count = |key: &str| -> Result<u32, String> {
            match s.get(key) {
                None => Ok(0),
                Some(v) => v
                    .as_u64()
                    .and_then(|n| n.try_into().ok())
                    .ok_or_else(|| "Invalid replay statistics".into()),
            }
        };
        stats.tick_hits = count("large_tick_hit")?;
        stats.tick_misses = count("large_tick_miss")?;
        stats.tail_hits = count("slider_tail_hit")?;

        config
    } else {
        let mut config = PlayConfig::standard(bits);
        if version < 30000000 {
            config.toggle("CL");
        }
        config.validate()?;
        config
    };
    if !r.0.is_empty() {
        return Err("Unexpected replay data".into());
    }
    Ok(Replay {
        md5,
        player,
        unix_seconds,
        config,
        stats,
        frames,
    })
}

#[cfg(test)]
fn parse_frames(text: &str) -> Result<Vec<Frame>, String> {
    parse_mode_frames(text, Mode::Standard)
}
fn parse_mode_frames(text: &str, mode: Mode) -> Result<Vec<Frame>, String> {
    let mut frames = vec![];
    let mut ms = 0.;
    let mut ended = false;
    for (index, row) in text.trim_end_matches(',').split(',').enumerate() {
        let mut fields = row.split('|');
        let mut field = || fields.next().ok_or("Incomplete replay frame");
        let delta = field()?;
        let x = field()?.parse::<f32>().map_err(err)?;
        let y = field()?.parse::<f32>().map_err(err)?;
        let state = field()?.parse::<i64>().map_err(err)?;
        if ended || fields.next().is_some() || !valid_pos([x, y]) {
            return Err("Invalid replay frame".into());
        }
        if delta == "-12345" {
            ended = true;
            continue;
        }
        let diff = delta.parse::<f64>().map_err(err)?.round_ties_even();
        ms += diff;
        if !(-86_400_000.0..=86_400_000.0).contains(&ms)
            || !(0..=31).contains(&state)
            || index >= MAX_FRAMES
        {
            return Err("Invalid replay time, input or length".into());
        }
        // Stable starts with two skip-boundary sentinels. Keep their time deltas.
        if (index < 2 && [x, y] == [256., -500.]) || ms < 0. {
            continue;
        }
        if frames.last().is_some_and(|f: &Frame| f.ms > ms) {
            // Like LegacyScoreDecoder, skip stale samples only for playback.
            // Keep the source clock so the next valid sample is not shifted.
            continue;
        }
        let state = state as u8;
        // Keyboard actions also set the corresponding mouse bit in stable.
        let keyboard = (state >> 2) & 3;
        let mouse = (state & 3) & !keyboard;
        frames.push(Frame {
            ms,
            pos: [x, y],
            keys: if mode == Mode::Catch {
                u8::from(state == 1)
            } else if mode == Mode::Taiko {
                state & 15
            } else {
                keyboard | (mouse << 2)
            },
        });
    }
    // A replay ending mid-rollback has no later sample to resynchronise with.
    if frames.last().is_some_and(|f| f.ms > ms) {
        return Err("Replay ends before its last playable frame".into());
    }
    if frames.is_empty() {
        return Err("No playable frames".into());
    }
    Ok(frames)
}

fn valid_pos(pos: [f32; 2]) -> bool {
    pos.iter().all(|v| v.abs() <= 131072.)
}

fn string(out: &mut Vec<u8>, s: &str) {
    out.push(11);
    let mut n = s.len();
    while n >= 128 {
        out.push(n as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
    out.extend(s.as_bytes());
}

fn block(out: &mut Vec<u8>, data: &str) -> Result<(), String> {
    let bytes = replay_codec::encode_frames(data.as_bytes())
        .map_err(|e| format!("Replay compression failed: {e:?}"))?;
    out.extend((bytes.len() as u32).to_le_bytes());
    out.extend(bytes);
    Ok(())
}

pub fn encode(replay: &Replay) -> Result<Vec<u8>, String> {
    encode_mode(replay, Mode::Standard)
}

pub(super) fn encode_taiko(replay: &Replay) -> Result<Vec<u8>, String> {
    super::taiko_engine::validate_mods(replay.config.mods)?;
    if replay.config.mods & super::taiko_engine::SWAP != 0 {
        return Err("Swap requires the local replay format".into());
    }
    encode_mode(replay, Mode::Taiko)
}

pub(super) fn encode_catch(replay: &Replay) -> Result<Vec<u8>, String> {
    ritsu_core::catch::validate_mods(replay.config.mods)?;
    encode_mode(replay, Mode::Catch)
}

fn encode_mode(replay: &Replay, mode: Mode) -> Result<Vec<u8>, String> {
    validate_identity(&replay.md5, &replay.player)?;
    let ticks = replay
        .unix_seconds
        .checked_mul(10_000_000)
        .and_then(|n| n.checked_add(UNIX_EPOCH_TICKS))
        .filter(|n| *n <= MAX_TICKS)
        .ok_or("Invalid replay date")?;
    let mut out = vec![mode as u8];
    out.extend(
        if mode != Mode::Standard && replay.config.parameters.is_empty() {
            20250101u32
        } else {
            LAZER_VERSION
        }
        .to_le_bytes(),
    );
    string(&mut out, &replay.md5);
    string(&mut out, &replay.player);
    let id = format!("ritsu-{}-{}-{ticks}", replay.md5, replay.player);
    string(&mut out, &format!("{:x}", md5::compute(id)));
    let s = &replay.stats;
    let katu = if mode == Mode::Catch {
        s.tick_misses
    } else {
        0
    };
    for n in [s.n300, s.n100, s.n50, 0, katu, s.misses] {
        out.extend(u16::try_from(n).map_err(err)?.to_le_bytes());
    }
    out.extend(i32::try_from(s.score).map_err(err)?.to_le_bytes());
    out.extend(u16::try_from(s.max_combo).map_err(err)?.to_le_bytes());
    out.push(u8::from(
        s.misses == 0 && (mode == Mode::Catch || s.tick_misses == 0) && s.tail_misses == 0,
    ));
    out.extend(replay.config.mods.to_le_bytes());
    string(&mut out, "");
    out.extend(ticks.to_le_bytes());

    if replay.frames.is_empty() || replay.frames.len() > MAX_FRAMES {
        return Err("Invalid frame count".into());
    }
    let mut text = String::new();
    let mut previous = 0_f64;
    for f in &replay.frames {
        if !(previous..=86_400_000.).contains(&f.ms) || f.keys > 15 || !valid_pos(f.pos) {
            return Err("Invalid replay frame".into());
        }
        let delta = f.ms.round_ties_even() as i32 - previous.round_ties_even() as i32;
        let keyboard = f.keys & 3;
        let state = if mode != Mode::Standard {
            f.keys
        } else {
            (keyboard << 2) | keyboard | (f.keys >> 2)
        };
        write!(text, "{delta}|{}|{}|{state},", f.pos[0], f.pos[1]).map_err(err)?;
        previous = f.ms;
        if text.len() > MAX_TEXT - 16 {
            return Err("Too much replay data".into());
        }
    }
    text.push_str("-12345|0|0|0");
    block(&mut out, &text)?;
    out.extend((-1i64).to_le_bytes());
    if mode != Mode::Standard {
        if !replay.config.parameters.is_empty() {
            let (table, statistics, maximum) = if mode == Mode::Catch {
                (
                    super::catch::MODS,
                    json!({"great":s.n300,"large_tick_hit":s.n100,"small_tick_hit":s.n50,"small_tick_miss":s.tick_misses,"miss":s.misses}),
                    json!({"great":s.n300+s.misses,"large_tick_hit":s.n100,"small_tick_hit":s.n50+s.tick_misses}),
                )
            } else {
                (
                    super::taiko::MODS,
                    json!({"great":s.n300,"ok":s.n100,"miss":s.misses}),
                    json!({"great":s.n300+s.n100+s.misses}),
                )
            };
            native::append(&mut out, &replay.config, table, statistics, maximum)?;
        }
        if out.len() > MAX_FILE {
            return Err("Replay too large".into());
        }
        return Ok(out);
    }
    replay.config.validate()?;
    let preset = Preset {
        name: "Replay".into(),
        description: String::new(),
        config: replay.config.clone(),
    };
    let transfer: Value = serde_json::from_slice(&preset.export_json()?).map_err(err)?;
    let mods: Value = serde_json::from_str(
        transfer[0]["ModsJson"]
            .as_str()
            .ok_or("Missing replay mods")?,
    )
    .map_err(err)?;
    let info = json!({
        "online_id":-1, "user_id":-1, "mods":mods,
        "statistics":{"great":s.n300,"ok":s.n100,"meh":s.n50,"miss":s.misses,
            "large_tick_hit":s.tick_hits,"large_tick_miss":u64::from(s.tick_misses)+u64::from(s.tail_misses),
            "slider_tail_hit":s.tail_hits},
        "maximum_statistics":{"great":s.n300+s.n100+s.n50+s.misses,
            "large_tick_hit":u64::from(s.tick_hits)+u64::from(s.tick_misses),
            "slider_tail_hit":u64::from(s.tail_hits)+u64::from(s.tail_misses)},
        "client_version":"Ritsu Rust","pauses":[]
    });
    block(&mut out, &info.to_string())?;
    if out.len() > MAX_FILE {
        return Err("Replay too large".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_contracts::mods;
    const HASH: &str = "0123456789abcdef0123456789abcdef";
    #[test]
    fn catch_dash_is_exactly_left1() {
        let frames =
            parse_mode_frames("0|256|-500|0,20|123|0|1,4|222|0|5,4|333|0|2,", Mode::Catch).unwrap();
        assert_eq!(frames.len(), 3);
        assert_eq!(frames[0].keys, 1);
        assert_eq!(frames[1].keys, 0);
        assert_eq!(frames[2].keys, 0);
    }
    #[test]
    fn stable_with_skip_frames_and_unknown_lzma_size() {
        // Independent Python lzma.FORMAT_ALONE stream with a terminal RNG seed.
        let compressed: [u8; 74] = [
            93, 0, 0, 128, 0, 255, 255, 255, 255, 255, 255, 255, 255, 0, 24, 31, 2, 67, 81, 3, 180,
            0, 85, 87, 216, 83, 171, 4, 141, 104, 2, 138, 145, 227, 30, 80, 149, 38, 241, 23, 78,
            101, 25, 154, 105, 156, 165, 253, 172, 127, 31, 50, 74, 233, 215, 134, 183, 210, 159,
            178, 196, 212, 207, 201, 209, 154, 150, 210, 85, 255, 251, 227, 196, 128,
        ];
        let mut data = vec![0];
        data.extend(20240101u32.to_le_bytes());
        data.extend(b"\x0b\x20");
        data.extend(HASH.as_bytes());
        data.extend(b"\x0b\x01P\x00");
        data.extend([0; 19]);
        data.extend(mods::HD.to_le_bytes());
        data.push(0);
        data.extend(UNIX_EPOCH_TICKS.to_le_bytes());
        data.extend((compressed.len() as u32).to_le_bytes());
        data.extend(compressed);
        data.extend([0; 8]);
        let replay = decode(&data).unwrap();
        assert_eq!(replay.config.mods, mods::HD);
        assert!(replay.config.active("CL"));
        assert_eq!(replay.frames.len(), 2);
        assert_eq!(
            replay.frames[0],
            Frame {
                ms: 1000.,
                pos: [202., 99.],
                keys: 1
            }
        );
        assert_eq!(replay.frames[1].keys, 8);
        data[0] = 3;
        assert!(decode(&data).is_err());
    }

    #[test]
    fn lazer_round_trip() {
        let mut config = PlayConfig::standard(mods::NC);
        config.set_value("NC", "speed_change", 1.35);
        let source = Replay {
            md5: HASH.into(),
            player: "É".repeat(75),
            unix_seconds: 1710000000,
            config,
            stats: Stats {
                n300: 6,
                score: 7777,
                max_combo: 9,
                tick_hits: 3,
                ..Default::default()
            },
            frames: vec![Frame {
                ms: 4.7,
                pos: [22.75, -15.],
                keys: 9,
            }],
        };
        let data = encode(&source).unwrap();
        let result = decode(&data).unwrap();
        assert_eq!(result.player, source.player);
        assert_eq!(result.config, source.config);
        assert_eq!(result.unix_seconds, source.unix_seconds);
        assert_eq!(result.stats, source.stats);
        assert_eq!(
            result.frames[0],
            Frame {
                ms: 5.,
                ..source.frames[0]
            }
        );
        assert!(decode(&data[..data.len() - 1]).is_err());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.ORR");
        std::fs::write(&path, replay_codec::pack(&data).unwrap()).unwrap();
        assert_eq!(
            decode(&unpack(&read_raw(&path).unwrap()).unwrap())
                .unwrap()
                .frames,
            result.frames
        );
        let map = dir.path().join("map.osu");
        std::fs::write(&map, b"abc").unwrap();
        assert_eq!(map_md5(&map).unwrap(), "900150983cd24fb0d6963f7d28e17f72");
    }

    #[test]
    fn bounds() {
        for s in [
            "1|NaN|0|1",
            "0|0|0|32",
            "1|0|0|0,-1|0|0|1",
            "-12345|0|0|0",
            "999999999|0|0|0",
        ] {
            assert!(parse_frames(s).is_err());
        }
        assert!(Reader(&[11, 255, 255, 255, 255, 255]).string(256).is_err());
        let mut bytes = vec![13, 0, 0, 0, 93, 0, 0, 0, 128];
        bytes.extend(5u64.to_le_bytes());
        assert!(Reader(&bytes).block(MAX_TEXT).is_err());
    }

    #[test]
    fn legacy_clock_recovers_without_shifting_later_frames() {
        for rollback in [1, 2, 7, 10] {
            let text = format!("100|1|1|0,-{rollback}|2|2|0,20|3|3|1,0|4|4|0,-12345|0|0|42,");
            let frames = parse_frames(&text).unwrap();
            assert_eq!(frames.len(), 3);
            assert_eq!(frames[0].ms, 100.);
            assert_eq!(frames[1].ms, f64::from(120 - rollback));
            assert_eq!(frames[2].ms, frames[1].ms);
            assert_eq!(frames[1].pos, [3., 3.]);
            assert_eq!(frames[1].keys, 4);
        }
        let frames = parse_frames("100|1|1|0,-10|2|2|0,5|3|3|0,5|4|4|0").unwrap();
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[1].ms, 100.);
        assert!(parse_frames("100|1|1|0,-1|2|2|32,2|3|3|0").is_err());
    }

    fn assert_same(a: &Replay, b: &Replay) {
        assert_eq!(a.md5, b.md5);
        assert_eq!(a.player, b.player);
        assert_eq!(a.unix_seconds, b.unix_seconds);
        assert_eq!(a.config, b.config);
        assert_eq!(a.stats, b.stats);
        assert_eq!(a.frames, b.frames);
    }

    #[test]
    fn direct_orr_checks_header_tail_and_payload() {
        let replay = Replay {
            md5: HASH.into(),
            player: "Test".into(),
            unix_seconds: 1700000000,
            config: PlayConfig::standard(mods::HD),
            stats: Stats::default(),
            frames: (0..3000)
                .map(|i| Frame {
                    ms: (i * 17) as f64,
                    pos: [(i % 103) as f32, (i % 61) as f32],
                    keys: (i % 4) as u8,
                })
                .collect(),
        };
        let raw = encode(&replay).unwrap();
        let blob = replay_codec::pack(&raw).unwrap();
        assert_ne!(blob[0], 0);
        let expected = decode(&raw).unwrap();
        assert_same(&expected, &decode_orr(&blob).unwrap());
        assert_same(
            &expected,
            &decode_orr(&[&[0], raw.as_slice()].concat()).unwrap(),
        );
        for len in [0, 1, blob.len() / 2, blob.len() - 1] {
            assert!(decode_orr(&blob[..len]).is_err());
        }
        let replay_codec::Decoded::Parts {
            mut header,
            text,
            mut tail,
        } = replay_codec::decode(&blob).unwrap()
        else {
            panic!()
        };
        let frames = std::str::from_utf8(&text).unwrap();
        header.push(0);
        assert!(decode_parts(&header, Some((frames, &tail))).is_err());
        header.pop();
        tail.pop();
        assert!(decode_parts(&header, Some((frames, &tail))).is_err());
    }

    /// The manifest contains one local path per line. Only replay decoding
    /// is timed, excluding file I/O, packing, library search and rendering.
    #[test]
    #[ignore = "requires RITSU_REPLAY_LIST pointing to an osu!standard corpus manifest"]
    fn measure_replay_read() {
        use std::{hint::black_box, time::Instant};
        fn summary(label: &str, mut v: Vec<f64>) {
            v.sort_by(f64::total_cmp);
            let n = v.len();
            println!(
                "{label} n={n} p50={:.3} ms p95={:.3} ms max={:.3} ms",
                (v[(n - 1) / 2] + v[n / 2]) / 2.,
                v[(n * 95).div_ceil(100) - 1],
                v[n - 1]
            );
        }
        let list = std::fs::read_to_string(std::env::var("RITSU_REPLAY_LIST").unwrap()).unwrap();
        let mut rows = Vec::new();
        let mut sizes = [0; 2];
        let mut versions = [0; 6];
        for path in list.lines().filter(|s| !s.is_empty()) {
            let raw = read_raw(Path::new(path)).unwrap();
            let blob = replay_codec::pack(&raw).unwrap();
            versions[blob[0] as usize] += 1;
            sizes[0] += raw.len();
            sizes[1] += blob.len();
            let expected = decode(&raw).unwrap();
            assert_same(&expected, &decode_orr(&blob).unwrap());
            let rebuilt = unpack(&blob).unwrap();
            assert_same(&expected, &decode(&rebuilt).unwrap());
            assert_eq!(
                replay_codec::frame_text(&raw).unwrap(),
                replay_codec::frame_text(&rebuilt).unwrap()
            );
            let mut timings = [const { Vec::new() }; 3];
            for pass in 0..5 {
                for j in 0..3 {
                    let which = (pass + j) % 3;
                    let start = Instant::now();
                    let replay = match which {
                        0 => decode(&raw),
                        1 => decode(&unpack(&blob).unwrap()),
                        _ => decode_orr(&blob),
                    }
                    .unwrap();
                    black_box(replay);
                    timings[which].push(start.elapsed().as_secs_f64() * 1000.);
                }
            }
            rows.push(timings.map(|mut t| {
                t.sort_by(f64::total_cmp);
                t[2]
            }));
        }
        assert!(!rows.is_empty());
        println!("OSR/ORR bytes {sizes:?}, versions {versions:?}");
        for (i, label) in ["OSR", "ORR via OSR", "ORR direct"].iter().enumerate() {
            summary(label, rows.iter().map(|r| r[i]).collect());
        }
        summary("paired savings", rows.iter().map(|r| r[1] - r[2]).collect());
    }
}
