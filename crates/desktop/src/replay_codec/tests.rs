use super::*;
use std::time::Instant;

const MD5: &str = "0123456789ABCDEF0123456789abcdef";

fn osu_string(out: &mut Vec<u8>, text: &str) {
    if text.is_empty() {
        out.push(0);
        return;
    }
    out.push(0x0b);
    let mut length = text.len();
    loop {
        let byte = (length & 0x7f) as u8;
        length >>= 7;
        if length == 0 {
            out.push(byte);
            break;
        }
        out.push(byte | 0x80);
    }
    out.extend_from_slice(text.as_bytes());
}

/// An `.osr` with the given compressed frames and trailing bytes.
fn osr_with(data: &[u8], tail: &[u8]) -> Vec<u8> {
    let mut osr = vec![0u8];
    osr.extend_from_slice(&20241001i32.to_le_bytes());
    osu_string(&mut osr, MD5);
    osu_string(&mut osr, "Player");
    osu_string(&mut osr, "replayhash");
    for count in [300i16, 12, 3, 40, 8, 1] {
        osr.extend_from_slice(&count.to_le_bytes());
    }
    osr.extend_from_slice(&1234567i32.to_le_bytes());
    osr.extend_from_slice(&456i16.to_le_bytes());
    osr.push(0);
    osr.extend_from_slice(&64i32.to_le_bytes());
    osu_string(&mut osr, "1|0.5,100|1");
    osr.extend_from_slice(&639_000_000_000_000_000i64.to_le_bytes());
    osr.extend_from_slice(&(data.len() as i32).to_le_bytes());
    osr.extend_from_slice(data);
    osr.extend_from_slice(tail);
    osr
}

/// LZMA as osu! writes it: the real size in the header.
fn lzma(text: &[u8]) -> Vec<u8> {
    encode_frames(text).unwrap()
}

fn osr(frames: &str) -> Vec<u8> {
    osr_with(&lzma(frames.as_bytes()), &[])
}

fn pieces(osr: &[u8]) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let parsed = parse(osr).unwrap();
    (
        parsed.header.to_vec(),
        decode_frames(parsed.data).unwrap(),
        parsed.tail.to_vec(),
    )
}

/// What a round trip must keep: the header, the frame text and the trailing bytes.
fn assert_round_trip(original: &[u8]) -> Vec<u8> {
    let blob = pack(original).unwrap();
    let rebuilt = unpack(&blob).unwrap();
    assert_eq!(pieces(&rebuilt), pieces(original));
    blob
}

fn standard_frames() -> String {
    let mut frames = String::from("0|256|-500|0,");
    let (mut x, mut y) = (256.0f32, 192.0f32);
    for step in 1..400 {
        x += ((step * 7) % 13) as f32 * 0.37 - 2.0;
        y += ((step * 5) % 11) as f32 * 0.41 - 2.0;
        let keys = if step % 9 < 4 { 1 } else { 0 };
        frames.push_str(&format!("{}|{x}|{y}|{keys},", 8 + step % 3));
    }
    frames.push_str("-12345|0|0|31337,");
    frames
}

#[test]
fn round_trips_standard_frames() {
    let original = osr(&standard_frames());

    let blob = assert_round_trip(&original);

    assert!(
        matches!(blob[0], ZSTD | MIXED | TIMED),
        "modelled, not stored raw"
    );
}

#[test]
fn round_trips_without_a_trailing_comma() {
    assert_round_trip(&osr("0|1|2|3,16|4|5|6"));
}

#[test]
fn round_trips_odd_float_text() {
    let frames = "0|-0|0|0,16|1E-05|256.00003|1,17|0.0|007|1,18|+3|1e5|1,19| 5|x|1,\
                  20|256.00003|256.00003|1,21|-0.5|-0|2,22|1.50|2.|3,23|.5|-.5|3,";
    let original = osr(frames);

    let blob = assert_round_trip(&original);

    assert!(matches!(blob[0], ZSTD | MIXED | TIMED | RAW));
    let columns = split(frames.as_bytes()).unwrap();
    assert!(columns.exceptions.len() >= 10, "{:?}", columns.exceptions);
    assert_eq!(columns.text().unwrap(), frames.as_bytes());
}

#[test]
fn round_trips_odd_time_and_key_text() {
    assert_round_trip(&osr(
        "0|1|1|1,-5|2|2|-0,+7|3|3|01,99999999999999999999|4|4|2,",
    ));
}

#[test]
fn numbers_beyond_the_fixed_point_range_stay_text() {
    let frames = "0|1|2|3,1|99999999999999999999|5|1,2|1234567890.123456789012|7|1,";

    assert_round_trip(&osr(frames));
}

#[test]
fn keeps_lazer_score_info() {
    let mut tail = 98765i64.to_le_bytes().to_vec();
    tail.extend_from_slice(&0.75f64.to_le_bytes());
    let info = br#"{"mods":[{"acronym":"HD"}],"maximum_statistics":{"great":300}}"#;
    tail.extend_from_slice(&(info.len() as i32).to_le_bytes());
    tail.extend_from_slice(info);
    let original = osr_with(&lzma(standard_frames().as_bytes()), &tail);

    let rebuilt = unpack(&pack(&original).unwrap()).unwrap();

    assert_eq!(parse(&rebuilt).unwrap().tail, tail);
    assert_eq!(pieces(&rebuilt), pieces(&original));
}

#[test]
fn falls_back_to_raw_on_unknown_layout() {
    for frames in [
        "a,b,c",
        "1|2|3,4|5|6",
        "1|2|3|4|5,",
        "1|2|3|4,5|6",
        "",
        ",",
        "1|2|3|4,,5|6|7|8",
    ] {
        let original = osr(frames);

        let blob = pack(&original).unwrap();

        assert_eq!(blob[0], RAW, "{frames:?}");
        assert_eq!(unpack(&blob).unwrap(), original, "{frames:?}");
    }
}

#[test]
fn a_replay_with_no_frame_data_is_stored_as_it_came() {
    let original = osr_with(&[], b"tail");

    let blob = pack(&original).unwrap();

    assert_eq!(blob[0], RAW);
    assert_eq!(unpack(&blob).unwrap(), original);
}

#[test]
fn packing_is_smaller_than_the_original_for_real_looking_frames() {
    let original = osr(&standard_frames());

    let blob = pack(&original).unwrap();

    assert!(
        blob.len() < original.len(),
        "{} vs {}",
        blob.len(),
        original.len()
    );
}

#[test]
fn rejects_expansion_over_cap() {
    // A frame text just past the cap, LZMA'd to a few kilobytes.
    let zeros = vec![b'0'; MAX_UNPACKED + 1];
    let honest = osr_with(&lzma(&zeros), &[]);
    assert_eq!(pack(&honest), Err(ReplayError::TooLarge));

    // The same, with a header that does not say how big it is.
    let options = xz2::stream::LzmaOptions::new_preset(1).unwrap();
    let stream = xz2::stream::Stream::new_lzma_encoder(&options).unwrap();
    let mut encoder = xz2::write::XzEncoder::new_stream(Vec::new(), stream);
    encoder.write_all(&zeros).unwrap();
    let unknown_size = osr_with(&encoder.finish().unwrap(), &[]);
    assert!(unknown_size.len() < 100_000);
    assert_eq!(pack(&unknown_size), Err(ReplayError::TooLarge));

    // And a blob that expands past it.
    let mut blob = vec![ZSTD];
    blob.extend(zstd::bulk::compress(&zeros, 3).unwrap());
    assert_eq!(unpack(&blob), Err(ReplayError::TooLarge));
    let mut blob = vec![LZMA];
    blob.extend(lzma_pack(&zeros).unwrap());
    assert_eq!(unpack(&blob), Err(ReplayError::TooLarge));
}

#[test]
fn a_huge_frame_count_is_refused_before_it_allocates() {
    let mut buffer = Vec::new();
    put_varint(&mut buffer, 0); // header
    put_varint(&mut buffer, 0); // tail
    put_varint(&mut buffer, u64::from(u32::MAX)); // frames
    let mut blob = vec![ZSTD];
    blob.extend(zstd_pack(&buffer).unwrap());

    assert!(matches!(unpack(&blob), Err(ReplayError::Malformed(_))));
}

#[test]
fn unreadable_replays_and_damaged_blobs_are_errors_not_panics() {
    let original = osr(&standard_frames());
    for cut in [0, 1, 5, 20, original.len() - 1] {
        assert!(pack(&original[..cut]).is_err(), "cut at {cut}");
    }
    assert!(pack(b"not a replay at all").is_err());
    let mut bad_lzma = osr_with(b"definitely not lzma data", &[]);
    assert!(pack(&bad_lzma).is_err());
    bad_lzma.clear();

    let blob = pack(&original).unwrap();
    for cut in [0, 1, 2, blob.len() / 2, blob.len() - 1] {
        let _ = unpack(&blob[..cut]);
    }
    assert!(unpack(&[]).is_err());
    assert!(unpack(&[9, 1, 2, 3]).is_err());
    let mut flipped = blob.clone();
    let middle = flipped.len() / 2;
    flipped[middle] ^= 0xff;
    let _ = unpack(&flipped);
}

#[test]
fn reads_the_beatmap_hash() {
    assert_eq!(
        beatmap_md5(&osr("0|1|2|3,")).unwrap(),
        MD5.to_ascii_lowercase()
    );
    let mut bad = osr("0|1|2|3,");
    bad[7] = b'z';
    assert!(beatmap_md5(&bad).is_err());
    assert!(beatmap_md5(&[0, 1, 2]).is_err());
}

#[test]
fn decimals_are_rebuilt_exactly_or_left_as_text() {
    for text in [
        "0",
        "5",
        "-5",
        "256.00003",
        "-0.5",
        "0.123456789",
        "1234567.5",
    ] {
        let scale = decimals(text).unwrap();
        let value = canonical_decimal(text, scale).unwrap();
        assert_eq!(format_decimal(value, scale), text);
    }
    for text in [
        "-0", "1E-05", "1e5", "+3", "007", "1.50", "2.", ".5", "-.5", " 5", "", "-", "0.0",
        "1.2.3", "٣",
    ] {
        assert_eq!(decimals(text), None, "{text:?}");
    }
}

#[test]
fn zigzag_round_trips_extremes() {
    for value in [0, 1, -1, 63, -64, i64::MAX, i64::MIN, 1 << 40, -(1 << 40)] {
        assert_eq!(unzigzag(zigzag(value)), value);
    }
}

/// Reads every replay in the folder named by `RITSU_REPLAY_CORPUS` (copy them there first, read
/// only) and prints what packing does: the count, the sizes, the ratio and the times. Every
/// file must round trip.
#[test]
#[ignore = "needs RITSU_REPLAY_CORPUS"]
fn measure_corpus() {
    let folder = std::env::var("RITSU_REPLAY_CORPUS").expect("set RITSU_REPLAY_CORPUS");
    let (mut count, mut original_total, mut packed_total) = (0usize, 0usize, 0usize);
    let (mut zstd_total, mut lzma_total) = (0usize, 0usize);
    let mut versions = [0usize; 6];
    let mut baseline_total = 0;
    let mut larger = 0;
    let mut times = Vec::new();
    let mut skipped = 0;
    for entry in std::fs::read_dir(folder).unwrap() {
        let bytes = std::fs::read(entry.unwrap().path()).unwrap();
        if parse(&bytes).is_err() {
            skipped += 1;
            continue;
        }
        let baseline = pack_v4(&bytes).unwrap();
        baseline_total += baseline.len();
        let started = Instant::now();
        let blob = pack(&bytes).unwrap();
        times.push(started.elapsed());
        larger += usize::from(blob.len() > baseline.len());
        let rebuilt = unpack(&blob).unwrap();
        assert_eq!(pieces(&rebuilt), pieces(&bytes), "does not round trip");
        count += 1;
        original_total += bytes.len();
        packed_total += blob.len();
        versions[usize::from(blob[0])] += 1;
        if blob[0] != RAW {
            let text = frame_text(&bytes).unwrap();
            let columns = split(&text).unwrap();
            let mut buffer = Vec::new();
            columns.write(&mut buffer);
            zstd_total += zstd_pack(&buffer).unwrap().len();
            lzma_total += lzma_pack(&buffer).unwrap().len();
        }
    }
    times.sort();
    let at = |fraction: f64| times[((times.len() - 1) as f64 * fraction) as usize];
    println!(
        "files {count} (skipped {skipped}), original {original_total} B, packed {packed_total} B, \
         ratio {:.3}x",
        original_total as f64 / packed_total as f64
    );
    println!(
        "through ORR 4 {baseline_total} B, larger {larger}, raw {} zstd {} lzma {} indexed {} mixed {} timed {}; columns only: zstd {zstd_total} B, lzma {lzma_total} B",
        versions[0], versions[1], versions[2], versions[3], versions[4], versions[5]
    );
    println!("pack time p50 {:?} p95 {:?}", at(0.5), at(0.95));
}

#[test]
fn indexed_positions_preserve_exceptions_and_legacy_blobs() {
    let mut frames = "0|-0|1E-05|0,16|123.456|0.000000001|1,17|-0.25|4|1,18|007|4|2,".to_owned();
    // Smooth motion on a pixel grid, with distinct decimal rounding per position.
    let mut state = 42u32;
    let mut next = |pos: i32| {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (pos + ((state >> 16) % 31) as i32 - 15).clamp(0, 900)
    };
    let (mut x, mut y) = (450, 450);
    for _ in 0..6000 {
        x = next(x);
        y = next(y);
        frames.push_str(&format!(
            "16|{}|{}|0,",
            x as f32 * 4.0 / 9.0,
            y as f32 * 4.0 / 9.0
        ));
    }
    let original = osr_with(&lzma(frames.trim_end_matches(',').as_bytes()), b"tail");
    let baseline = legacy_pack(&original).unwrap();
    assert_eq!(pieces(&unpack(&baseline).unwrap()), pieces(&original));
    let blob = assert_round_trip(&original);
    assert_eq!(baseline[0], INDEXED);
    assert_eq!(blob[0], MIXED);
    assert!(blob.len() < baseline.len());
}

#[test]
fn minimum_signed_fields_are_preserved_as_text() {
    let text = b"-9223372036854775808|1|2|-9223372036854775808,";
    let cols = split(text).unwrap();
    assert_eq!(cols.exceptions.len(), 2);
    assert_eq!(cols.text().unwrap(), text);
}

#[test]
fn final_comma_counts_towards_the_limit() {
    let mut cols = split(b"1|2|3|odd,").unwrap();
    cols.exceptions[0].2 = "a".repeat(MAX_UNPACKED - 6);
    assert_eq!(cols.text(), Err(ReplayError::TooLarge));
}

mod predictors;

#[test]
fn legacy_inline_blobs_remain_readable() {
    let original = osr("10|4.005|-3|0,2|5|0|1,");
    let (header, text, tail) = pieces(&original);
    let mut buffer = vec![];
    for part in [&header, &tail] {
        put_varint(&mut buffer, part.len() as u64);
        buffer.extend(part);
    }
    split(&text).unwrap().write(&mut buffer);
    for (tag, payload) in [
        (RAW, original.clone()),
        (ZSTD, zstd_pack(&buffer).unwrap()),
        (LZMA, lzma_pack(&buffer).unwrap()),
    ] {
        let mut blob = vec![tag];
        blob.extend(payload);
        assert_eq!(pieces(&unpack(&blob).unwrap()), pieces(&original));
    }
}

fn pack_v4(osr: &[u8]) -> Result<Vec<u8>, ReplayError> {
    pack_candidates(osr, |cols, buf, text| {
        (
            MIXED,
            mixed::compress(cols, buf, text, false).map(|(_, data)| data),
        )
    })
}

#[test]
fn timing_selection_keeps_original_frame_text() {
    let mut frames = "0|-0|1E-05|0,+16|0|0|01,31|1|1|0,2000|0|0|0,".to_owned();
    let mut state = 1u32;
    let mut key = 0;
    for _ in 0..6000 {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        let dt = if state >> 30 == 0 {
            key ^= 1;
            1 + (state >> 16) % 14
        } else {
            16 + ((state >> 20) & 1)
        };
        frames.push_str(&format!(
            "{dt}|{}|{}|{key},",
            (state >> 16) % 200,
            (state >> 8) % 200
        ));
    }
    frames.push_str("-12345|0|0|42");
    let original = osr_with(&lzma(frames.as_bytes()), b"tail");
    let old = pack_v4(&original).unwrap();
    let blob = assert_round_trip(&original);
    assert_eq!(blob[0], TIMED);
    assert!(blob.len() < old.len());
    let mut damaged = blob.clone();
    let middle = damaged.len() / 2;
    damaged[middle] ^= 1;
    assert!(unpack(&damaged).is_err());
    assert!(unpack(&blob[..blob.len() - 1]).is_err());
}

#[test]
fn desktop_reads_all_versions_without_an_osr_round_trip() {
    let mut frames = String::new();
    let mut state = 1u32;
    for _ in 0..3000 {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        frames.push_str(&format!(
            "{}|{}|{}|{},",
            12 + (state >> 16) % 8,
            state % 307,
            (state >> 8) % 210,
            (state >> 29) & 3
        ));
    }
    let raw = osr_with(&lzma(frames.as_bytes()), &[0; 8]);
    let expected = crate::osr::decode(&raw).unwrap();
    let parsed = parse(&raw).unwrap();
    let mut prefix = vec![];
    for part in [parsed.header, parsed.tail] {
        put_varint(&mut prefix, part.len() as u64);
        prefix.extend(part);
    }
    let mut inline = prefix.clone();
    let cols = || split(frames.as_bytes()).unwrap();
    cols().write(&mut inline);
    let indexed = ranks::compress(cols(), &mut prefix.clone(), frames.as_bytes()).unwrap();
    let mixed =
        |timing| mixed::compress(cols(), &mut prefix.clone(), frames.as_bytes(), timing).unwrap();
    for (version, (tag, data)) in [
        (RAW, raw.clone()),
        (ZSTD, zstd_pack(&inline).unwrap()),
        (LZMA, lzma_pack(&inline).unwrap()),
        (INDEXED, indexed),
        mixed(false),
        mixed(true),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(tag as usize, version);
        let mut blob = vec![tag];
        blob.extend(data);
        let result = crate::osr::decode_orr(&blob).unwrap();
        assert_eq!(result.md5, expected.md5);
        assert_eq!(result.config, expected.config);
        assert_eq!(result.frames, expected.frames);
    }
}

#[test]
fn free_bpm_preserves_lazer_settings_and_chart_time_on_both_read_paths() {
    use crate::osr;
    use ritsu_contracts::{mods, profiles::PlayConfig, Stats};
    for (flag, code, speed) in [
        (mods::DT, "DT", 1.17),
        (mods::NC, "NC", 1.35),
        (mods::HT, "HT", 0.83),
    ] {
        let mut config = PlayConfig::standard(flag | mods::HD);
        config.set_value(code, "speed_change", speed);
        let source = osr::Replay {
            config,
            md5: "0123456789abcdef0123456789abcdef".into(),
            player: "Local".into(),
            unix_seconds: 1710000000,
            stats: Stats {
                score: 123456,
                n300: 57,
                misses: 2,
                max_combo: 34,
                ..Default::default()
            },
            frames: (0..3000)
                .map(|i| ritsu_core::Frame {
                    ms: (i * 17) as f64 + 0.25,
                    pos: [(i % 103) as f32, (i % 61) as f32],
                    keys: (i % 4) as u8,
                })
                .collect(),
        };
        let raw = osr::encode(&source).unwrap();
        let blob = crate::replay_codec::pack(&raw).unwrap();
        assert_ne!(blob[0], 0, "test the compressed representation");
        let expected = osr::decode(&raw).unwrap();
        assert_eq!(expected.config, source.config);
        assert_eq!(expected.frames[1500].ms, 25500.);
        for decoded in [
            osr::decode_orr(&blob).unwrap(),
            osr::decode(&crate::replay_codec::unpack(&blob).unwrap()).unwrap(),
        ] {
            assert_eq!(decoded.config, source.config);
            assert!((decoded.config.rate() - speed).abs() < 1e-8);
            assert_eq!(decoded.stats, expected.stats);
            assert_eq!(decoded.md5, expected.md5);
            assert_eq!(decoded.frames, expected.frames);
        }
    }
}
