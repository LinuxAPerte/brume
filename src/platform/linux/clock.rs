//! The clock on the wall of the user.

use gtk::glib;

/// Seconds since 1970 as this clock shows them, summer time included.
pub fn on_the_wall(seconds: i64) -> i64 {
    let time = glib::DateTime::from_unix_local(seconds);
    time.map_or(seconds, |time| seconds + time.utc_offset().as_seconds())
}
