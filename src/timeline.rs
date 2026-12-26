//! Times of the steps of the start, written by the option `--timeline <file>`. Used by the measures only: without
//! the option, a mark costs one read in memory.

use std::{
    fs::File,
    io::Write,
    path::Path,
    sync::{Mutex, OnceLock},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

struct Timeline {
    file: Mutex<File>,
    start: Instant,
}

static TIMELINE: OnceLock<Timeline> = OnceLock::new();

/// Writes the next marks in this file, after what it already holds. Must be called once, first of all.
pub fn start(path: &Path) -> std::io::Result<()> {
    let file = File::options().create(true).append(true).open(path)?;
    let _ = TIMELINE.set(Timeline {
        file: Mutex::new(file),
        start: Instant::now(),
    });
    mark("main");
    Ok(())
}

/// The same, with a name.
pub fn mark_name(step: &str, name: &str) {
    if TIMELINE.get().is_some() {
        mark(&format!("{step} {name}"));
    }
}

/// Writes a line: milliseconds since 1970, milliseconds since the start of `main`, and the step.
pub fn mark(step: &str) {
    let Some(Timeline { file, start }) = TIMELINE.get() else {
        return;
    };
    let since = start.elapsed().as_secs_f64() * 1000.0;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    if let Ok(mut file) = file.lock() {
        // In one piece: another start can write in the same file.
        let _ = file.write_all(format!("{now}\t{since:.1}\t{step}\n").as_bytes());
    }
}
