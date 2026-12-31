use std::sync::atomic::{AtomicU64, Ordering};
static VALUES: [AtomicU64; 65536] = [const { AtomicU64::new(u64::MAX) }; 65536];
pub trait Value: Copy {
    fn decode(bits: u64) -> Option<Self>;
}
macro_rules! ints { ($($ty:ty),*) => { $(impl Value for $ty {
    fn decode(bits:u64)->Option<Self>{bits.try_into().ok()}
})* }; }
ints!(i8, u8, i16, u16, i32, u32, i64, u64, i128, u128, isize, usize);
impl Value for f32 {
    fn decode(bits: u64) -> Option<Self> {
        Some(f64::from_bits(bits) as f32)
    }
}
impl Value for f64 {
    fn decode(bits: u64) -> Option<Self> {
        Some(f64::from_bits(bits))
    }
}
impl Value for bool {
    fn decode(bits: u64) -> Option<Self> {
        Some(bits != 0)
    }
}
#[inline]
pub fn get<T: Value>(slot: usize, original: T) -> T {
    let bits = VALUES[slot].load(Ordering::Relaxed);
    if bits == u64::MAX {
        original
    } else {
        T::decode(bits).unwrap_or(original)
    }
}
pub fn apply(patch: &[(usize, Vec<u64>)]) {
    for (base, values) in patch {
        for (i, bits) in values.iter().enumerate() {
            VALUES[base + i].store(*bits, Ordering::Relaxed);
        }
    }
}

use std::sync::{atomic::AtomicBool, Arc, RwLock};
type Dispatch = Arc<dyn Fn(usize, &[u64]) -> Option<u64> + Send + Sync>;
static CODE: RwLock<Option<Dispatch>> = RwLock::new(None);
static ENABLED: [AtomicBool; 1024] = [const { AtomicBool::new(false) }; 1024];

#[inline]
pub fn call(id: usize, args: &[u64]) -> Option<u64> {
    if !ENABLED[id].load(Ordering::Acquire) {
        return None;
    }
    // Never hold the lock while running user code. The Arc pins the library
    // even if another frame replaces it while a worker is still inside.
    let dispatch = CODE.read().ok()?.clone()?;
    dispatch(id, args)
}

pub fn install(values: &[(usize, Vec<u64>)], next: Option<Dispatch>, changed: &[usize]) {
    let mut slot = CODE.write().unwrap();
    let old = std::mem::replace(&mut *slot, next);
    apply(values);
    for (id, flag) in ENABLED.iter().enumerate() {
        flag.store(changed.contains(&id), Ordering::Release);
    }
    drop(slot);
    drop(old);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replace_while_a_previous_call_is_in_flight() {
        let (entered, wait) = std::sync::mpsc::channel();
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let other = barrier.clone();
        let old: Dispatch = Arc::new(move |_, args| {
            entered.send(()).unwrap();
            other.wait();
            Some(args[0] + 1)
        });
        install(&[], Some(old), &[1]);
        let running = std::thread::spawn(|| call(1, &[5]));
        wait.recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        install(&[], Some(Arc::new(|_, args| Some(args[0] * 2))), &[1]);
        assert_eq!(call(2, &[5]), None);
        assert_eq!(call(1, &[5]), Some(10));
        barrier.wait();
        assert_eq!(running.join().unwrap(), Some(6));
        install(&[], None, &[]);
        assert_eq!(call(1, &[5]), None);
    }
}
