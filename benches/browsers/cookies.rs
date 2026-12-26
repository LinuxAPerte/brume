//! The banners that ask for cookies, which many sites put in front of their page.

use std::{
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use super::{Session, devtools::Devtools, text};

/// "Continue without accepting" and "I do not agree" are other answers.
const ACCEPT: &str = r"^(?![^]*\b(sans|not|without)\b)[^]*(accept|agree)";
/// A page that is pressed many times is not an ordinary one.
const MOST_PRESSES: usize = 2;
/// Smallest frame that can hold a banner, in pixels.
const SMALLEST: (f64, f64) = (200.0, 80.0);

/// Expression that gives the button on screen whose text has some of these words.
pub fn button(words: &str) -> String {
    format!(
        "[...document.querySelectorAll('button')].find((button) =>
           button.checkVisibility() && /{words}/i.test(`${{button.ariaLabel ?? ''}} ${{button.innerText}}`))"
    )
}

/// The page in front, with the connection that reads it.
struct Front {
    devtools: Devtools,
    session: String,
}

impl Session<'_> {
    /// Accepts the cookies of the page in front with a real press, if it asks for them before `end`, and
    /// returns at `end`. Gives `None` without a banner, and tells otherwise if the banner went away.
    pub fn accept_cookies(&self, address: &str, end: Instant) -> Option<bool> {
        let mut front = None;
        let mut presses = 0;
        let mut is_gone = None;
        while Instant::now() < end {
            thread::sleep(Duration::from_millis(500));
            front = front.or_else(|| Front::connect(self.port(), address));
            let Some(page) = &front else { continue };
            let found = page.accept_button();
            is_gone = (presses > 0).then_some(found.is_none());
            if let Some((x, y, words)) = found
                && presses < MOST_PRESSES
            {
                println!("{}, {address}: \"{words}\" is pressed", self.browser.name);
                page.press(x, y);
                presses += 1;
                is_gone = Some(false);
            }
        }
        is_gone
    }
}

impl Front {
    fn connect(port: u16, address: &str) -> Option<Self> {
        let devtools = Devtools::connect(port)?;
        let mut targets = devtools.targets().into_iter();
        let (_, target) = targets.find(|(url, _)| url.starts_with(address))?;
        let session = attach(&devtools, &target)?;
        let page = Self { devtools, session };
        page.call("DOM.enable", json!({}))?;
        Some(page)
    }

    fn call(&self, method: &str, params: Value) -> Option<Value> {
        self.devtools.call(Some(&self.session), method, params).ok()
    }

    /// Middle of the button in the window, and its text. The banner is often in a frame of another site.
    fn accept_button(&self) -> Option<(f64, f64, String)> {
        let find = format!(
            "(() => {{
               const button = {};
               if (!button) return null;
               const box = button.getBoundingClientRect();
               return [box.x + box.width / 2, box.y + box.height / 2, button.innerText.trim()];
             }})()",
            button(ACCEPT)
        );
        let evaluate = |session: &str, context: Option<&Value>| {
            let mut params = json!({ "expression": find, "returnByValue": true });
            if let Some(context) = context {
                params["contextId"] = context.clone();
            }
            let answer = self
                .devtools
                .call(Some(session), "Runtime.evaluate", params);
            let found = answer.ok()?["result"]["value"].take();
            Some((found[0].as_f64()?, found[1].as_f64()?, text(&found[2])))
        };
        if let Some(found) = evaluate(&self.session, None) {
            return Some(found);
        }
        let tree = self.call("Page.getFrameTree", json!({}))?;
        let mut near = Vec::new();
        frames_below(&tree["frameTree"], &mut near);
        let near = near.into_iter().filter_map(|frame| {
            let corner = self.corner(&frame)?;
            // With a name, the same context serves each time.
            let world = json!({ "frameId": frame, "worldName": "cookies" });
            let world = self.call("Page.createIsolatedWorld", world)?;
            let found = evaluate(&self.session, Some(&world["executionContextId"]))?;
            Some((corner, found))
        });
        // The frames of the other sites have their own process, and their target has the name of the frame.
        let targets = self.devtools.targets().into_iter();
        let far = targets.filter_map(|(_, target)| {
            let corner = self.corner(&target)?;
            let session = attach(&self.devtools, &target)?;
            Some((corner, evaluate(&session, None)?))
        });
        let ((left, top), (x, y, words)) = near.chain(far).next()?;
        Some((left + x, top + y, words))
    }

    /// Top left corner of a frame of this page, if it is large enough for a banner.
    fn corner(&self, frame: &str) -> Option<(f64, f64)> {
        let owner = self.call("DOM.getFrameOwner", json!({ "frameId": frame }))?;
        let node = json!({ "backendNodeId": owner["backendNodeId"] });
        let model = self.call("DOM.getBoxModel", node)?["model"].take();
        let is_large =
            model["width"].as_f64()? >= SMALLEST.0 && model["height"].as_f64()? >= SMALLEST.1;
        let corner = (model["content"][0].as_f64()?, model["content"][1].as_f64()?);
        is_large.then_some(corner)
    }

    fn press(&self, x: f64, y: f64) {
        for (kind, button, buttons) in [
            ("mouseMoved", "none", 0),
            ("mousePressed", "left", 1),
            ("mouseReleased", "left", 0),
        ] {
            let event = json!({
                "type": kind, "x": x, "y": y,
                "button": button, "buttons": buttons, "clickCount": 1,
            });
            self.call("Input.dispatchMouseEvent", event);
        }
    }
}

fn attach(devtools: &Devtools, target: &str) -> Option<String> {
    let params = json!({ "targetId": target, "flatten": true });
    let answer = devtools.call(None, "Target.attachToTarget", params).ok()?;
    answer["sessionId"].as_str().map(str::to_owned)
}

/// Identifiers of the frames inside another one, at any depth.
fn frames_below(tree: &Value, frames: &mut Vec<String>) {
    for child in tree["childFrames"].as_array().into_iter().flatten() {
        frames.push(text(&child["frame"]["id"]));
        frames_below(child, frames);
    }
}
