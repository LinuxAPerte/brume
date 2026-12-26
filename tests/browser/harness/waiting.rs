use std::{
    net::{Ipv4Addr, TcpListener},
    sync::atomic::{AtomicU32, Ordering},
    thread,
    time::{Duration, Instant},
};

/// Longest time left to anything that is expected to happen.
const PATIENCE: Duration = Duration::from_secs(20);

/// How many times slower than usual this computer is: other programs can work on it.
pub fn slowness() -> u32 {
    let load = std::fs::read_to_string("/proc/loadavg").unwrap_or_default();
    let load = load.split('.').next().and_then(|load| load.parse().ok());
    let processors = thread::available_parallelism().map_or(1, |count| count.get() as u32);
    (load.unwrap_or(0) / processors).clamp(1, 3)
}

/// Waits until `check` gives something, and fails after a while.
#[track_caller]
pub fn wait_for<T>(what: &str, mut check: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + PATIENCE * slowness();
    loop {
        if let Some(value) = check() {
            return value;
        }
        assert!(Instant::now() < deadline, "too long: {what}");
        thread::sleep(Duration::from_millis(15));
    }
}

#[track_caller]
pub fn wait_until(what: &str, mut check: impl FnMut() -> bool) {
    wait_for(what, || check().then_some(()));
}

/// A port that nothing uses and that Windows gives to nobody else: the tests close some of them and
/// open them again.
pub fn free_port() -> u16 {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    loop {
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        // Several test programs can run at the same time.
        let port = 20_000 + (std::process::id().wrapping_mul(97) + count) % 20_000;
        if TcpListener::bind((Ipv4Addr::LOCALHOST, port as u16)).is_ok() {
            return port as u16;
        }
    }
}
