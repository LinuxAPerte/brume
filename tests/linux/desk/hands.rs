//! The mouse and the keyboard of the person who uses Brume.

use std::{process::Command, thread};

use super::{Desk, GESTURE, on_display};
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

    /// Where the button that allows is, in the question of a page.
    pub fn allow_place(&self) -> (u32, u32) {
        if self.has_option("--native") {
            (700, 172)
        } else {
            (762, 216)
        }
    }

    /// Presses the button that allows, like somebody who has read the question: a quicker click is ignored.
    pub fn allow(&self) {
        let (x, y) = self.allow_place();
        self.point(x - 30, y);
        self.click(x, y);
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

    /// Slowly: the engine wants to see the mouse move before it takes a link.
    pub fn drag(&self, from: (u32, u32), to: (u32, u32)) {
        let (x, y) = (from.0.to_string(), from.1.to_string());
        self.act(&["mousemove", &x, &y, "sleep", "0.2", "mousedown", "1"]);
        for step in 1..=12 {
            let at = |from: u32, to: u32| ((from * (12 - step) + to * step) / 12).to_string();
            let (x, y) = (at(from.0, to.0), at(from.1, to.1));
            self.act(&["mousemove", &x, &y, "sleep", "0.05"]);
        }
        self.act(&["sleep", "0.4", "mouseup", "1"]);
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
