use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
pub static DELTA: AtomicBool = AtomicBool::new(false);
pub static COUNT: AtomicBool = AtomicBool::new(false);
pub static COUNTERS: [AtomicU64; 6] = [const { AtomicU64::new(0) }; 6];
pub fn delta() -> bool {
    DELTA.load(Relaxed)
}
pub fn record(site: usize, len: usize) {
    if COUNT.load(Relaxed) && len != 0 {
        COUNTERS[site].fetch_add(1, Relaxed);
        COUNTERS[3 + site].fetch_add(len as u64, Relaxed);
    }
}
