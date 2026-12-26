//! The clock on the wall of the user.

use windows::{
    Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::{
            FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime,
        },
    },
    core::Result,
};

/// The time of Windows starts in 1601, and counts 10 million steps in a second.
const BEFORE_1970: i64 = 11_644_473_600;
const STEPS: i64 = 10_000_000;

/// Seconds since 1970 as this clock shows them, summer time included.
pub fn on_the_wall(seconds: i64) -> i64 {
    local(seconds).ok().flatten().unwrap_or(seconds)
}

fn local(seconds: i64) -> Result<Option<i64>> {
    let steps = seconds
        .checked_add(BEFORE_1970)
        .and_then(|seconds| u64::try_from(seconds.checked_mul(STEPS)?).ok());
    let Some(steps) = steps else {
        return Ok(None);
    };
    let mut time = FILETIME {
        dwLowDateTime: steps as u32,
        dwHighDateTime: (steps >> 32) as u32,
    };
    let (mut everywhere, mut here) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: each structure lives until the end of its call. Without a time zone, Windows uses the one of the user.
    unsafe {
        FileTimeToSystemTime(&raw const time, &raw mut everywhere)?;
        SystemTimeToTzSpecificLocalTime(None, &raw const everywhere, &raw mut here)?;
        SystemTimeToFileTime(&raw const here, &raw mut time)?;
    }
    let steps = u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    Ok(Some((steps / STEPS as u64) as i64 - BEFORE_1970))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_is_at_most_a_day_away() {
        for seconds in [0, 1_700_000_000, 1_783_000_000] {
            let away = on_the_wall(seconds) - seconds;
            assert!(away.abs() <= 14 * 3600 && away % 900 == 0, "{away}");
        }
        assert_eq!(on_the_wall(i64::MAX), i64::MAX);
        assert_eq!(on_the_wall(i64::MIN), i64::MIN);
    }
}
