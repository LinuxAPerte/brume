//! The mouse and the keyboard of the person who uses Brume.

use std::{process::Command, thread};

use super::{ALLOW, Desk, GESTURE, on_display};
use crate::harness::slowness;

impl Desk {
    /// Without waiting afterwards.
    pub fn act(&self, gesture: &[&str]) {
        let mut command = Command::new("xdotool");
        let status = on_display(command.args(gesture), &self.display, &self.folder).status();
        assert!(status.unwrap().success(), "{gesture:?}");
    }

    pub fn key(&self, keys: &str) {
        self.act(&["key", "--clearmodifiers", keys]);
        settle();
    }

    pub fn write(&self, text: &str) {
        self.act(&["type", "--delay", "20", "--", text]);
        settle();
    }

    pub fn click(&self, x: u32, y: u32) {
        self.press(x, y, &["click", "1"]);
    }

    /// Presses the button that allows, like somebody who has read the question: a quicker click is ignored.
    pub fn allow(&self) {
        self.point(ALLOW.0 - 30, ALLOW.1);
        self.click(ALLOW.0, ALLOW.1);
    }

    pub fn double_click(&self, x: u32, y: u32) {
        self.press(x, y, &["click", "--repeat", "2", "--delay", "60", "1"]);
    }

    pub fn click_in_the_middle(&self, x: u32, y: u32) {
        self.press(x, y, &["click", "2"]);
    }

    /// Goes down in the middle of the page.
    pub fn turn_wheel(&self, turns: u32) {
        let turns = turns.to_string();
        self.press(
            640,
            400,
            &["click", "--repeat", &turns, "--delay", "20", "5"],
        );
    }

    pub fn click_on_the_right(&self, x: u32, y: u32) {
        self.press(x, y, &["click", "3"]);
    }

    pub fn click_with(&self, keys: &str, x: u32, y: u32) {
        self.press_with(keys, "1", x, y);
    }

    pub fn click_in_the_middle_with(&self, keys: &str, x: u32, y: u32) {
        self.press_with(keys, "2", x, y);
    }

    fn press_with(&self, keys: &str, button: &str, x: u32, y: u32) {
        let gesture = format!("keydown {keys} sleep 0.1 click {button} sleep 0.1 keyup {keys}");
        self.press(x, y, &gesture.split(' ').collect::<Vec<_>>());
    }

    pub(super) fn press(&self, x: u32, y: u32, gesture: &[&str]) {
        let place = ["mousemove", &x.to_string(), &y.to_string()];
        self.act(&[&place, gesture].concat());
        settle();
    }

    pub fn point(&self, x: u32, y: u32) {
        self.act(&["mousemove", &x.to_string(), &y.to_string()]);
        thread::sleep(GESTURE);
    }
}

fn settle() {
    thread::sleep(GESTURE * slowness());
}
