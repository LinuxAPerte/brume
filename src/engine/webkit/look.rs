//! Tells whether a page can be put away without losing anything.

use std::rc::Rc;

use gtk::{gio, glib};
use serde_json::{Value, json};
use webkit::prelude::*;

use super::{view::WORLD, views::Page};

const LOOK: &str = include_str!("look.js");
/// Name of the handler that a frame calls when the user does something in it.
const HANDLER: &str = "used";
/// The engine only runs `look.js` in the page itself: its frames speak first.
const FRAMES: &str = r#"if (window !== top) {
  const tell = (what) => webkit.messageHandlers.used.postMessage(what);
  for (const name of ["input", "change"])
    addEventListener(name, (event) => event.isTrusted && tell("written"), true);
  // `work.js` does not run in a frame without an address: nothing is known of it.
  const hasWorked = () => globalThis.hasWorked?.(document.querySelector("canvas") !== null) ?? true;
  // Later, once `work.js` has counted this one.
  const look = () => (scrollY > 0 || hasWorked()) && tell("worked");
  for (const name of ["pointerdown", "keydown", "drop", "scroll"])
    addEventListener(name, () => setTimeout(look), true);
}"#;

/// Learns from now on what the user does in the frames.
pub fn watch(page: &Rc<Page>) {
    let Some(contents) = page.contents() else {
        return;
    };
    contents.add_script(&webkit::UserScript::for_world(
        FRAMES,
        webkit::UserContentInjectedFrames::AllFrames,
        webkit::UserScriptInjectionTime::Start,
        WORLD,
        &[],
        &[],
    ));
    contents.register_script_message_handler(HANDLER, Some(WORLD));
    let used = Rc::downgrade(page);
    contents.connect_script_message_received(Some(HANDLER), move |_, what| {
        if let Some(page) = used.upgrade() {
            page.is_unique.set(true);
            if what.to_str() == "written" {
                page.is_written.set(true);
            }
        }
    });
    let opened = Rc::downgrade(page);
    page.web.connect_load_changed(move |_, step| {
        if let (webkit::LoadEvent::Committed, Some(page)) = (step, opened.upgrade()) {
            page.is_written.set(false);
            page.is_unique.set(false);
        }
    });
}

/// Gives `done` what the blocker answers. A page that cannot be read is said to be unseen: the browser then leaves it alone.
pub fn look(page: &Rc<Page>, turn: u32, done: impl FnOnce(Value) + 'static) {
    let seen = page.clone();
    page.web.evaluate_javascript(
        LOOK,
        Some(WORLD),
        None,
        gio::Cancellable::NONE,
        move |answer: Result<_, glib::Error>| {
            let answer = answer.map(|answer| answer.to_str()).unwrap_or_default();
            let Ok(mut answer) = serde_json::from_str::<Value>(&answer) else {
                return done(json!({ "event": "unseen", "tab": seen.id, "turn": turn }));
            };
            let off = webkit::MediaCaptureState::None;
            let web = &seen.web;
            let is_calling =
                web.camera_capture_state() != off || web.microphone_capture_state() != off;
            let is_busy = seen.is_written.get() || web.is_playing_audio() || is_calling;
            answer["turn"] = turn.into();
            if seen.is_written.get() {
                // `look.js` does not see the frames.
                answer["isTyped"] = true.into();
            }
            done(describe(answer, seen.id, is_busy, seen.is_unique.get()));
        },
    );
}

/// The message that the browser expects, from what `look.js` answered.
fn describe(mut answer: Value, tab: i64, is_busy: bool, is_unique: bool) -> Value {
    for (name, is_true) in [("isBusy", is_busy), ("isUnique", is_unique)] {
        if is_true {
            answer[name] = true.into();
        }
    }
    // Only useful to replace the process that draws, which never happens here: the answer forbids it.
    answer["draws"] = true.into();
    answer["quiet"] = 0.into();
    answer["event"] = "seen".into();
    answer["tab"] = tab.into();
    answer
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::privacy::blocker::Message;

    /// An answer of `look.js`.
    const ANSWER: &str = r#"{"isTyped":false,"isBusy":false,"hasOpener":true,"x":0,"y":12.5,"isUnique":false,"storage":null}"#;

    #[test]
    fn the_browser_understands_what_is_said_about_a_page() {
        let answer: Value = serde_json::from_str(ANSWER).unwrap();
        for name in answer.as_object().unwrap().keys() {
            assert!(LOOK.contains(&format!("    {name}: ")), "{name}");
        }
        for (is_written, is_unique) in [(false, false), (false, true), (true, true)] {
            let mut message = describe(answer.clone(), 7, is_written, is_unique);
            message["turn"] = 3.into();
            let Message::Seen(seen) = serde_json::from_value(message).unwrap() else {
                panic!("another message");
            };
            assert_eq!((seen.tab, seen.is_busy), (7, is_written));
            assert_eq!(seen.is_unique, is_unique);
            assert_eq!((seen.has_opener, seen.y), (true, 12.5));
        }
    }
}
