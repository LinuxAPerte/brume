//! A profile that already served. The user nearly always starts Brume with one, and a new one hides what goes wrong at
//! the second start.

use serde_json::Value;

use crate::server::{Answer, Site};

/// With this variable at 1, every test starts on what a first Brume left.
const ASKED: &str = "BRUME_USED_PROFILE";

/// Address of the site where the page says that it runs.
pub const READY: &str = "/ready";

/// Leaves something of every kind behind it.
const PAGE: &str = "<!doctype html><title>First start</title><p class=advert>Advert</p><script>
document.cookie = 'first=1; max-age=9999';
localStorage.first = 1;
indexedDB.open('first', 1).onsuccess = () => fetch('/ready');
</script>";

pub fn is_asked() -> bool {
    std::env::var_os(ASKED).is_some_and(|value| value == "1")
}

/// What the first start opens. The site of the test must not see it.
pub fn site() -> Site {
    Site::start(&[("/", Answer::Page(PAGE)), (READY, Answer::Page(""))])
}

/// The settings that the first start left, with those of the test.
pub fn changed(mut left: Value, wanted: &Value) -> Value {
    for (name, value) in wanted.as_object().unwrap() {
        left[name] = value.clone();
    }
    left
}
