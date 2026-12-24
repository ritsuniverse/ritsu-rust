//! Offline comparison on trusted local replays only. No wire format changes.
//! The model is fixed for a run. One byte for a hypothetical tag and four
//! bytes for the compressed metadata length are included in each estimate.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Model {
    Context,
    Matrix,
    Kalman,
    Cubic,
    Wavelet,
    Mix,
    Neural,
    Grid,
    GridMix,
    Compact,
    CompactMix,
}

struct Coder<'a> {
    lo: u32,
    hi: u32,
    cur: u32,
    input: Option<&'a [u8]>,
    output: Vec<u8>,
    counts: Vec<[u32; 2]>,
}
impl<'a> Coder<'a> {
    fn new(mut input: Option<&'a [u8]>, mix: bool) -> Self {
        let cur = input.as_mut().map_or(0, |s| {
            let v = u32::from_be_bytes(s[..4].try_into().unwrap());
            *s = &s[4..];
            v
        });
        Self {
            lo: 0,
            hi: u32::MAX,
            cur,
            input,
            output: vec![],
            counts: vec![[1, 1]; if mix { 16384 } else { 4096 }],
        }
    }
    // Binary arithmetic coding. Mixed contexts use a weighted average
    // of three probability estimates, each trained online.
    fn bit(&mut self, keys: &[usize], target: bool) -> u32 {
        let span = u64::from(self.hi) - u64::from(self.lo) + 1;
        let width = if keys.len() == 1 {
            let [a, b] = self.counts[keys[0]];
            span * a as u64 / (a + b) as u64
        } else {
            let mut sum = 0u64;
            for (&key, weight) in keys.iter().zip([2, 1, 1]) {
                let [a, b] = self.counts[key];
                sum += weight * (a as u64 * 65536 / (a + b) as u64);
            }
            span * sum / (4 * 65536)
        };
        // Clamp both subintervals to at least one code point.
        assert!(span >= 2);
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
                self.cur = (self.cur << 8) | s[0] as u32;
                *s = &s[1..];
            } else {
                self.output.push((self.lo >> 24) as u8);
            }
            self.lo <<= 8;
            self.hi = (self.hi << 8) | 255;
        }
        u32::from(one)
    }
    fn value(&mut self, v: i32, ctx: usize, extra: Option<[usize; 2]>) -> i32 {
        let len = bits(v);
        let mut n = 0;
        let mut flag = |i: usize, b: bool| {
            let k = ctx * 64 + i;
            if let Some([l, r]) = extra {
                self.bit(&[k, 4096 + l * 64 + i, 8192 + r * 64 + i], b)
            } else {
                self.bit(&[k], b)
            }
        };
        while flag(n, n < len) != 0 {
            n += 1;
            assert!(n <= 30);
        }
        if n == 0 {
            return 0;
        }
        let neg = flag(32 + n.min(7), v < 0) != 0;
        let mut x = 1;
        for i in (0..n - 1).rev() {
            x = x * 2 + self.bit(&[2560 + n * 32 + i], (v.unsigned_abs() >> i) & 1 != 0) as i32;
        }
        if neg {
            -x
        } else {
            x
        }
    }
}
fn bits(x: i32) -> usize {
    (32 - x.unsigned_abs().leading_zeros()) as usize
}

// Reversible integer lifting. Split even samples and code details, recursively.
// Cubic interpolates between anchors with Bezier controls from centered tangents.
// The wavelet is CDF 5/3 with symmetric extension.
fn transform(x: &mut [i32], cubic: bool, inverse: bool, depth: u32) {
    if x.len() < 4 || depth == 0 {
        return;
    }
    let n = x.len().div_ceil(2);
    let mut a: Vec<_> = if inverse {
        x[..n].to_vec()
    } else {
        x.iter().step_by(2).copied().collect()
    };
    let mut d: Vec<_> = if inverse {
        x[n..].to_vec()
    } else {
        x.iter().skip(1).step_by(2).copied().collect()
    };
    let update = |a: &mut [i32], d: &[i32], sign: i32| {
        if !cubic {
            for (i, val) in a.iter_mut().enumerate() {
                *val += sign * ((d[i.saturating_sub(1)] + d[i.min(d.len() - 1)] + 2) >> 2);
            }
        }
    };
    if inverse {
        transform(&mut a, cubic, true, depth - 1);
        update(&mut a, &d, -1);
    }
    for (i, v) in d.iter_mut().enumerate() {
        let left = a[i];
        let right = a[(i + 1).min(n - 1)];
        let pred = if cubic {
            (9 * (left + right) - a[i.saturating_sub(1)] - a[(i + 2).min(n - 1)] + 8) >> 4
        } else {
            (left + right) >> 1
        };
        *v += if inverse { pred } else { -pred };
    }
    if inverse {
        for (i, v) in x.iter_mut().enumerate() {
            *v = if i % 2 == 0 { a[i / 2] } else { d[i / 2] };
        }
    } else {
        update(&mut a, &d, 1);
        transform(&mut a, cubic, false, depth - 1);
        x[..n].copy_from_slice(&a);
        x[n..].copy_from_slice(&d);
    }
}

// A small online network, 4 inputs, 8 tanh neurons and a linear residual
// output. Both encoder and decoder start from the same weights per replay.
struct Net {
    w: [[f64; 4]; 8],
    out: [f64; 8],
}
impl Net {
    fn new() -> Self {
        Self {
            w: std::array::from_fn(|j| {
                std::array::from_fn(|i| (((17 * j + 11 * i + j * i) % 23) as f64 - 11.) / 16.)
            }),
            out: [0.; 8],
        }
    }
    fn hidden(&self, input: [f64; 4]) -> [f64; 8] {
        self.w.map(|row| {
            row.iter()
                .zip(input)
                .map(|(w, x)| w * x)
                .sum::<f64>()
                .tanh()
        })
    }
    fn train(&mut self, input: [f64; 4], hidden: [f64; 8], error: i32) {
        let e = (error as f64 / 16.).clamp(-1., 1.) * 0.015;
        for (i, h) in hidden.into_iter().enumerate() {
            for (w, x) in self.w[i].iter_mut().zip(input) {
                *w += e * self.out[i] * (1. - h * h) * x;
            }
            self.out[i] += e * h;
        }
    }
}

// Predict the next displacement. Only reconstructed history is used.
// Encode and decode follow the same loop. input=None means encoding.
fn stream(model: Model, xy: &mut [Vec<i32>; 2], input: Option<&[u8]>) -> Vec<u8> {
    use Model::*;
    let decode = input.is_some();
    let mix = matches!(model, Mix | GridMix | CompactMix);
    let lifting = matches!(model, Cubic | Wavelet);
    let mut coder = Coder::new(input, mix);
    let mut net = Net::new();
    let mut weights: [[f64; 2]; 2] = [[0.75, 0.], [0., 0.75]];
    let mut state = [[0f64; 2]; 2];
    let mut cov = [[1f64, 0., 1.]; 2];
    let (mut prev, mut err, mut last) = ([0i32; 2], [0i32; 2], [0i32; 2]);
    let mut avg = [0; 2];
    let len = xy[0].len();
    if lifting && !decode {
        for x in &mut *xy {
            transform(x, model == Cubic, false, 3);
        }
    }
    let [xs, ys] = xy;
    for (i, (x, y)) in xs.iter_mut().zip(ys.iter_mut()).enumerate() {
        let history = prev;
        let details = lifting && i >= len.div_ceil(8);
        for (axis, sample) in [x, y].into_iter().enumerate() {
            let other = 1 - axis;
            let p = prev[axis];
            let base = p * 3 / 4;
            let mut hidden = [0.; 8];
            let mut features = [0.; 4];
            let mut gain = [0.; 2];
            let pred = match model {
                Matrix => (weights[axis][0] * history[0] as f64
                    + weights[axis][1] * history[1] as f64)
                    .round() as i32,
                Kalman => {
                    // Unit time, constant velocity, process noise and measurement variance.
                    let [a, b, c] = cov[axis];
                    let (a, b, c) = (a + 2. * b + c + 0.5, b + c, c + 0.25);
                    gain = [a / (a + 1.), b / (a + 1.)];
                    cov[axis] = [a * (1. - gain[0]), b * (1. - gain[0]), c - b * gain[1]];
                    state[axis][0] += state[axis][1];
                    state[axis][0].round() as i32 - last[axis]
                }
                Neural => {
                    features = [p, history[other], err[axis], err[other]]
                        .map(|x| (x as f64 / 16.).clamp(-2., 2.));
                    hidden = net.hidden(features);
                    base + (16. * hidden.iter().zip(net.out).map(|(h, w)| h * w).sum::<f64>())
                        .round() as i32
                }
                _ if details => 0,
                _ => base,
            };
            let sign = if p < 0 { -1 } else { 1 };
            let movement = if decode {
                0
            } else {
                *sample - if details { 0 } else { last[axis] }
            };
            let level = bits(p).min(7);
            let ctx = level * 5 + (bits(err[axis]) / 2).min(4);
            let extra = mix.then(|| {
                [
                    level * 5 + (bits(prev[other]) / 2).min(4),
                    bits(avg[axis]).min(7) * 5 + (bits(err[other]) / 2).min(4),
                ]
            });
            let e = coder.value((movement - pred) * sign, ctx, extra) * sign;
            let m = pred + e;
            if details {
                last[axis] = m;
            } else {
                last[axis] += m;
            }
            if decode {
                *sample = last[axis];
            }
            match model {
                Matrix => {
                    let norm = 256. + history.iter().map(|&x| (x as f64).powi(2)).sum::<f64>();
                    for (w, x) in weights[axis].iter_mut().zip(history) {
                        *w = (*w + 0.12 * e as f64 * x as f64 / norm).clamp(-1.5, 1.5);
                    }
                }
                Kalman => {
                    let innovation = last[axis] as f64 - state[axis][0];
                    state[axis][0] += gain[0] * innovation;
                    state[axis][1] += gain[1] * innovation;
                }
                Neural => net.train(features, hidden, e),
                _ => {}
            }
            prev[axis] = m;
            err[axis] = e;
            avg[axis] = (3 * avg[axis] + e.abs() + 2) / 4;
        }
    }
    if decode {
        assert_eq!(coder.input, Some(&[][..]));
        if lifting {
            for x in xy {
                transform(x, model == Cubic, true, 3);
            }
        }
    } else {
        coder.output.extend(coder.lo.to_be_bytes());
    }
    coder.output
}

fn compress(buf: &[u8]) -> Vec<u8> {
    let mut opt = xz2::stream::LzmaOptions::new_preset(6 | LZMA_PRESET_EXTREME).unwrap();
    opt.dict_size(1 << 20)
        .position_bits(0)
        .literal_context_bits(4);
    let s = xz2::stream::Stream::new_lzma_encoder(&opt).unwrap();
    let mut enc = xz2::write::XzEncoder::new_stream(Vec::new(), s);
    enc.write_all(buf).unwrap();
    enc.finish().unwrap()
}

fn absolute(d: &[i64]) -> Vec<i64> {
    d.iter()
        .scan(0, |p, &v| {
            *p += v;
            Some(*p)
        })
        .collect()
}
fn grid_step(table: &[i64]) -> i64 {
    let mut gaps: Vec<_> = table.windows(2).map(|p| p[1] - p[0]).collect();
    let mid = gaps.len() / 2;
    *gaps.select_nth_unstable(mid).1
}
fn cell(x: i64, step: i64) -> i32 {
    ((x + step / 2 * x.signum()) / step).try_into().unwrap()
}
// Use a direct address table for the observed range. Every occupied cell
// gets a consecutive rank. Fall back to sorted ranks on collisions.
fn compact(axes: &[Vec<i64>; 2]) -> (Vec<i64>, [Vec<i32>; 2]) {
    let values = axes.iter().flatten();
    let min = *values.clone().min().unwrap();
    let range = *values.max().unwrap() - min;
    // Shift instead of dividing. At most 8192 cells, independent of scale.
    let shift = (64 - range.leading_zeros()).saturating_sub(13);
    let slot = |x: i64| ((x - min) >> shift) as usize;
    let mut cells = vec![None; slot(min + range) + 1];
    for &v in axes.iter().flatten() {
        let x = &mut cells[slot(v)];
        if x.is_some() && *x != Some(v) {
            let mut table: Vec<_> = axes.iter().flatten().copied().collect();
            table.sort_unstable();
            table.dedup();
            let xy = axes.each_ref().map(|a| {
                a.iter()
                    .map(|v| table.binary_search(v).unwrap() as i32)
                    .collect()
            });
            return (table, xy);
        }
        *x = Some(v);
    }
    let mut table = vec![];
    for v in cells.iter_mut().flatten() {
        table.push(*v);
        *v = table.len() as i64 - 1;
    }
    let xy = axes
        .each_ref()
        .map(|a| a.iter().map(|&x| cells[slot(x)].unwrap() as i32).collect());
    (table, xy)
}
fn pack_trial(raw: &[u8], model: Model) -> (Vec<u8>, std::time::Duration) {
    let parsed = parse(raw).unwrap();
    let text = decode_frames(parsed.data).unwrap();
    let mut c = split(&text).unwrap();
    let start = Instant::now();
    let mut buf = vec![];
    for part in [parsed.header, parsed.tail] {
        put_varint(&mut buf, part.len() as u64);
        buf.extend(part);
    }
    let positions = [absolute(&c.x), absolute(&c.y)];
    let (table, mut xy) = if matches!(model, Model::Compact | Model::CompactMix) {
        compact(&positions)
    } else {
        let mut table: Vec<i64> = positions.iter().flatten().copied().collect();
        table.sort_unstable();
        table.dedup();
        let grid = matches!(model, Model::Grid | Model::GridMix);
        let step = if grid { grid_step(&table) } else { 1 };
        let xy = positions.map(|v| {
            v.iter()
                .map(|&x| {
                    if grid {
                        cell(x, step)
                    } else {
                        table.binary_search(&x).unwrap() as i32
                    }
                })
                .collect()
        });
        (table, xy)
    };
    let stream = stream(model, &mut xy, None);
    let motion = start.elapsed();
    put_varint(&mut buf, table.len() as u64);
    let mut prev = 0;
    for x in table {
        put_varint(&mut buf, zigzag(x - prev));
        prev = x;
    }
    c.x.clear();
    c.y.clear();
    c.write(&mut buf);
    let data = compress(&buf);
    let mut blob = vec![model as u8];
    blob.extend((data.len() as u32).to_le_bytes());
    blob.extend(data);
    blob.extend(stream);
    (blob, motion)
}

fn check(blob: &[u8], model: Model, expected: &(Vec<u8>, Vec<u8>, Vec<u8>)) {
    assert_eq!(blob[0], model as u8);
    let n = u32::from_le_bytes(blob[1..5].try_into().unwrap()) as usize;
    let buf = unlzma(&blob[5..5 + n]).unwrap();
    let mut r = Bytes { bytes: &buf, at: 0 };
    for part in [&expected.0, &expected.2] {
        let l = r.length().unwrap();
        assert_eq!(r.take(l).unwrap(), part);
    }
    let mut v = 0;
    let table: Vec<_> = (0..r.length().unwrap())
        .map(|_| {
            v += r.signed().unwrap();
            v
        })
        .collect();
    let grid = matches!(model, Model::Grid | Model::GridMix);
    let step = if grid { grid_step(&table) } else { 1 };
    let (offset, lookup) = if grid {
        let start = cell(table[0], step);
        let mut lookup = vec![None; (cell(*table.last().unwrap(), step) - start + 1) as usize];
        for &x in &table {
            assert!(lookup[(cell(x, step) - start) as usize]
                .replace(x)
                .is_none());
        }
        (start, lookup)
    } else {
        (0, table.into_iter().map(Some).collect())
    };
    let frames = r.length().unwrap();
    let trailing_comma = r.take(1).unwrap()[0] != 0;
    let scale = r.take(1).unwrap()[0] as u32;
    let mut column = || (0..frames).map(|_| r.signed().unwrap()).collect::<Vec<_>>();
    let (time, keys) = (column(), column());
    assert_eq!(
        r.length().unwrap(),
        0,
        "this experiment requires canonical coordinates"
    );
    assert_eq!(r.at, buf.len());
    let mut xy = [vec![0; frames], vec![0; frames]];
    stream(model, &mut xy, Some(&blob[5 + n..]));
    let [x, y] = xy.map(|axis| {
        axis.into_iter()
            .scan(0, |last, k| {
                let x = lookup[(k - offset) as usize].unwrap();
                let d = x - *last;
                *last = x;
                Some(d)
            })
            .collect()
    });
    let c = Columns {
        frames,
        trailing_comma,
        scale,
        time,
        x,
        y,
        keys,
        exceptions: vec![],
    };
    assert_eq!(c.text().unwrap(), expected.1);
}

#[test]
#[ignore = "trusted local osu! corpus, research only"]
fn measure_predictors() {
    use Model::*;
    let models = [
        Context, Matrix, Kalman, Cubic, Wavelet, Mix, Neural, Grid, GridMix, Compact, CompactMix,
    ];
    let mut files = vec![];
    let mut others = 0;
    let mut baseline = 0;
    for entry in std::fs::read_dir(std::env::var("RITSU_REPLAY_CORPUS").unwrap()).unwrap() {
        let raw = std::fs::read(entry.unwrap().path()).unwrap();
        let blob = legacy_pack(&raw).unwrap();
        if raw[0] != 0 {
            others += blob.len();
            continue;
        }
        baseline += blob.len();
        let pieces = pieces(&raw);
        files.push((raw, pieces, blob.len()));
    }
    println!("osu {} baseline {baseline} others {others}", files.len());
    let mut reference = vec![];
    let mut mixed = vec![];
    let mut best: Vec<_> = files.iter().map(|f| f.2).collect();
    for model in models {
        let mut total = 0;
        let mut times = vec![];
        let mut motion = vec![];
        let mut wins = 0;
        let mut vs_orr = 0;
        for (i, (raw, pieces, base)) in files.iter().enumerate() {
            let start = Instant::now();
            let (blob, m) = pack_trial(raw, model);
            times.push(start.elapsed());
            motion.push(m);
            check(&blob, model, pieces);
            total += blob.len();
            if model == Context {
                reference.push(blob.len());
            }
            if model == Mix {
                mixed.push(blob[1..].to_vec());
            }
            if model == CompactMix {
                assert_eq!(mixed[i], blob[1..]);
            }
            if model == Compact {
                assert_eq!(reference[i], blob.len());
            }
            wins += usize::from(blob.len() < reference[i]);
            vs_orr += usize::from(blob.len() < *base);
            best[i] = best[i].min(blob.len());
        }
        times.sort();
        motion.sort();
        let mid = (times.len() - 1) / 2;
        println!(
            "{model:?} {total} vs_context {wins} vs_orr {vs_orr} xy50 {:?} pack50 {:?} pack95 {:?}",
            motion[mid],
            times[mid],
            times[(times.len() - 1) * 95 / 100]
        );
    }
    println!("oracle {}", best.iter().sum::<usize>() + others);
}
