// Ritsu server replay codec (ritsuniverse/ritsu-server), shared ORR wire format.
//! Compact, lossless storage for `.osr` replays (the ORR format).
//!
//! An `.osr` is a small header, the cursor frames as text compressed with LZMA, and for
//! osu!lazer exports a trailing score blob. Only the frames are re-modelled: the text is split
//! into columns (time, x, y, keys), numbers become varints (x and y as deltas of fixed-point
//! integers) and the result is compressed again. The header and the trailing bytes are kept
//! byte for byte, so nothing of the replay is lost. Anything that does not fit the model, and
//! any replay with an unusual layout, is stored as the original bytes.
//!
//! Blob layout: the first byte is the format version. `0` is the original `.osr` as it came.
//! `1` and `2` are the column buffer compressed with zstd and with LZMA.
//! `3` uses LZMA with a sorted coordinate table before the columns and predicted
//! index movements in place of fixed-point steps. See [ranks].
//! `4` separates predicted positions from LZMA metadata. See [mixed].
//! `5` additionally codes intervals using timing and key history.
//! New writes choose between versions 0, 1, 4 and 5. Versions 2 and 3 remain readable.
//!
//! [`unpack`] rebuilds a normal `.osr` whose frame text equals the original one. Its LZMA stream
//! is written again, so the file itself is not byte for byte the original.

mod mixed;
mod ranks;

use std::io::{self, Cursor, Read, Write};

#[cfg(test)]
mod tests;

/// The most a frame text, or a column buffer, may expand to. A small file that unpacks to
/// gigabytes is refused at this size.
pub const MAX_UNPACKED: usize = 64 * 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum ReplayError {
    /// Not a readable `.osr` (or a damaged blob).
    Malformed(&'static str),
    /// Unpacking would pass [`MAX_UNPACKED`].
    TooLarge,
}

const RAW: u8 = 0;
const ZSTD: u8 = 1;
const LZMA: u8 = 2;
const INDEXED: u8 = 3;
const MIXED: u8 = 4;
const TIMED: u8 = 5;

/// The positions and parts of an `.osr`, borrowed from it.
struct Parsed<'a> {
    /// Everything before the length of the compressed frames.
    header: &'a [u8],
    /// The compressed frames.
    data: &'a [u8],
    /// Everything after them: the online id, lazer's score info, anything else.
    tail: &'a [u8],
    beatmap_md5: &'a [u8],
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], ReplayError> {
        let end = self
            .at
            .checked_add(count)
            .filter(|end| *end <= self.bytes.len())
            .ok_or(ReplayError::Malformed("replay is cut short"))?;
        let part = &self.bytes[self.at..end];
        self.at = end;
        Ok(part)
    }

    /// An osu! string: `0x00` for none, or `0x0b`, a ULEB128 length and the bytes.
    fn string(&mut self) -> Result<&'a [u8], ReplayError> {
        match self.take(1)?[0] {
            0x00 => Ok(&[]),
            0x0b => {
                let mut length = 0usize;
                for shift in (0..35).step_by(7) {
                    let byte = self.take(1)?[0];
                    length |= usize::from(byte & 0x7f) << shift;
                    if byte & 0x80 == 0 {
                        return self.take(length);
                    }
                }
                Err(ReplayError::Malformed("string length is too long"))
            }
            _ => Err(ReplayError::Malformed("bad string marker")),
        }
    }
}

fn parse(osr: &[u8]) -> Result<Parsed<'_>, ReplayError> {
    let mut reader = Reader { bytes: osr, at: 0 };
    reader.take(1 + 4)?; // ruleset, version
    let beatmap_md5 = reader.string()?;
    reader.string()?; // player
    reader.string()?; // replay hash
    reader.take(6 * 2 + 4 + 2 + 1 + 4)?; // counts, score, combo, perfect, mods
    reader.string()?; // life bar
    reader.take(8)?; // time
    let header_end = reader.at;
    let length = i32::from_le_bytes(reader.take(4)?.try_into().unwrap());
    let length = usize::try_from(length).map_err(|_| ReplayError::Malformed("negative length"))?;
    let data = reader.take(length)?;
    Ok(Parsed {
        header: &osr[..header_end],
        data,
        tail: &osr[reader.at..],
        beatmap_md5,
    })
}

/// The MD5 of the beatmap difficulty the replay was played on, lower-cased.
pub fn beatmap_md5(osr: &[u8]) -> Result<String, ReplayError> {
    let md5 = parse(osr)?.beatmap_md5;
    let md5 = std::str::from_utf8(md5).map_err(|_| ReplayError::Malformed("bad beatmap hash"))?;
    if md5.len() != 32 || !md5.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(ReplayError::Malformed("bad beatmap hash"));
    }
    Ok(md5.to_ascii_lowercase())
}

/// A writer that stops with an error past [`MAX_UNPACKED`].
struct Capped(Vec<u8>);

impl Write for Capped {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.0.len() + bytes.len() > MAX_UNPACKED {
            return Err(io::Error::other("unpacked data passes the cap"));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The frame text inside an `.osr`'s LZMA stream.
pub(crate) fn decode_frames(data: &[u8]) -> Result<Vec<u8>, ReplayError> {
    // The header says the unpacked size; refuse an absurd one before decoding anything.
    if data.len() >= 13 {
        let size = u64::from_le_bytes(data[5..13].try_into().unwrap());
        if size != u64::MAX && size > MAX_UNPACKED as u64 {
            return Err(ReplayError::TooLarge);
        }
    }
    let mut out = Capped(Vec::new());
    let options = lzma_rs::decompress::Options {
        unpacked_size: lzma_rs::decompress::UnpackedSize::ReadFromHeader,
        memlimit: Some(MAX_UNPACKED),
        allow_incomplete: false,
    };
    match lzma_rs::lzma_decompress_with_options(&mut Cursor::new(data), &mut out, &options) {
        Ok(()) => Ok(out.0),
        Err(_) if out.0.len() + 1 > MAX_UNPACKED || out.0.len() == MAX_UNPACKED => {
            Err(ReplayError::TooLarge)
        }
        Err(_) => Err(ReplayError::Malformed("frames are not valid LZMA")),
    }
}

/// An `.osr` LZMA stream for the frame text, as osu! writes it: a header with the real size.
pub(crate) fn encode_frames(text: &[u8]) -> Result<Vec<u8>, ReplayError> {
    let options = xz2::stream::LzmaOptions::new_preset(6)
        .map_err(|_| ReplayError::Malformed("cannot set up LZMA"))?;
    let stream = xz2::stream::Stream::new_lzma_encoder(&options)
        .map_err(|_| ReplayError::Malformed("cannot set up LZMA"))?;
    let mut encoder = xz2::write::XzEncoder::new_stream(Vec::new(), stream);
    encoder
        .write_all(text)
        .map_err(|_| ReplayError::Malformed("cannot compress the frames"))?;
    let mut data = encoder
        .finish()
        .map_err(|_| ReplayError::Malformed("cannot compress the frames"))?;
    // liblzma leaves the size unknown and ends the stream with a marker. Readers that are given
    // the size stop there, as they do with osu!'s own files.
    data[5..13].copy_from_slice(&(text.len() as u64).to_le_bytes());
    Ok(data)
}

fn put_varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push((value & 0x7f) as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn zigzag(value: i64) -> u64 {
    ((value << 1) ^ (value >> 63)) as u64
}

fn unzigzag(value: u64) -> i64 {
    ((value >> 1) as i64) ^ -((value & 1) as i64)
}

struct Bytes<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], ReplayError> {
        let end = self
            .at
            .checked_add(count)
            .filter(|end| *end <= self.bytes.len())
            .ok_or(ReplayError::Malformed("blob is cut short"))?;
        let part = &self.bytes[self.at..end];
        self.at = end;
        Ok(part)
    }

    fn varint(&mut self) -> Result<u64, ReplayError> {
        let mut value = 0u64;
        for shift in (0..70).step_by(7) {
            let byte = self.take(1)?[0];
            value |= u64::from(byte & 0x7f)
                .checked_shl(shift)
                .ok_or(ReplayError::Malformed("varint is too long"))?;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(ReplayError::Malformed("varint is too long"))
    }

    fn signed(&mut self) -> Result<i64, ReplayError> {
        self.varint().map(unzigzag)
    }

    fn length(&mut self) -> Result<usize, ReplayError> {
        usize::try_from(self.varint()?).map_err(|_| ReplayError::Malformed("length is too big"))
    }
}

/// An integer as it was written: `-?(0|[1-9][0-9]*)`.
fn canonical_int(text: &str) -> Option<i64> {
    let value: i64 = text.parse().ok()?;
    (value.to_string() == text).then_some(value)
}

/// A decimal as the game writes a float: no exponent, no trailing zero, no `-0`. Returns the
/// value times `10^scale` when the text can be rebuilt from it exactly.
fn canonical_decimal(text: &str, scale: u32) -> Option<i64> {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let plain = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if whole.is_empty()
        || !plain(whole)
        || !plain(fraction)
        || (whole.len() > 1 && whole.starts_with('0'))
        || fraction.len() > scale as usize
        || fraction.ends_with('0')
        || (digits.contains('.') && fraction.is_empty())
    {
        return None;
    }
    let mut value: i64 = whole.parse().ok()?;
    for _ in 0..scale {
        value = value.checked_mul(10)?;
    }
    if !fraction.is_empty() {
        let tail: i64 = fraction.parse().ok()?;
        value = value.checked_add(tail.checked_mul(10i64.pow(scale - fraction.len() as u32))?)?;
    }
    if value >= LIMIT {
        return None;
    }
    if negative {
        if value == 0 {
            return None;
        }
        value = -value;
    }
    Some(value)
}

/// How many decimals a canonical decimal text has, or `None` when it is not one at any scale.
fn decimals(text: &str) -> Option<u32> {
    let places = text
        .split_once('.')
        .map_or(0, |(_, fraction)| fraction.len());
    (places <= MAX_SCALE as usize)
        .then(|| canonical_decimal(text, places as u32).map(|_| places as u32))
        .flatten()
}

fn format_decimal(value: i64, scale: u32) -> String {
    let divisor = 10u64.pow(scale);
    let magnitude = value.unsigned_abs();
    let (whole, fraction) = (magnitude / divisor, magnitude % divisor);
    let sign = if value < 0 { "-" } else { "" };
    if fraction == 0 {
        return format!("{sign}{whole}");
    }
    let fraction = format!("{fraction:0width$}", width = scale as usize);
    format!("{sign}{whole}.{}", fraction.trim_end_matches('0'))
}

/// The most decimals a position may have to be stored as a fixed-point number.
const MAX_SCALE: u32 = 9;

/// The model of one replay's frames: four columns and the texts that did not fit them.
struct Columns {
    frames: usize,
    trailing_comma: bool,
    scale: u32,
    time: Vec<i64>,
    /// Each x is stored as the step from the previous x that fitted the model.
    x: Vec<i64>,
    y: Vec<i64>,
    keys: Vec<i64>,
    /// (frame, field, text) for each field the columns cannot rebuild exactly, in order. Its
    /// column holds a zero and does not take part in the steps.
    exceptions: Vec<(usize, u8, String)>,
}

/// Splits frame text into columns, or `None` when it is not `time|x|y|keys` frames.
fn split(text: &[u8]) -> Option<Columns> {
    let text = std::str::from_utf8(text).ok()?;
    let (body, trailing_comma) = match text.strip_suffix(',') {
        Some(body) => (body, true),
        None => (text, false),
    };
    if body.is_empty() {
        return None;
    }
    let rows: Vec<[&str; 4]> = body
        .split(',')
        .map(|frame| {
            let mut fields = frame.split('|');
            let row = [
                fields.next()?,
                fields.next()?,
                fields.next()?,
                fields.next()?,
            ];
            fields.next().is_none().then_some(row)
        })
        .collect::<Option<_>>()?;

    let scale = rows
        .iter()
        .flat_map(|row| [row[1], row[2]])
        .filter_map(decimals)
        .max()
        .unwrap_or(0);
    let mut columns = Columns {
        frames: rows.len(),
        trailing_comma,
        scale,
        time: Vec::with_capacity(rows.len()),
        x: Vec::with_capacity(rows.len()),
        y: Vec::with_capacity(rows.len()),
        keys: Vec::with_capacity(rows.len()),
        exceptions: Vec::new(),
    };
    let (mut last_x, mut last_y) = (0i64, 0i64);
    for (frame, row) in rows.iter().enumerate() {
        match canonical_int(row[0]).filter(|value| value.unsigned_abs() < LIMIT as u64) {
            Some(value) => columns.time.push(value),
            None => {
                columns.time.push(0);
                columns.exceptions.push((frame, 0, row[0].to_owned()));
            }
        }
        match canonical_decimal(row[1], scale) {
            Some(value) => {
                columns.x.push(value - last_x);
                last_x = value;
            }
            None => {
                columns.x.push(0);
                columns.exceptions.push((frame, 1, row[1].to_owned()));
            }
        }
        match canonical_decimal(row[2], scale) {
            Some(value) => {
                columns.y.push(value - last_y);
                last_y = value;
            }
            None => {
                columns.y.push(0);
                columns.exceptions.push((frame, 2, row[2].to_owned()));
            }
        }
        match canonical_int(row[3]).filter(|value| value.unsigned_abs() < LIMIT as u64) {
            Some(value) => columns.keys.push(value),
            None => {
                columns.keys.push(0);
                columns.exceptions.push((frame, 3, row[3].to_owned()));
            }
        }
    }
    Some(columns)
}

/// Numbers beyond this are kept as text, so steps between them cannot overflow.
const LIMIT: i64 = 1 << 60;

enum Layout {
    Inline,
    Motion,
    MotionAndTime,
}

impl Columns {
    /// The frame text these columns stand for.
    fn text(&self) -> Result<Vec<u8>, ReplayError> {
        let overflow = || ReplayError::Malformed("position overflows");
        let mut exceptions = self.exceptions.iter().peekable();
        let mut out = String::new();
        let (mut x, mut y) = (0i64, 0i64);
        for frame in 0..self.frames {
            if frame > 0 {
                out.push(',');
            }
            for field in 0..4u8 {
                if field > 0 {
                    out.push('|');
                }
                if let Some((_, _, raw)) =
                    exceptions.next_if(|(at, kind, _)| *at == frame && *kind == field)
                {
                    out.push_str(raw);
                    continue;
                }
                match field {
                    0 => out.push_str(&self.time[frame].to_string()),
                    1 => {
                        x = x.checked_add(self.x[frame]).ok_or_else(overflow)?;
                        out.push_str(&format_decimal(x, self.scale));
                    }
                    2 => {
                        y = y.checked_add(self.y[frame]).ok_or_else(overflow)?;
                        out.push_str(&format_decimal(y, self.scale));
                    }
                    _ => out.push_str(&self.keys[frame].to_string()),
                }
            }
            if out.len() > MAX_UNPACKED {
                return Err(ReplayError::TooLarge);
            }
        }
        if self.trailing_comma {
            if out.len() == MAX_UNPACKED {
                return Err(ReplayError::TooLarge);
            }
            out.push(',');
        }
        Ok(out.into_bytes())
    }

    fn write(&self, out: &mut Vec<u8>) {
        put_varint(out, self.frames as u64);
        out.push(u8::from(self.trailing_comma));
        out.push(self.scale as u8);
        for column in [&self.time, &self.x, &self.y, &self.keys] {
            for value in column {
                put_varint(out, zigzag(*value));
            }
        }
        put_varint(out, self.exceptions.len() as u64);
        for (frame, field, text) in &self.exceptions {
            put_varint(out, *frame as u64);
            out.push(*field);
            put_varint(out, text.len() as u64);
            out.extend_from_slice(text.as_bytes());
        }
    }

    fn read(bytes: &mut Bytes) -> Result<Self, ReplayError> {
        Self::read_columns(bytes, Layout::Inline)
    }

    fn read_columns(bytes: &mut Bytes, layout: Layout) -> Result<Self, ReplayError> {
        let inline_positions = matches!(layout, Layout::Inline);
        let frames = bytes.length()?;
        if !inline_positions && frames > ranks::MAX_FRAMES {
            return Err(ReplayError::TooLarge);
        }
        let fields = match layout {
            Layout::Inline => 4,
            Layout::Motion => 2,
            Layout::MotionAndTime => 1,
        };
        if frames.saturating_mul(fields) > bytes.bytes.len() - bytes.at {
            return Err(ReplayError::Malformed("more frames than data"));
        }
        let trailing_comma = bytes.take(1)?[0] == 1;
        let scale = u32::from(bytes.take(1)?[0]);
        if scale > MAX_SCALE {
            return Err(ReplayError::Malformed("bad scale"));
        }
        let column = |bytes: &mut Bytes| -> Result<Vec<i64>, ReplayError> {
            (0..frames).map(|_| bytes.signed()).collect()
        };
        let time = if matches!(layout, Layout::MotionAndTime) {
            Vec::new()
        } else {
            column(bytes)?
        };
        let (x, y) = if inline_positions {
            (column(bytes)?, column(bytes)?)
        } else {
            (vec![], vec![])
        };
        let keys = column(bytes)?;
        let count = bytes.length()?;
        let mut exceptions: Vec<(usize, u8, String)> = Vec::new();
        for _ in 0..count {
            let frame = bytes.length()?;
            let field = bytes.take(1)?[0];
            let length = bytes.length()?;
            let text = std::str::from_utf8(bytes.take(length)?)
                .map_err(|_| ReplayError::Malformed("bad exception text"))?
                .to_owned();
            let in_order = exceptions
                .last()
                .is_none_or(|(last, kind, _)| (*last, *kind) < (frame, field));
            if frame >= frames || field > 3 || !in_order {
                return Err(ReplayError::Malformed("bad exception"));
            }
            exceptions.push((frame, field, text));
        }
        Ok(Self {
            frames,
            trailing_comma,
            scale,
            time,
            x,
            y,
            keys,
            exceptions,
        })
    }
}

fn zstd_pack(buffer: &[u8]) -> Option<Vec<u8>> {
    zstd::bulk::compress(buffer, 19).ok()
}

/// liblzma's "extreme" flag for a preset: slower, a little smaller.
const LZMA_PRESET_EXTREME: u32 = 0x8000_0000;

#[cfg(test)]
fn lzma_pack(buffer: &[u8]) -> Option<Vec<u8>> {
    let options = xz2::stream::LzmaOptions::new_preset(9 | LZMA_PRESET_EXTREME).ok()?;
    let stream = xz2::stream::Stream::new_lzma_encoder(&options).ok()?;
    let mut encoder = xz2::write::XzEncoder::new_stream(Vec::new(), stream);
    encoder.write_all(buffer).ok()?;
    encoder.finish().ok()
}

/// Reads at most the cap from a decoder, and says whether there was more.
fn read_capped(reader: impl Read) -> Result<Vec<u8>, ReplayError> {
    let mut out = Vec::new();
    reader
        .take(MAX_UNPACKED as u64 + 1)
        .read_to_end(&mut out)
        .map_err(|_| ReplayError::Malformed("blob is not valid compressed data"))?;
    if out.len() > MAX_UNPACKED {
        return Err(ReplayError::TooLarge);
    }
    Ok(out)
}

fn unzstd(data: &[u8]) -> Result<Vec<u8>, ReplayError> {
    let decoder = zstd::stream::read::Decoder::new(data)
        .map_err(|_| ReplayError::Malformed("blob is not valid compressed data"))?;
    read_capped(decoder)
}

fn unlzma(data: &[u8]) -> Result<Vec<u8>, ReplayError> {
    let stream = xz2::stream::Stream::new_lzma_decoder(MAX_UNPACKED as u64 * 4)
        .map_err(|_| ReplayError::Malformed("cannot set up LZMA"))?;
    read_capped(xz2::read::XzDecoder::new_stream(data, stream))
}

/// Compresses an `.osr` for storage. A replay that cannot be read at all is an error; one whose
/// frames do not fit the model is stored as it came.
pub fn pack(osr: &[u8]) -> Result<Vec<u8>, ReplayError> {
    pack_candidates(osr, |columns, buffer, text| {
        mixed::compress(columns, buffer, text, true).map_or((MIXED, None), |(v, b)| (v, Some(b)))
    })
}

// Keep the old selection policy for reproducible before/after measurements only.
#[cfg(test)]
fn legacy_pack(osr: &[u8]) -> Result<Vec<u8>, ReplayError> {
    pack_candidates(osr, |columns, buffer, text| {
        let prefix = buffer.len();
        columns.write(buffer);
        let plain = lzma_pack(buffer);
        buffer.truncate(prefix);
        let indexed = ranks::compress(columns, buffer, text);
        match (plain, indexed) {
            (Some(p), Some(i)) if p.len() <= i.len() => (LZMA, Some(p)),
            (_, Some(i)) => (INDEXED, Some(i)),
            (p, None) => (LZMA, p),
        }
    })
}

fn pack_candidates(
    osr: &[u8],
    candidate: impl FnOnce(Columns, &mut Vec<u8>, &[u8]) -> (u8, Option<Vec<u8>>),
) -> Result<Vec<u8>, ReplayError> {
    let parsed = parse(osr)?;
    let raw = || {
        let mut blob = Vec::with_capacity(osr.len() + 1);
        blob.push(RAW);
        blob.extend_from_slice(osr);
        blob
    };
    if parsed.data.is_empty() {
        return Ok(raw());
    }
    let text = decode_frames(parsed.data)?;
    let Some(columns) = split(&text) else {
        return Ok(raw());
    };
    // The model must give the same text back, or the replay is stored as it came.
    if columns.text().ok().as_deref() != Some(text.as_slice()) {
        return Ok(raw());
    }

    let mut buffer = Vec::new();
    put_varint(&mut buffer, parsed.header.len() as u64);
    buffer.extend_from_slice(parsed.header);
    put_varint(&mut buffer, parsed.tail.len() as u64);
    buffer.extend_from_slice(parsed.tail);
    let prefix = buffer.len();
    columns.write(&mut buffer);

    if buffer.len() > MAX_UNPACKED {
        return Ok(raw());
    }
    let standard = zstd_pack(&buffer);
    buffer.truncate(prefix);
    let alternative = candidate(columns, &mut buffer, &text);
    let best = [(ZSTD, standard), alternative]
        .into_iter()
        .filter_map(|(version, data)| data.map(|data| (version, data)))
        .min_by_key(|(_, data)| data.len());
    match best {
        Some((version, data)) if data.len() + 1 < osr.len() + 1 => {
            let mut blob = Vec::with_capacity(data.len() + 1);
            blob.push(version);
            blob.extend_from_slice(&data);
            Ok(blob)
        }
        _ => Ok(raw()),
    }
}

/// Playback consumes the original frame text directly. Only OSR export needs LZMA.
pub(crate) enum Decoded<'a> {
    Raw(&'a [u8]),
    Parts {
        header: Vec<u8>,
        text: Vec<u8>,
        tail: Vec<u8>,
    },
}

pub(crate) fn decode(blob: &[u8]) -> Result<Decoded<'_>, ReplayError> {
    let (&version, data) = blob
        .split_first()
        .ok_or(ReplayError::Malformed("empty blob"))?;
    let (buffer, motion) = match version {
        RAW => return Ok(Decoded::Raw(data)),
        ZSTD => (unzstd(data)?, None),
        LZMA | INDEXED => (unlzma(data)?, None),
        MIXED | TIMED => {
            let (buf, motion) = mixed::open(data)?;
            (buf, Some(motion))
        }
        _ => return Err(ReplayError::Malformed("unknown format version")),
    };
    let mut bytes = Bytes {
        bytes: &buffer,
        at: 0,
    };
    let header_length = bytes.length()?;
    let header = bytes.take(header_length)?;
    let tail_length = bytes.length()?;
    let tail = bytes.take(tail_length)?;
    let columns = if let Some(motion) = motion {
        mixed::read_streams(&mut bytes, motion, version)?
    } else if version == INDEXED {
        ranks::read(&mut bytes)?
    } else {
        Columns::read(&mut bytes)?
    };
    Ok(Decoded::Parts {
        header: header.to_vec(),
        text: columns.text()?,
        tail: tail.to_vec(),
    })
}

/// Rebuilds an `.osr` from a stored blob.
pub fn unpack(blob: &[u8]) -> Result<Vec<u8>, ReplayError> {
    let (header, text, tail) = match decode(blob)? {
        Decoded::Raw(data) => return Ok(data.to_vec()),
        Decoded::Parts { header, text, tail } => (header, text, tail),
    };
    let frames = encode_frames(&text)?;

    let mut osr = Vec::with_capacity(header.len() + 4 + frames.len() + tail.len());
    osr.extend_from_slice(&header);
    osr.extend_from_slice(&(frames.len() as i32).to_le_bytes());
    osr.extend_from_slice(&frames);
    osr.extend_from_slice(&tail);
    Ok(osr)
}

/// The frame text of an `.osr`, for comparing replays after a round trip.
#[cfg(test)]
pub(crate) fn frame_text(osr: &[u8]) -> Result<Vec<u8>, ReplayError> {
    decode_frames(parse(osr)?.data)
}
