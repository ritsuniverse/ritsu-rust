//! ORR 4: a little-endian u32 metadata length, LZMA metadata, a range-coded
//! motion stream, then the first eight SHA-256 bytes of the preceding payload.
//! ORR 5 inserts a length and timing stream before motion.
//! The checksum detects accidental corruption. It is not authentication.
use super::*;
use sha2::{Digest, Sha256};

const BAD: ReplayError = ReplayError::Malformed("invalid ORR 4 motion");
const CHECKSUM: usize = 8;

// Inclusive 32-bit interval. Encoder and decoder share all probability updates.
struct Coder<'a> {
    lo: u32,
    hi: u32,
    cur: u32,
    input: Option<&'a [u8]>,
    output: Vec<u8>,
    counts: Vec<[u32; 2]>,
}

impl<'a> Coder<'a> {
    fn new(input: Option<&'a [u8]>) -> Result<Self, ReplayError> {
        let (cur, input) = match input {
            None => (0, None),
            Some(s) => {
                let (head, rest) = s.split_first_chunk::<4>().ok_or(BAD)?;
                (u32::from_be_bytes(*head), Some(rest))
            }
        };
        Ok(Self {
            lo: 0,
            hi: u32::MAX,
            cur,
            input,
            output: vec![],
            counts: vec![[1, 1]; 3 * 4096],
        })
    }

    fn bit(&mut self, keys: &[usize], target: bool) -> Result<bool, ReplayError> {
        let span = u64::from(self.hi) - u64::from(self.lo) + 1;
        if span < 2 {
            return Err(BAD);
        }
        let width = if keys.len() == 1 {
            let [a, b] = self.counts[keys[0]];
            span * u64::from(a) / u64::from(a + b)
        } else {
            // Mix three probabilities in fixed point, with weights 2:1:1.
            let mut sum = 0;
            for (&key, weight) in keys.iter().zip([2, 1, 1]) {
                let [a, b] = self.counts[key];
                sum += weight * (u64::from(a) * 65536 / u64::from(a + b));
            }
            span * sum / (4 * 65536)
        };
        let split = self.lo + width.clamp(1, span - 1) as u32;
        let one = if self.input.is_some() {
            self.cur >= split
        } else {
            target
        };
        if one {
            self.lo = split;
        } else {
            self.hi = split - 1;
        }
        for &key in keys {
            let c = &mut self.counts[key];
            c[one as usize] += 1;
            if c[one as usize] >= 512 {
                for v in c {
                    *v = v.div_ceil(2);
                }
            }
        }
        while self.lo >> 24 == self.hi >> 24 {
            if let Some(s) = self.input.as_mut() {
                let (&b, rest) = s.split_first().ok_or(BAD)?;
                self.cur = (self.cur << 8) | u32::from(b);
                *s = rest;
            } else {
                self.output.push((self.lo >> 24) as u8);
            }
            self.lo <<= 8;
            self.hi = (self.hi << 8) | 255;
        }
        Ok(one)
    }

    // Unary bit length, sign, then the magnitude without its leading one.
    // 2^21 possible ranks imply at most 22 bits per prediction error.
    fn value(&mut self, v: i32, [a, b, c]: [usize; 3]) -> Result<i32, ReplayError> {
        let mut flag =
            |i: usize, bit| self.bit(&[a * 64 + i, 4096 + b * 64 + i, 8192 + c * 64 + i], bit);
        let mut n = 0;
        while flag(n, n < bits(v))? {
            n += 1;
            if n > 22 {
                return Err(BAD);
            }
        }
        if n == 0 {
            return Ok(0);
        }
        let neg = flag(32 + n.min(7), v < 0)?;
        let mut x = 1;
        for i in (0..n - 1).rev() {
            let bit = self.bit(&[2560 + n * 32 + i], (v.unsigned_abs() >> i) & 1 != 0)?;
            x = x * 2 + i32::from(bit);
        }
        Ok(if neg { -x } else { x })
    }

    fn finish(mut self) -> Result<Vec<u8>, ReplayError> {
        if let Some(rest) = self.input {
            if !rest.is_empty() || self.cur != self.lo {
                return Err(BAD);
            }
        } else {
            self.output.extend(self.lo.to_be_bytes());
        }
        Ok(self.output)
    }
}

fn bits(x: i32) -> usize {
    (32 - x.unsigned_abs().leading_zeros()) as usize
}

#[derive(Default, Copy, Clone)]
struct Axis {
    rank: i32,
    movement: i32,
    error: i32,
    average: i32,
}

impl Axis {
    // X is processed before Y, so Y sees the current X and X sees the prior Y.
    fn step(
        &mut self,
        other: Self,
        coder: &mut Coder<'_>,
        target: i32,
        count: usize,
    ) -> Result<usize, ReplayError> {
        let level = bits(self.movement).min(7);
        let bucket = |x| (bits(x) / 2).min(4);
        let contexts = [
            level * 5 + bucket(self.error),
            level * 5 + bucket(other.movement),
            bits(self.average).min(7) * 5 + bucket(other.error),
        ];
        let prediction = self.movement * 3 / 4;
        let sign = if self.movement < 0 { -1 } else { 1 };
        self.error = coder.value((target - self.rank - prediction) * sign, contexts)? * sign;
        self.average = (3 * self.average + self.error.abs() + 2) / 4;
        self.movement = prediction + self.error;
        self.rank += self.movement;
        if self.rank < 0 || self.rank as usize >= count {
            return Err(BAD);
        }
        Ok(self.rank as usize)
    }
}

// Quantise only lookup addresses. Distinct values sharing a cell switch
// the whole replay to sorted lookup, preserving every decimal exactly.
fn index(cols: &mut Columns) -> Option<Vec<i64>> {
    let mut min = i64::MAX;
    let mut max = i64::MIN;
    for axis in [&mut cols.x, &mut cols.y] {
        let mut position = 0i64;
        for step in axis {
            position = position.checked_add(*step)?;
            min = min.min(position);
            max = max.max(position);
            *step = position;
        }
    }
    let range = max.checked_sub(min)?;
    let shift = (64 - range.leading_zeros()).saturating_sub(13);
    let slot = |x: i64| ((x - min) >> shift) as usize;
    let mut cells = vec![None; slot(max) + 1];
    let mut table = vec![];
    let collision = cols
        .x
        .iter()
        .chain(&cols.y)
        .any(|&x| cells[slot(x)].replace(x).is_some_and(|v| v != x));
    if collision {
        table.extend(cols.x.iter().chain(&cols.y).copied());
        table.sort_unstable();
        table.dedup();
    } else {
        for v in cells.iter_mut().flatten() {
            table.push(*v);
            *v = table.len() as i64 - 1;
        }
    }
    for value in cols.x.iter_mut().chain(&mut cols.y) {
        *value = if collision {
            table.binary_search(value).ok()? as i64
        } else {
            cells[slot(*value)]?
        };
    }
    Some(table)
}

// ORR 5 uses a separate range stream for intervals. Symbols 0..30 are
// milliseconds. Symbol 31 escapes to a signed varint after the metadata.
// Both histories start at the escape symbol. Only the current frame and
// the previous frame are needed to determine whether a key changed.
const ESCAPE: usize = 31;

struct Timing {
    previous: usize,
    older: usize,
    keys: Option<i64>,
}

impl Timing {
    fn new() -> Self {
        Self {
            previous: ESCAPE,
            older: ESCAPE,
            keys: None,
        }
    }

    fn symbol(
        &mut self,
        coder: &mut Coder<'_>,
        keys: i64,
        target: usize,
    ) -> Result<usize, ReplayError> {
        let changed = self.keys.is_some_and(|k| k != keys);
        let cadence = matches!(self.older, 16 | 17);
        let context = self.previous * 4 + usize::from(cadence) * 2 + usize::from(changed);
        // 128 contexts, each with a five-level binary tree.
        let mut node = 1;
        for shift in (0..5).rev() {
            let bit = coder.bit(&[context * 32 + node], target & (1 << shift) != 0)?;
            node = 2 * node + usize::from(bit);
        }
        self.keys = Some(keys);
        self.older = self.previous;
        self.previous = node - 32;
        Ok(self.previous)
    }

    fn encode(times: &[i64], keys: &[i64], metadata: &mut Vec<u8>) -> Option<Vec<u8>> {
        let mut model = Self::new();
        let mut coder = Coder::new(None).ok()?;
        for (&time, &key) in times.iter().zip(keys) {
            let symbol = if (0..31).contains(&time) {
                time as usize
            } else {
                put_varint(metadata, zigzag(time));
                ESCAPE
            };
            model.symbol(&mut coder, key, symbol).ok()?;
        }
        coder.finish().ok()
    }

    fn decode(input: &[u8], keys: &[i64], metadata: &mut Bytes) -> Result<Vec<i64>, ReplayError> {
        let mut model = Self::new();
        let mut coder = Coder::new(Some(input))?;
        let mut times = Vec::with_capacity(keys.len());
        for &key in keys {
            let symbol = model.symbol(&mut coder, key, 0)?;
            let time = if symbol == ESCAPE {
                let t = metadata.signed()?;
                if (0..31).contains(&t) || t.unsigned_abs() >= LIMIT as u64 {
                    return Err(BAD_TIME);
                }
                t
            } else {
                symbol as i64
            };
            times.push(time);
        }
        coder.finish()?;
        Ok(times)
    }
}

const BAD_TIME: ReplayError = ReplayError::Malformed("invalid ORR 5 timing");

// The ORR 5 payload after the compressed metadata starts with a little-endian
// timing length, followed by timing and motion. Each stream ends in four bytes.
fn split_streams(data: &[u8]) -> Result<(&[u8], &[u8]), ReplayError> {
    let (len, rest) = data.split_first_chunk::<4>().ok_or(BAD_TIME)?;
    let (timing, motion) = rest
        .split_at_checked(u32::from_le_bytes(*len) as usize)
        .ok_or(BAD_TIME)?;
    if timing.len() < 4 || motion.len() < 4 {
        return Err(BAD_TIME);
    }
    Ok((timing, motion))
}

pub(super) fn compress(
    mut cols: Columns,
    buf: &mut Vec<u8>,
    text: &[u8],
    allow_timing: bool,
) -> Option<(u8, Vec<u8>)> {
    if cols.frames == 0 || cols.frames > ranks::MAX_FRAMES {
        return None;
    }
    let prefix = buf.len();
    let table = index(&mut cols)?;
    put_varint(buf, table.len() as u64);
    let mut last = 0;
    for &v in &table {
        put_varint(buf, zigzag(v - last));
        last = v;
    }
    let mut coder = Coder::new(None).ok()?;
    let (mut x, mut y) = (Axis::default(), Axis::default());
    for (&a, &b) in cols.x.iter().zip(&cols.y) {
        x.step(y, &mut coder, a as i32, table.len()).ok()?;
        y.step(x, &mut coder, b as i32, table.len()).ok()?;
    }
    let motion = coder.finish().ok()?;
    drop(table);
    cols.x.clear();
    cols.y.clear();
    let start = buf.len();
    cols.write(buf);
    if buf.len() > MAX_UNPACKED {
        return None;
    }
    let mut meta = ranks::compress_buffer(buf)?;
    let mut timing = None;
    if allow_timing {
        buf.truncate(start);
        let times = std::mem::take(&mut cols.time);
        cols.write(buf);
        let stream = Timing::encode(&times, &cols.keys, buf)?;
        if buf.len() <= MAX_UNPACKED {
            let alternative = ranks::compress_buffer(buf)?;
            if alternative.len() + 4 + stream.len() < meta.len() {
                meta = alternative;
                timing = Some(stream);
            }
        }
    }
    drop(cols);
    let version = if timing.is_some() { TIMED } else { MIXED };
    let mut out = Vec::with_capacity(
        4 + meta.len() + motion.len() + CHECKSUM + timing.as_ref().map_or(0, |t| 4 + t.len()),
    );
    out.extend(u32::try_from(meta.len()).ok()?.to_le_bytes());
    out.extend(meta);
    if let Some(stream) = timing {
        out.extend(u32::try_from(stream.len()).ok()?.to_le_bytes());
        out.extend(stream);
    }
    out.extend(motion);
    let digest = Sha256::digest(&out);
    out.extend_from_slice(&digest[..CHECKSUM]);

    // Verify the exact selected payload, including the stream boundaries,
    // escapes and raw text exceptions, before returning it for storage.
    let (decoded, streams) = open(&out).ok()?;
    if decoded.get(..prefix)? != buf.get(..prefix)? {
        return None;
    }
    let mut bytes = Bytes {
        bytes: &decoded,
        at: prefix,
    };
    if read_streams(&mut bytes, streams, version)
        .ok()?
        .text()
        .ok()?
        != text
    {
        return None;
    }
    Some((version, out))
}

pub(super) fn open(data: &[u8]) -> Result<(Vec<u8>, &[u8]), ReplayError> {
    let (payload, checksum) = data.split_last_chunk::<CHECKSUM>().ok_or(BAD)?;
    if Sha256::digest(payload)[..CHECKSUM] != checksum[..] {
        return Err(BAD);
    }
    let (size, rest) = payload.split_first_chunk::<4>().ok_or(BAD)?;
    let (meta, motion) = rest
        .split_at_checked(u32::from_le_bytes(*size) as usize)
        .ok_or(BAD)?;
    if motion.len() < 4 {
        return Err(BAD);
    }
    Ok((unlzma(meta)?, motion))
}

pub(super) fn read_streams(
    bytes: &mut Bytes,
    streams: &[u8],
    version: u8,
) -> Result<Columns, ReplayError> {
    if version == TIMED {
        let (timing, motion) = split_streams(streams)?;
        read(bytes, motion, Some(timing))
    } else {
        read(bytes, streams, None)
    }
}

fn read(bytes: &mut Bytes, motion: &[u8], timing: Option<&[u8]>) -> Result<Columns, ReplayError> {
    let table = ranks::table(bytes)?;
    if !table.windows(2).all(|pair| pair[0] < pair[1]) {
        return Err(BAD);
    }
    let layout = if timing.is_some() {
        Layout::MotionAndTime
    } else {
        Layout::Motion
    };
    let mut cols = Columns::read_columns(bytes, layout)?;
    if let Some(stream) = timing {
        cols.time = Timing::decode(stream, &cols.keys, bytes)?;
    }
    if bytes.at != bytes.bytes.len() || table.len() > 2 * cols.frames {
        return Err(BAD);
    }
    let mut coder = Coder::new(Some(motion))?;
    let (mut x, mut y) = (Axis::default(), Axis::default());
    let (mut last_x, mut last_y) = (0, 0);
    cols.x.reserve(cols.frames);
    cols.y.reserve(cols.frames);
    for _ in 0..cols.frames {
        let a = table[x.step(y, &mut coder, 0, table.len())?];
        let b = table[y.step(x, &mut coder, 0, table.len())?];
        cols.x.push(a - last_x);
        cols.y.push(b - last_y);
        (last_x, last_y) = (a, b);
    }
    coder.finish()?;
    Ok(cols)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(bytes: &mut Bytes, motion: &[u8]) -> Result<Columns, ReplayError> {
        super::read(bytes, motion, None)
    }

    #[test]
    fn exact_ranks_even_when_different_values_share_a_cell() {
        for text in ["1|0|1|0,2|2|3|1,", "1|0|1|0,2|2|1000000|1,", "1|-3|-3|0,"] {
            let mut cols = split(text.as_bytes()).unwrap();
            let table = index(&mut cols).unwrap();
            if cols.frames == 1 {
                assert_eq!(table, [-3]);
            } else {
                assert_eq!(table.len(), 4);
                assert_eq!(cols.x, [0, 2]);
                assert_eq!(cols.y, [1, 3]);
            }
        }
    }

    #[test]
    fn motion_is_canonical_and_truncation_is_rejected() {
        let text = b"1|-1|4|0,1|0|4|1,1|4|-1|2,1|0|0|0,1|0|4|0,";
        let (tag, data) = compress(split(text).unwrap(), &mut vec![], text, false).unwrap();
        assert_eq!(tag, MIXED);
        let (meta, motion) = open(&data).unwrap();
        assert_eq!(motion, &[108, 49, 154, 126, 187, 167, 15]);
        let decode = |s: &[u8]| {
            read(
                &mut Bytes {
                    bytes: &meta,
                    at: 0,
                },
                s,
            )
        };
        assert_eq!(decode(motion).unwrap().text().unwrap(), text);
        for n in 0..motion.len() {
            assert!(decode(&motion[..n]).is_err());
        }
        let mut extra = motion.to_vec();
        extra.push(0);
        assert!(decode(&extra).is_err());
        for i in 0..data.len() {
            let mut damaged = data.clone();
            damaged[i] ^= 1;
            assert!(open(&damaged).is_err());
        }
    }

    #[test]
    fn rejects_invalid_lengths_ranks_and_tables() {
        let mut bad = vec![1, 0];
        put_varint(&mut bad, ranks::MAX_FRAMES as u64 + 1);
        assert!(matches!(
            read(&mut Bytes { bytes: &bad, at: 0 }, &[0; 4]),
            Err(ReplayError::TooLarge)
        ));
        // A one-element table cannot supply rank one.
        let mut encoder = Coder::new(None).unwrap();
        encoder.value(1, [0; 3]).unwrap();
        let motion = encoder.finish().unwrap();
        let meta = [1, 0, 1, 1, 0, 2, 0, 0];
        let decode = |s: &[u8]| {
            read(
                &mut Bytes {
                    bytes: &meta,
                    at: 0,
                },
                s,
            )
        };
        assert!(decode(&motion).is_err());
        assert!(decode(&[255; 64]).is_err());
        assert!(read(
            &mut Bytes {
                bytes: &[2, 0, 0],
                at: 0
            },
            &[0; 4]
        )
        .is_err());
        let mut data = vec![255; 8];
        let digest = Sha256::digest(&data);
        data.extend_from_slice(&digest[..CHECKSUM]);
        assert!(open(&data).is_err());
    }

    #[test]
    fn timing_matches_reference_and_rejects_bad_escapes() {
        let keys = [0, 0, 1, 1, 0, 0, 0, 2, 2, 2, 2, 0, 0, 0];
        let time = [17, 16, 6, 11, 0, 30, 31, 32, 16, 17, 6, 11, 999, -12345];
        let mut escapes = vec![];
        let stream = Timing::encode(&time, &keys, &mut escapes).unwrap();
        // Fixed vector from the independent Python prototype.
        assert_eq!(
            stream,
            [140, 12, 176, 123, 255, 94, 100, 155, 227, 172, 211, 192]
        );
        let decode = |s: &[u8], bytes: &[u8]| Timing::decode(s, &keys, &mut Bytes { bytes, at: 0 });
        assert_eq!(decode(&stream, &escapes).unwrap(), time);
        for n in 0..stream.len() {
            assert!(decode(&stream[..n], &escapes).is_err());
        }
        for n in 0..escapes.len() {
            assert!(decode(&stream, &escapes[..n]).is_err());
        }
        escapes[0] = 0;
        assert!(decode(&stream, &escapes).is_err());
    }

    #[test]
    fn timing_boundaries_require_two_complete_streams() {
        for len in [0u32, 1, 3, 5, u32::MAX] {
            let mut data = len.to_le_bytes().to_vec();
            data.extend([0; 8]);
            assert!(split_streams(&data).is_err());
        }
        assert!(split_streams(&[4, 0, 0]).is_err());
    }
}
