//! The bars that Brume draws itself, with the option `--native`. There is no page of the interface to ask, so the program
//! answers the requests of `src/app/steering.rs`: they go to its standard input, and it answers in the file of its output.
//! The same tests can then use both interfaces: `BRUME_OPTIONS=--native` chooses this one for all of them.

use std::{
    cell::{Cell, RefCell},
    fs::File,
    io::{PipeReader, PipeWriter, Read, Write, pipe},
    path::Path,
    thread,
    time::Duration,
};

use serde_json::{Value, json};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_SHIFT;

use super::{Browser, devtools::Page, keyboard, screen, wait_for, wait_until};

/// Longer than the time during which a button that gives something refuses a click.
const READING: Duration = Duration::from_millis(900);

/// Time for a page to receive a letter.
const LETTER: Duration = Duration::from_millis(30);

/// How the answers of the program start, among what it prints.
pub const ANSWER: &str = "{\"answer\":";

pub struct Channel {
    orders: RefCell<PipeWriter>,
    count: Cell<u64>,
    output: RefCell<File>,
    /// The last line may not be whole yet.
    unread: RefCell<Vec<u8>>,
}

impl Channel {
    /// The other end is for the standard input of the program.
    pub fn new() -> (PipeReader, impl FnOnce(&Path) -> Self) {
        let (input, orders) = pipe().expect("a pipe can be created");
        let listen = |output: &Path| Self {
            orders: RefCell::new(orders),
            count: Cell::new(0),
            output: RefCell::new(File::open(output).expect("the program can be heard")),
            unread: RefCell::default(),
        };
        (input, listen)
    }

    /// Gives the number of the answer to come.
    pub fn order(&self, order: Value) -> u64 {
        let id = self.count.get() + 1;
        self.count.set(id);
        let mut request = order;
        request["id"] = id.into();
        writeln!(self.orders.borrow_mut(), "{request}").expect("the program listens");
        id
    }

    /// The answer comes once everything that the request caused at once is over.
    #[track_caller]
    pub fn ask(&self, order: Value) -> Value {
        let id = self.order(order);
        wait_for("the answer of the program", || self.heard(id))
    }

    fn heard(&self, id: u64) -> Option<Value> {
        let mut unread = self.unread.borrow_mut();
        self.output.borrow_mut().read_to_end(&mut unread).ok()?;
        let whole = unread.iter().rposition(|&byte| byte == b'\n')? + 1;
        let lines: Vec<u8> = unread.drain(..whole).collect();
        let mut answers = lines.split(|&byte| byte == b'\n').filter_map(|line| {
            let answer = line.starts_with(ANSWER.as_bytes());
            serde_json::from_slice(line).ok().filter(|_| answer)
        });
        answers
            .find(|answer: &Value| answer["id"] == id)
            .map(|mut answer| answer["answer"].take())
    }

    #[track_caller]
    pub fn state(&self) -> Value {
        self.ask(json!({ "ask": "state" }))
    }
}

/// A command, in the words of the interface.
pub fn command(name: &str, data: Value) -> Value {
    let mut command = data;
    command["cmd"] = name.into();
    json!({ "run": command })
}

impl Browser<'_> {
    /// Says what the system would say.
    #[track_caller]
    pub fn tell(&self, news: &str) {
        self.channel().ask(json!({ "tell": news }));
    }

    pub fn is_native(&self) -> bool {
        self.channel.is_some()
    }

    #[track_caller]
    fn channel(&self) -> &Channel {
        self.channel.as_ref().expect("the option --native")
    }

    #[track_caller]
    pub fn parts(&self) -> Value {
        self.channel().ask(json!({ "ask": "parts" }))
    }

    /// Something that the drawn bars show, with its name and its place.
    #[track_caller]
    pub fn part(&self, id: &str) -> Option<Value> {
        let parts = self.parts();
        let mut parts = parts.as_array().into_iter().flatten();
        parts.find(|part| part["id"] == id).cloned()
    }

    /// The names of the parts of the same kind, in their order.
    #[track_caller]
    pub fn names_of(&self, kind: &str) -> Vec<String> {
        let parts = self.parts();
        let parts = parts.as_array().into_iter().flatten();
        parts
            .filter(|part| part["id"].as_str().is_some_and(|id| id.starts_with(kind)))
            .filter_map(|part| part["name"].as_str().map(str::to_owned))
            .collect()
    }

    #[track_caller]
    pub fn has_part(&self, id: &str) -> bool {
        self.part(id).is_some()
    }

    /// Clicks on a part of the drawn bars, like the mouse.
    #[track_caller]
    pub fn click_on_part(&self, id: &str) {
        self.aim_at_part(id);
        self.click_again_on_part(id);
    }

    /// Uses a button of the last file in the drawn list of the downloads, which is opened when it is not there.
    #[track_caller]
    pub fn use_last_file(&self, action: &str) {
        if !self.has_part("ListFrame") {
            self.run("downloads");
        }
        let button = format!("UseDownload({}, {action})", self.get("S.downloads[0].id"));
        wait_until(&format!("the button {button}"), || {
            self.part(&button)
                .is_some_and(|part| part["enabled"] == true)
        });
        if action == "Keep" {
            self.allow_part(&button);
        } else {
            self.click_on_part(&button);
        }
    }

    /// The same with the right button, at a place in pixels of the window.
    pub fn right_click_at(&self, x: i32, y: i32) {
        self.desktop.run(move || screen::right_click((x, y)));
    }

    #[track_caller]
    pub fn right_click_on_part(&self, id: &str) {
        let (x, y) = self.middle_of(id);
        self.right_click_at(x, y);
    }

    /// The same after some time to read: a quicker click on what gives something is ignored.
    #[track_caller]
    pub fn allow_part(&self, id: &str) {
        thread::sleep(READING);
        self.click_on_part(id);
    }

    /// The same with a mouse that is already there, and that nobody moves.
    #[track_caller]
    pub fn click_again_on_part(&self, id: &str) {
        let place = self.middle_of(id);
        self.desktop.run(move || screen::click_at(place));
    }

    /// Goes over a part without a click.
    #[track_caller]
    pub fn aim_at_part(&self, id: &str) {
        let place = self.middle_of(id);
        self.desktop.run(move || screen::reach(place));
    }

    #[track_caller]
    fn middle_of(&self, id: &str) -> (i32, i32) {
        let part = self.part(id).unwrap_or_else(|| panic!("no {id}"));
        let number = |index: usize| part["area"][index].as_i64().unwrap() as i32;
        (number(0) + number(2) / 2, number(1) + number(3) / 2)
    }

    /// Types a text with the keys that give it on the keyboard of the user, in what has the keyboard.
    pub fn type_keys(&self, text: &str) {
        for sign in text.chars() {
            let (key, has_shift) = self.desktop.run(move || keyboard::key_of(sign));
            let modifiers: &[_] = if has_shift { &[VK_SHIFT] } else { &[] };
            // The key becomes a letter in a second message, behind the ones that already wait: a quick Enter would come first.
            // The browser also has to read it before Shift is released.
            self.hold(modifiers, key, || match &self.channel {
                Some(channel) => (0..2).for_each(|_| drop(channel.state())),
                None => thread::sleep(LETTER),
            });
        }
    }

    /// What is typed in the address or in the page of a new tab: the first line of the drawn list repeats it.
    #[track_caller]
    pub fn typed(&self) -> Option<String> {
        let line = self.part("Result(0)")?;
        let (text, _) = line["name"].as_str()?.split_once(", ")?;
        Some(text.to_owned())
    }

    /// Types letters, and checks that the field of the drawn bars gets them after what it had.
    #[track_caller]
    pub fn type_in_bars(&self, letters: &str, whole: &str) {
        self.type_keys(letters);
        wait_until(&format!("{whole} in the field"), || {
            self.typed().as_deref() == Some(whole)
        });
    }

    /// Waits for a short message, known by its code in the page of the interface and by its first words in the drawn bars.
    #[track_caller]
    pub fn wait_for_message(&self, code: &str, words: &str) {
        if self.is_native() {
            wait_until(words, || {
                let messages = self.names_of("Notice");
                messages.iter().any(|message| message.starts_with(words))
            });
        } else {
            self.until(&format!("V.toast?.code === '{code}'"));
        }
    }

    /// A short message is on the screen.
    #[track_caller]
    pub fn has_message(&self) -> bool {
        if self.is_native() {
            self.has_part("CloseToast")
        } else {
            self.get("Boolean(document.querySelector('.toast'))") == true
        }
    }

    /// See `Devtools::note_failures`.
    pub fn note_failures(&self) {
        self.devtools.note_failures();
    }

    /// The panels that Brume does not draw yet use a page, in a process of its own.
    pub fn has_page_of_the_interface(&self) -> bool {
        let targets = self.devtools.targets();
        targets.iter().any(|(url, _)| url.contains("brume.invalid"))
    }

    /// The page where the expressions of the tests are evaluated, and what each of them needs. The bars that Brume draws have
    /// no page: any other one can do it, and the one of the blocker is always there.
    #[track_caller]
    pub(super) fn evaluator(&self, expression: &str) -> (Page<'_>, String) {
        let Some(channel) = &self.channel else {
            return (self.interface(), super::with_state(expression));
        };
        let is_of_page = ["document.", "V.", "window.", "getComputedStyle"];
        assert!(
            // `S.window.` is a part of the state.
            !is_of_page
                .iter()
                .any(|name| expression.replace("S.window.", "").contains(name)),
            "the drawn bars have no page: {expression}"
        );
        let state = channel.state();
        (self.blocker(), format!("((S) => ({expression}))({state})"))
    }
}
