use std::thread;

use serde_json::json;

use crate::{
    PAPER,
    desk::{Desk, GESTURE},
    harness::wait_until,
    passwords::go,
    server::{Answer, Site},
};

const LIST: &str = r"<!doctype html><title>List</title><body style='background: #010203'>
<select style='position: fixed; inset: 0 0 50%; width: 100%' onchange='fetch(`/chosen?${value}`)'>
    <option>one<option>two<option>three
</select><script>fetch('/ready')</script>";

#[test]
fn a_list_is_used_with_the_keyboard() {
    let text = Answer::Page("");
    let site = Site::start(&[
        ("/", Answer::Page(LIST)),
        ("/ready", text),
        ("/chosen", text),
    ]);
    let desk = Desk::start(&json!({}), &site.url("/"));
    wait_until("the page", || site.count("/ready") == 1);
    thread::sleep(GESTURE);
    let page = || desk.pixels([1, 2, 3]).len();
    wait_until("the drawing of the page", || page() > 0);
    let before = page();
    desk.click(640, 200);
    // A key pressed before the list is there would only reach the page.
    wait_until("the list above the page", || page() < before * 9 / 10);
    thread::sleep(GESTURE);
    desk.key("Down");
    desk.key("Down");
    desk.key("Return");
    wait_until("the choice", || site.count("/chosen?three") == 1);
}

const PURCHASE: &str = r"<!doctype html><title>Purchase</title><form method=post action=/pay>
<button style='position: fixed; inset: 0'>Pay</button></form><script>fetch('/ready')</script>";
const PAID: &str =
    "<!doctype html><title>Paid</title><style>html { background: rgb(0, 170, 0) }</style>";

/// The cards of a new tab have the same color, but start lower.
fn asks(desk: &Desk) -> bool {
    let paper = desk.pixels(PAPER).into_iter();
    paper.filter(|&(_, y)| (190..236).contains(&y)).count() > 10_000
}

/// To show the answer to a form again, the engine sends the form again without a word: a payment would leave twice.
#[test]
fn a_payment_leaves_again_only_when_the_user_says_so() {
    for paid in [
        Answer::Page(PAID),
        Answer::Headed("", "Cache-Control: no-store\r\n", PAID),
    ] {
        let site = Site::start(&[
            ("/", Answer::Page(PURCHASE)),
            ("/ready", Answer::Page("")),
            ("/pay", paid),
            ("/file.txt", Answer::File),
        ]);
        let desk = Desk::start(&json!({}), &site.url("/"));
        let is_paid = || desk.pixels([0, 170, 0]).len() > 100_000;
        let wait_for_question = |key: &str| {
            desk.key(key);
            wait_until("the question", || asks(&desk));
            // A key that comes too early is not an answer.
            thread::sleep(GESTURE * 2);
        };
        let refuse = |key: &str, count: usize| {
            wait_for_question(key);
            desk.key("Escape");
            wait_until("the end of the question", || !asks(&desk));
            thread::sleep(GESTURE);
            assert_eq!(site.count("/pay"), count, "after {key}");
        };
        wait_until("the page", || site.count("/ready") == 1);
        thread::sleep(GESTURE);
        desk.click(700, 650);
        wait_until("the first payment", is_paid);

        refuse("F5", 1);
        assert!(is_paid());
        wait_for_question("F5");
        assert_eq!(site.count("/pay"), 1, "before the answer");
        desk.key("Tab");
        desk.key("Return");
        wait_until("the second payment", || site.count("/pay") == 2);
        wait_until("its page", || is_paid() && !asks(&desk));

        // Nobody answers there: the engine puts a message above the page, which stays one step behind.
        go(&desk, "http://site.test/");
        wait_until("the message", || !is_paid());
        refuse("alt+Left", 2);
        // Brume does not go back by itself after a file, as it does for the other pages.
        go(&desk, &site.url("/file.txt"));
        wait_until("the file", || desk.has_received("file.txt"));
        thread::sleep(GESTURE * 2);
        assert!(!asks(&desk));
        assert_eq!(site.count("/pay"), 2, "after a file");
    }
}
