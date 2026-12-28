//! Dates in full, as the web interface writes them.

pub const DAY: i64 = 86_400;
const FRENCH: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];
const ENGLISH: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The year, the month from 0, and the day from 1, so many days after the first one of 1970.
fn date(days: i64) -> (i64, usize, i64) {
    // The years start in March: the day that some of them do not have is then the last one. 400 of them always last
    // the same.
    let days = days + 719_468;
    let (cycle, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let year = cycle * 400 + year + i64::from(month >= 10);
    (year, ((month + 2) % 12) as usize, day)
}

/// `seconds` since 1970, on the clock of the user.
pub fn said(seconds: i64, is_french: bool) -> String {
    let (year, month, day) = date(seconds.div_euclid(DAY));
    let time = time(seconds, is_french);
    if is_french {
        format!("{day}\u{a0}{} {year} à {time}", FRENCH[month])
    } else {
        format!("{}\u{a0}{day}, {year} at {time}", ENGLISH[month])
    }
}

/// The time alone.
pub fn time(seconds: i64, is_french: bool) -> String {
    let minutes = seconds.rem_euclid(DAY) / 60;
    let (hour, minute) = (minutes / 60, minutes % 60);
    if is_french {
        return format!("{hour:02}:{minute:02}");
    }
    let half = if hour < 12 { "AM" } else { "PM" };
    let hour = (hour + 11) % 12 + 1;
    format!("{hour}:{minute:02} {half}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_those_of_the_calendar() {
        for (days, expected) in [
            (0, (1970, 0, 1)),
            (-1, (1969, 11, 31)),
            (11_016, (2000, 1, 29)),
            (11_017, (2000, 2, 1)),
            (20_811, (2026, 11, 24)),
            (47_540, (2100, 1, 28)),
            (47_541, (2100, 2, 1)),
        ] {
            assert_eq!(date(days), expected, "{days}");
        }
        // Every day follows the one before.
        let mut last = date(-200_000);
        for days in -199_999..200_000 {
            let next = date(days);
            assert!(
                next > last && (next.2 == last.2 + 1 || next.2 == 1),
                "{days}"
            );
            last = next;
        }
    }

    #[test]
    fn the_time_is_the_one_of_each_language() {
        let evening = 20_811 * DAY + 18 * 3600 + 5 * 60 + 59;
        assert_eq!(said(evening, true), "24\u{a0}décembre 2026 à 18:05");
        assert_eq!(said(evening, false), "December\u{a0}24, 2026 at 6:05 PM");
        assert_eq!(said(0, false), "January\u{a0}1, 1970 at 12:00 AM");
    }
}
