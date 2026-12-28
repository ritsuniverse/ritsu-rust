//! Windows storage benchmark. Each invocation runs in a fresh process.
#[allow(dead_code)]
#[path = "../src/lazer/rdc.rs"]
mod rdc;
use std::{io, path::PathBuf, time::Instant};

#[cfg(not(windows))]
fn ram() -> usize {
    0
}
#[cfg(windows)]
fn ram() -> usize {
    use windows_sys::Win32::System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::GetCurrentProcess,
    };
    let mut m = PROCESS_MEMORY_COUNTERS {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    assert_ne!(
        unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m, m.cb) },
        0
    );
    m.PeakWorkingSetSize
}
fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().collect();
    let p = PathBuf::from(&args[1]);
    let n: usize = args[2].parse().unwrap();
    let db = p.join(format!("catalogue-{n}.rdc"));
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.;
    let mut check = 0usize;
    let base = ram();
    if args[3] == "build" {
        let keys: Vec<rdc::Text> = serde_json::from_slice(&std::fs::read(p.join("seed.json"))?)?;
        let t = Instant::now();
        let mut w = rdc::Writer::new(&p)?;
        for (k, key) in keys.iter().enumerate() {
            for i in k * n / keys.len()..(k + 1) * n / keys.len() {
                w.push(key, &(i as u64).to_le_bytes())?;
            }
        }
        w.finish(&db, [0; 32])?;
        println!(
            "build {:.3} {} {} {}",
            ms(t),
            base,
            ram(),
            db.metadata()?.len()
        );
    } else {
        let t = Instant::now();
        let index = rdc::Index::open(&db, [0; 32])?;
        assert_eq!(n, index.len());
        let page = |pos: usize| -> io::Result<Vec<(u64, rdc::Text)>> {
            let mut out = vec![];
            let mut i = pos / rdc::PAGE * rdc::PAGE;
            for block in pos / rdc::PAGE..=(pos + 99) / rdc::PAGE {
                index.page(block, |text, data| {
                    if (pos..pos + 100).contains(&i) {
                        out.push((u64::from_le_bytes(data.try_into().unwrap()), text.clone()));
                    }
                    i += 1;
                    Ok(())
                })?;
            }
            assert_eq!(out.len(), 100);
            assert_eq!(out[99].0, pos as u64 + 99);
            Ok(out)
        };
        let rows = page(0)?;
        let first = ms(t);
        let initial = ram();
        check += rows[0].1[0].len();
        let t = Instant::now();
        for pos in [n / 2, n - 100] {
            check += page(pos)?[99].0 as usize;
        }
        let jump = ms(t) / 2.;
        print!("read {first:.4} {jump:.4} {base} {initial}");
        for term in ["night", "love", "absentxyz"] {
            let t = Instant::now();
            let hits = index.search(term, 100)?;
            print!(
                " {:.4} {} {}",
                ms(t),
                hits.len(),
                hits.iter().sum::<usize>()
            );
        }
        println!(" {} {check}", ram());
    }
    Ok(())
}
