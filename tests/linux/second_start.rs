//! The second start of Brume uses what the first one made of the filter lists.

use serde_json::json;

use crate::{
    desk::Desk,
    harness::wait_until,
    server::{Answer, Site},
};

const GREEN: [u8; 3] = [0, 170, 0];
const TRACKER: &str = "/never-requested/tracker.js";
/// Green once its tracker is stopped and its advert is hidden.
const TRACKED: &str = "<!doctype html><title>Tracked</title><style>
html { background: rgb(0, 170, 0) }
.advert { position: fixed; inset: 0; background: rgb(170, 0, 0) }
</style><div class=advert></div>
<script>addEventListener('error', () => fetch('/stopped'), true)</script>
<script src=/never-requested/tracker.js></script>";

#[test]
fn the_second_start_protects_like_the_first_one() {
    let site = Site::start(&[
        ("/", Answer::Page(TRACKED)),
        ("/stopped", Answer::Page("")),
        (TRACKER, Answer::Script("")),
    ]);
    let is_protected = |desk: &Desk| {
        wait_until("the tracker is stopped", || site.count("/stopped") > 0);
        wait_until("the advert is hidden", || {
            desk.pixels(GREEN).len() > 100_000
        });
        assert_eq!(site.count(TRACKER), 0);
    };
    let mut desk = Desk::start(&json!({}), &site.url("/"));
    is_protected(&desk);
    let kept = "blocker/kept.json";
    let made = desk.written(kept);

    site.forget();
    desk.start_again(&site.url("/"));
    is_protected(&desk);
    assert_eq!(desk.written(kept), made, "the lists were read again");
}
