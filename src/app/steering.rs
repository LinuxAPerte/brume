//! What drives the browser in the tests, with the option `--steered`: requests on the standard input, answers on
//! the standard output, one line of JSON for each. Only the program that started this one holds the other ends.
//!
//! - `{"id": 1, "ask": "state"}`: everything that the interface knows, and what only the bars know.
//! - `{"id": 2, "ask": "parts"}`: what the bars show that can be used.
//! - `{"id": 3, "run": {"cmd": "new-tab"}}`: a command, in the words of the interface.
//! - `{"id": 4, "press": "Menu"}`: a click in the middle of a part of the bars.
//! - `{"id": 5, "tell": "newer-engine"}`: what Windows says when it has corrected the engine.
//!
//! The answer comes once everything that the request caused at once is over.

use std::{
    io::{self, BufRead, Write},
    thread,
};

use serde::Deserialize;
use serde_json::{Value, json};

use super::{App, queue::Event};
use crate::engine::ViewEvent;

#[derive(Deserialize)]
struct Request {
    id: u64,
    #[serde(flatten)]
    order: Order,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Order {
    Ask(Subject),
    Run(Value),
    Press(String),
    Tell(News),
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum News {
    NewerEngine,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Subject {
    State,
    Parts,
}

fn answer(id: u64, value: &Value) {
    let mut output = io::stdout().lock();
    // The tests may already be over.
    let _ = writeln!(output, "{}", json!({ "id": id, "answer": value }));
    let _ = output.flush();
}

impl App {
    /// Listens on another thread until the input is closed.
    pub(super) fn listen_to_tests(&self) {
        let remote = self.queue.remote();
        thread::spawn(move || {
            for line in io::stdin().lock().lines().map_while(Result::ok) {
                match serde_json::from_str::<Request>(&line) {
                    Ok(request) => remote.run(move |app| app.obey(request)),
                    Err(error) => eprintln!("{error}: {line}"),
                }
            }
        });
    }

    fn obey(&mut self, Request { id, order }: Request) {
        let mut found = true;
        match order {
            Order::Ask(_) => {}
            Order::Run(ref command) => {
                let message = ViewEvent::Message(command.to_string());
                self.queue.push(Event::Interface(message));
            }
            Order::Press(ref part) => {
                found = self
                    .native
                    .as_ref()
                    .is_some_and(|native| native.bars.press(part));
            }
            Order::Tell(News::NewerEngine) => self.queue.then(App::find_newer_engine),
        }
        // After what is already waiting.
        self.queue.then(move |app| {
            let value = match order {
                Order::Ask(Subject::State) => app.whole_state(),
                Order::Ask(Subject::Parts) => app
                    .native
                    .as_ref()
                    .map_or(Value::Null, |native| native.bars.parts()),
                Order::Run(_) | Order::Press(_) | Order::Tell(_) => json!(found),
            };
            answer(id, &value);
        });
    }
}
