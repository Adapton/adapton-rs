// Inserted only in the diagnostic archive. The driver is single threaded.
// No allocation, locking or formatting in the allocator callbacks.
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
static PHASE: AtomicUsize = AtomicUsize::new(0);
static REQUEST: [AtomicUsize; 6] = [const { AtomicUsize::new(0) }; 6];
static LIVE: AtomicUsize = AtomicUsize::new(0);
static HIGH: AtomicUsize = AtomicUsize::new(0);
static STATS: [AtomicUsize; 7] = [const { AtomicUsize::new(0) }; 7];

pub fn during<T>(phase: usize, f: impl FnOnce() -> T) -> T {
    let old = PHASE.swap(phase, Relaxed);
    let result = f();
    PHASE.store(old, Relaxed);
    result
}

pub fn request(n: usize, old: usize, moved: bool) {
    let phase = PHASE.load(Relaxed);
    REQUEST[phase].fetch_add(n, Relaxed);
    STATS[0].fetch_add(1, Relaxed);
    if old > 0 {
        STATS[1].fetch_add(1, Relaxed);
        STATS[2].fetch_add(n, Relaxed);
        STATS[3].fetch_add(usize::from(moved), Relaxed);
        if phase == 3 {
            STATS[4].fetch_add(1, Relaxed);
            STATS[5].fetch_add(usize::from(moved), Relaxed);
        }
    }
    STATS[6].fetch_add(n.saturating_sub(old), Relaxed);
    let now = LIVE.fetch_add(n, Relaxed) + n - old;
    LIVE.fetch_sub(old, Relaxed);
    HIGH.fetch_max(now, Relaxed);
}

pub fn release(n: usize) { LIVE.fetch_sub(n, Relaxed); }

pub fn begin() -> usize {
    for x in REQUEST.iter().chain(STATS.iter()) { x.store(0, Relaxed); }
    let start = LIVE.load(Relaxed);
    HIGH.store(start, Relaxed);
    start
}

pub fn end(start: usize) -> [i64; 15] {
    let mut result = [0; 15];
    for (i,x) in REQUEST.iter().chain(STATS.iter()).enumerate() {
        result[i] = x.load(Relaxed) as i64;
    }
    result[13] = LIVE.load(Relaxed) as i64 - start as i64;
    result[14] = HIGH.load(Relaxed) as i64 - start as i64;
    result
}
