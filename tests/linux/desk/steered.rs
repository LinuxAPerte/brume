//! What a program says of itself, and the parts of the bars that it draws, with the option `--steered`: see
//! `src/app/steering.rs`.

use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, ChildStdout},
};

use serde_json::{Value, json};

use super::Desk;

pub struct Channel {
    orders: ChildStdin,
    answers: BufReader<ChildStdout>,
    count: u64,
}

impl Channel {
    pub fn of(program: &mut Child) -> Option<Self> {
        Some(Self {
            orders: program.stdin.take()?,
            answers: BufReader::new(program.stdout.take()?),
            count: 0,
        })
    }

    fn ask(&mut self, order: Value) -> Value {
        self.count += 1;
        let mut request = order;
        request["id"] = self.count.into();
        writeln!(self.orders, "{request}").expect("the program listens");
        let mut line = String::new();
        // The services of the session, such as the one of the screen readers, write there too.
        while !line.starts_with('{') {
            line.clear();
            let length = self.answers.read_line(&mut line).unwrap();
            assert_ne!(length, 0, "the program has stopped");
        }
        let mut answer: Value = serde_json::from_str(&line).expect("an answer");
        assert_eq!(answer["id"], self.count);
        answer["answer"].take()
    }
}

impl Desk {
    /// Asks the program itself.
    pub fn ask(&self, order: Value) -> Value {
        let channel = self.channel.as_ref().expect("the option --steered");
        channel.borrow_mut().ask(order)
    }

    pub fn state(&self) -> Value {
        self.ask(json!({ "ask": "state" }))
    }

    /// Gives the program a command, in the words of the interface.
    pub fn run(&self, command: Value) {
        self.ask(json!({ "run": command }));
    }

    /// Clicks with the mouse on a part of the bars that Brume draws.
    pub fn click_on_part(&self, name: &str) {
        let (x, y) = self.middle_of(name);
        self.click(x, y);
    }

    /// Of a part of the native bars, on the screen.
    pub fn middle_of(&self, name: &str) -> (u32, u32) {
        let parts = self.ask(json!({ "ask": "parts" }));
        let mut parts = parts.as_array().into_iter().flatten();
        let part = parts.find(|part| part["id"] == name);
        let area = &part.unwrap_or_else(|| panic!("no {name}"))["area"];
        let number = |index: usize| area[index].as_i64().unwrap() as i32;
        let (left, top) = self.corner();
        let (x, y) = (
            left + number(0) + number(2) / 2,
            top + number(1) + number(3) / 2,
        );
        (x as u32, y as u32)
    }

    /// A place of the window, on the screen.
    pub fn on_page(&self, x: u32, y: u32) -> (u32, u32) {
        let (left, top) = self.corner();
        (left as u32 + x, top as u32 + y)
    }

    /// Clicks with a button of the mouse in the page.
    pub fn click_on_page(&self, button: u32) {
        let (left, top) = self.corner();
        let button = button.to_string();
        self.press(left as u32 + 500, top as u32 + 300, &["click", &button]);
    }

    /// The same with the first button, then keys one after the other. As in `quickly_press`, nothing waits here for the
    /// end of the gesture: on a busy computer that wait is longer than what Brume shows for a few seconds.
    pub fn quickly_click_on_page_and_press(&self, keys: &[&str]) {
        let (left, top) = self.corner();
        let (x, y) = ((left + 500).to_string(), (top + 300).to_string());
        self.act(&["mousemove", &x, &y, "click", "1", "sleep", "0.2"]);
        self.quickly_press(keys);
    }

    pub fn quickly_press(&self, keys: &[&str]) {
        if !keys.is_empty() {
            self.act(&[&["key", "--clearmodifiers"], keys].concat());
        }
    }
}
