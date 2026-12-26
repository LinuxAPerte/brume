//! Memory and processor of a program with all the processes that it started.

use std::{
    collections::HashMap,
    fs, thread,
    time::{Duration, Instant},
};

/// `USER_HZ`, always 100 for the programs of Linux.
const TICKS: f64 = 100.0;

/// In megabytes.
#[derive(Clone, Copy, Default)]
pub struct Memory {
    pub private: f64,
    /// Each shared page counts for its part only.
    pub proportional: f64,
    pub processes: usize,
}

/// The numbers that follow the name in `/proc/<pid>/stat`, the state being the first one.
fn stat(pid: u32) -> Option<Vec<String>> {
    let text = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let (_, rest) = text.rsplit_once(')')?;
    Some(rest.split_whitespace().map(str::to_owned).collect())
}

/// `root` and everything below it.
fn family(root: u32) -> Vec<u32> {
    let pids = fs::read_dir("/proc").unwrap().flatten();
    let parents: Vec<(u32, u32)> = pids
        .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
        .filter_map(|pid| Some((pid, stat(pid)?.get(1)?.parse().ok()?)))
        .collect();
    let mut family = vec![root];
    let mut index = 0;
    while let Some(&parent) = family.get(index) {
        family.extend(
            parents
                .iter()
                .filter(|(_, of)| *of == parent)
                .map(|(pid, _)| pid),
        );
        index += 1;
    }
    family
}

/// Seconds of processor used by one process, without its children.
fn used(pid: u32) -> Option<f64> {
    let stat = stat(pid)?;
    let ticks = |index: usize| stat.get(index)?.parse::<f64>().ok();
    Some((ticks(11)? + ticks(12)?) / TICKS)
}

/// Memory of the whole family. A process that cannot be read stops the measure: its memory would be missing.
pub fn memory(root: u32) -> Memory {
    let mut all = Memory::default();
    for pid in family(root) {
        let Ok(text) = fs::read_to_string(format!("/proc/{pid}/smaps_rollup")) else {
            // Gone meanwhile, or already dead.
            assert!(
                stat(pid).is_none_or(|stat| stat[0] == "Z"),
                "the memory of the process {pid} cannot be read"
            );
            continue;
        };
        let sum = |names: &[&str]| -> f64 {
            let lines = text.lines().filter_map(|line| line.split_once(':'));
            lines
                .filter(|(name, _)| names.contains(name))
                .filter_map(|(_, size)| size.trim().trim_end_matches(" kB").parse::<f64>().ok())
                .sum()
        };
        all.private += sum(&["Private_Clean", "Private_Dirty"]) / 1024.0;
        all.proportional += sum(&["Pss"]) / 1024.0;
        all.processes += 1;
    }
    all
}

/// Processor used by the whole family during `length`, in percent of one core.
pub fn load(root: u32, length: Duration) -> f64 {
    let start = Instant::now();
    let mut first: HashMap<u32, f64> = HashMap::new();
    let mut last: HashMap<u32, f64> = HashMap::new();
    for pid in family(root) {
        first.extend(used(pid).map(|time| (pid, time)));
    }
    // Often enough to miss little of a process that ends.
    while start.elapsed() < length {
        thread::sleep(Duration::from_millis(500).min(length));
        for pid in family(root) {
            last.extend(used(pid).map(|time| (pid, time)));
        }
    }
    let used: f64 = last
        .iter()
        .map(|(pid, time)| time - first.get(pid).unwrap_or(&0.0))
        .sum();
    used / start.elapsed().as_secs_f64() * 100.0
}
