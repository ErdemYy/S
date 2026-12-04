//! Two clocks: the wall clock (UTC ms, for timestamps; it can jump when the user or Windows sets the time) and a
//! monotonic clock (for durations; never goes back). Tests inject `TestClock` to move each one independently —
//! no test waits for real time to pass.
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::time::Instant;

pub trait Clock: Send + Sync {
    /// UTC milliseconds
    fn wall_ms(&self) -> i64;
    /// monotonic milliseconds since an arbitrary origin
    fn mono_ms(&self) -> u64;
}

pub struct SystemClock {
    origin: Instant,
}
impl SystemClock {
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}
impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}
impl Clock for SystemClock {
    fn wall_ms(&self) -> i64 {
        s_persistence::now_ms()
    }
    fn mono_ms(&self) -> u64 {
        self.origin.elapsed().as_millis() as u64
    }
}

/// Deterministic clock for tests: `advance` moves both clocks (time passing while S runs); `jump_wall` moves only the
/// wall clock (the user changed the time / DST is irrelevant to UTC); `suspend` moves both by a large step without
/// any tick in between (sleep — the engine sees one huge gap).
pub struct TestClock {
    wall: AtomicI64,
    mono: AtomicU64,
}
impl TestClock {
    pub fn new(wall: i64) -> Self {
        Self {
            wall: AtomicI64::new(wall),
            mono: AtomicU64::new(1_000_000),
        }
    }
    pub fn advance(&self, ms: u64) {
        self.wall.fetch_add(ms as i64, Ordering::SeqCst);
        self.mono.fetch_add(ms, Ordering::SeqCst);
    }
    pub fn jump_wall(&self, ms: i64) {
        self.wall.fetch_add(ms, Ordering::SeqCst);
    }
}
impl Clock for TestClock {
    fn wall_ms(&self) -> i64 {
        self.wall.load(Ordering::SeqCst)
    }
    fn mono_ms(&self) -> u64 {
        self.mono.load(Ordering::SeqCst)
    }
}
