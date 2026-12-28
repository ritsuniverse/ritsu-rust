//! Sorted, exact coordinates shared by both axes of a single replay.
use super::*;

#[cfg(test)]
fn positions(steps: &[i64]) -> impl Iterator<Item = i64> + '_ {
    steps.iter().scan(0, |p, &step| {
        *p += step;
        Some(*p)
    })
}

// Bound the extra sort and the decoder's table allocation to 16 MiB.
pub(super) const MAX_FRAMES: usize = 1 << 20;

#[cfg(test)]
fn index(columns: &mut Columns, out: &mut Vec<u8>) -> Option<()> {
    if columns.frames > MAX_FRAMES {
        return None;
    }
    // One exact alphabet for both axes. Exceptions repeat the previous
    // position in split(), so they require no special case here.
    let mut table: Vec<_> = positions(&columns.x).chain(positions(&columns.y)).collect();
    table.sort_unstable();
    table.dedup();
    put_varint(out, table.len() as u64);
    let mut last = 0;
    for &value in &table {
        put_varint(out, zigzag(value - last));
        last = value;
    }
    for axis in [&mut columns.x, &mut columns.y] {
        let (mut value, mut rank, mut previous) = (0, 0, 0);
        for step in axis {
            value += *step;
            let next = table.binary_search(&value).ok()? as i64;
            // Subtract 75% of the previous movement, truncating towards zero.
            let movement = next - rank;
            *step = movement - previous * 3 / 4;
            previous = movement;
            rank = next;
        }
    }
    Some(())
}

pub(super) fn table(bytes: &mut Bytes) -> Result<Vec<i64>, ReplayError> {
    let count = bytes.length()?;
    if count == 0 || count > 2 * MAX_FRAMES || count > bytes.bytes.len() - bytes.at {
        return Err(ReplayError::Malformed("short table"));
    }
    let mut last = 0i64;
    (0..count)
        .map(|_| {
            last = last
                .checked_add(bytes.signed()?)
                .filter(|v| v.unsigned_abs() < LIMIT as u64)
                .ok_or(ReplayError::Malformed("bad position"))?;
            Ok(last)
        })
        .collect()
}

fn restore(columns: &mut Columns, table: &[i64]) -> Result<(), ReplayError> {
    for axis in [&mut columns.x, &mut columns.y] {
        let (mut last, mut rank, mut previous) = (0, 0i64, 0i64);
        for step in axis {
            let bad = || ReplayError::Malformed("bad rank");
            previous = step
                .checked_add(previous.checked_mul(3).ok_or_else(bad)? / 4)
                .ok_or_else(bad)?;
            rank = rank.checked_add(previous).ok_or_else(bad)?;
            let value = *table
                .get(usize::try_from(rank).map_err(|_| bad())?)
                .ok_or_else(bad)?;
            *step = value - last;
            last = value;
        }
    }
    Ok(())
}

pub(super) fn read(bytes: &mut Bytes) -> Result<Columns, ReplayError> {
    let values = table(bytes)?;
    let mut peek = Bytes {
        bytes: bytes.bytes,
        at: bytes.at,
    };
    if peek.length()? > MAX_FRAMES {
        return Err(ReplayError::TooLarge);
    }
    let mut cols = Columns::read(bytes)?;
    if bytes.at != bytes.bytes.len() || values.len() > 2 * cols.frames {
        return Err(ReplayError::Malformed("invalid indexed columns"));
    }
    restore(&mut cols, &values)?;
    Ok(cols)
}

#[cfg(test)]
pub(super) fn compress(mut columns: Columns, buffer: &mut Vec<u8>, text: &[u8]) -> Option<Vec<u8>> {
    let start = buffer.len();
    index(&mut columns, buffer)?;
    columns.write(buffer);
    if buffer.len() > MAX_UNPACKED {
        return None;
    }
    drop(columns);
    // Verify the exact inverse, including raw exceptions, before accepting the model.
    let mut bytes = Bytes {
        bytes: buffer,
        at: start,
    };
    if read(&mut bytes).ok()?.text().ok()? != text {
        return None;
    }
    compress_buffer(buffer)
}

pub(super) fn compress_buffer(buffer: &[u8]) -> Option<Vec<u8>> {
    let mut options = xz2::stream::LzmaOptions::new_preset(6 | LZMA_PRESET_EXTREME).ok()?;
    options
        .dict_size(1 << 20)
        .position_bits(0)
        .literal_context_bits(4);
    let stream = xz2::stream::Stream::new_lzma_encoder(&options).ok()?;
    let mut encoder = xz2::write::XzEncoder::new_stream(Vec::new(), stream);
    encoder.write_all(buffer).ok()?;
    encoder.finish().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_broken_tables_and_invalid_movements() {
        let mut cols = split(b"1|2|3|4,1|4|5|6,").unwrap();
        let mut buffer = Vec::new();
        index(&mut cols, &mut buffer).unwrap();
        cols.write(&mut buffer);
        for end in 0..buffer.len() {
            assert!(read(&mut Bytes {
                bytes: &buffer[..end],
                at: 0
            })
            .is_err());
        }
        for value in [i64::MIN, -1, 4, i64::MAX] {
            cols.x[0] = value;
            assert!(restore(&mut cols, &[2, 3, 4, 5]).is_err());
        }
        assert!(unpack(&[INDEXED, 1, 2, 3]).is_err());
    }
}
