//! What is left of the memory of the computer.

/// Part of the memory that programs can still take, from 0 to 1. `None` when Linux does not say.
pub fn free_part() -> Option<f64> {
    part_of(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

fn part_of(text: &str) -> Option<f64> {
    let value = |name: &str| {
        let line = text.lines().find_map(|line| line.strip_prefix(name))?;
        line.split_whitespace().next()?.parse::<f64>().ok()
    };
    let total = value("MemTotal:").filter(|total| *total > 0.0)?;
    Some(value("MemAvailable:")? / total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_kept_in_memory_count_as_free() {
        let text = "MemTotal:       8000000 kB\nMemFree:          100000 kB\nMemAvailable:    2000000 kB\n";
        assert_eq!(part_of(text), Some(0.25));
        for text in ["", "MemTotal: 0 kB\nMemAvailable: 1 kB", "MemTotal: 5 kB"] {
            assert_eq!(part_of(text), None, "{text:?}");
        }
        assert!(free_part().is_some_and(|part| (0.0..=1.0).contains(&part)));
    }
}
