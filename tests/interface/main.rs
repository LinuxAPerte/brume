//! The scripts of the interface that need no browser. They run in Node, which chooses the time and the order of what happens.

use std::process::Command;

/// Plays a file of this folder on the scripts of the interface.
fn play(name: &str) {
    let folder = env!("CARGO_MANIFEST_DIR");
    let status = Command::new("node")
        .arg(format!("{folder}/tests/interface/{name}"))
        .arg(format!("{folder}/ui"))
        .status()
        .expect("this test needs Node");
    assert!(status.success());
}

#[test]
#[ignore = "needs Node: cargo test --test interface -- --include-ignored"]
fn a_button_that_gives_something_waits_for_the_hand() {
    play("giving.mjs");
}

#[test]
#[ignore = "needs Node: cargo test --test interface -- --include-ignored"]
fn a_question_only_takes_the_keyboard_from_a_field_that_the_user_has_left() {
    play("writing.mjs");
}

#[test]
#[ignore = "needs Node: cargo test --test interface -- --include-ignored"]
fn a_page_goes_back_to_its_place_and_says_when_it_is_drawn() {
    play("placing.mjs");
}
