//! A small client of the DevTools protocol, which drives the pages and the interface.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    thread,
    time::Duration,
};

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket};

use super::wait_for;

/// Longest time left to one answer.
const PATIENCE: Duration = Duration::from_secs(20);

pub struct Devtools {
    socket: RefCell<WebSocket<TcpStream>>,
    last_id: Cell<u64>,
    /// Session of each known target.
    sessions: RefCell<HashMap<String, String>>,
    /// Errors that no script caught, in the sessions that report them.
    exceptions: RefCell<Vec<String>>,
    /// Requests that failed, once `note_failures` was called.
    failures: RefCell<Vec<String>>,
}

impl Devtools {
    /// Connects to the engine, or returns `None` when it is not there yet.
    pub fn connect(port: u16) -> Option<Self> {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let version = get(address, "/json/version")?;
        let url = version["webSocketDebuggerUrl"].as_str()?.to_owned();
        let stream = TcpStream::connect(address).ok()?;
        stream.set_read_timeout(Some(PATIENCE)).ok()?;
        let (socket, _) = tungstenite::client(url, stream).ok()?;
        Some(Self {
            socket: RefCell::new(socket),
            last_id: Cell::new(0),
            sessions: RefCell::default(),
            exceptions: RefCell::default(),
            failures: RefCell::default(),
        })
    }

    pub fn call(
        &self,
        session: Option<&str>,
        method: &str,
        params: Value,
    ) -> Result<Value, String> {
        let id = self.send(session, method, params)?;
        let failed = |error: tungstenite::Error| format!("{method}: {error}");
        let mut socket = self.socket.borrow_mut();
        loop {
            let Message::Text(text) = socket.read().map_err(failed)? else {
                continue;
            };
            let answer: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
            if let Some(session) = self.note(&answer) {
                let order = json!({ "id": 0, "method": "Network.enable", "sessionId": session, "params": {} });
                socket
                    .send(Message::text(order.to_string()))
                    .map_err(failed)?;
            }
            if answer["id"] == id {
                return match answer.get("error") {
                    Some(error) => Err(format!("{method}: {error}")),
                    None => Ok(answer["result"].clone()),
                };
            }
        }
    }

    /// Remembers what the engine tells by itself. Gives the session of a new view, whose requests must be followed too.
    fn note(&self, event: &Value) -> Option<String> {
        let details = &event["params"];
        match event["method"].as_str()? {
            "Runtime.exceptionThrown" => {
                let exception = details["exceptionDetails"].to_string();
                self.exceptions.borrow_mut().push(exception);
            }
            "Network.loadingFailed" => {
                let failure = format!("{} {}", details["type"], details["errorText"]);
                self.failures.borrow_mut().push(failure);
            }
            "Target.attachedToTarget" if details["targetInfo"]["type"] == "page" => {
                return details["sessionId"].as_str().map(str::to_owned);
            }
            _ => {}
        }
        None
    }

    fn send(&self, session: Option<&str>, method: &str, params: Value) -> Result<u64, String> {
        let id = self.last_id.get() + 1;
        self.last_id.set(id);
        let mut message = json!({ "id": id, "method": method, "params": params });
        if let Some(session) = session {
            message["sessionId"] = json!(session);
        }
        self.socket
            .borrow_mut()
            .send(Message::text(message.to_string()))
            .map_err(|error| format!("{method}: {error}"))?;
        Ok(id)
    }

    /// Addresses and identifiers of the open views.
    pub fn targets(&self) -> Vec<(String, String)> {
        let answer = self.call(None, "Target.getTargets", json!({}));
        let list = answer.ok().and_then(|answer| {
            let list = answer["targetInfos"].as_array()?;
            let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
            Some(
                list.iter()
                    .map(|target| (text(&target["url"]), text(&target["targetId"])))
                    .collect(),
            )
        });
        list.unwrap_or_default()
    }

    /// Waits for a view whose address satisfies `is_wanted`.
    #[track_caller]
    pub fn page(&self, what: &str, is_wanted: impl Fn(&str) -> bool) -> Page<'_> {
        let target = wait_for(what, || {
            let mut targets = self.targets().into_iter();
            targets.find(|(url, _)| is_wanted(url)).map(|(_, id)| id)
        });
        let known = self.sessions.borrow().get(&target).cloned();
        let session = known.unwrap_or_else(|| {
            let answer = self
                .call(
                    None,
                    "Target.attachToTarget",
                    json!({ "targetId": target, "flatten": true }),
                )
                .expect("the view accepts a session");
            let session = answer["sessionId"].as_str().unwrap_or_default().to_owned();
            self.sessions.borrow_mut().insert(target, session.clone());
            session
        });
        Page {
            devtools: self,
            session,
        }
    }

    /// A test that fails also says, with the words of the engine, why requests failed in the views to come.
    pub fn note_failures(&self) {
        let every = json!({ "autoAttach": true, "waitForDebuggerOnStart": false, "flatten": true });
        let _ = self.call(None, "Target.setAutoAttach", every);
    }

    pub fn exceptions(&self) -> Vec<String> {
        self.exceptions.borrow().clone()
    }

    /// Waits until the engine closes the connection, when it stops.
    pub fn wait_for_end(&self) {
        while self.socket.borrow_mut().read().is_ok() {}
    }
}

impl Drop for Devtools {
    fn drop(&mut self) {
        let failures = self.failures.borrow();
        if thread::panicking() && !failures.is_empty() {
            println!("requests that failed: {failures:?}");
        }
    }
}

fn get(address: SocketAddr, path: &str) -> Option<Value> {
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(1)).ok()?;
    stream.set_read_timeout(Some(PATIENCE)).ok()?;
    write!(
        stream,
        "GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    // The engine keeps the connection open after the answer.
    let (mut answer, mut part) = (Vec::new(), [0; 4096]);
    loop {
        let count = stream.read(&mut part).ok().filter(|&count| count > 0)?;
        answer.extend_from_slice(&part[..count]);
        let body = answer.windows(4).position(|end| end == b"\r\n\r\n");
        if let Some(value) = body.and_then(|end| serde_json::from_slice(&answer[end + 4..]).ok()) {
            return Some(value);
        }
    }
}

/// One view: a web page or the interface.
pub struct Page<'a> {
    devtools: &'a Devtools,
    session: String,
}

impl Page<'_> {
    /// Stops the process of the page, which cannot answer.
    pub fn crash(&self) {
        let sent = self
            .devtools
            .send(Some(&self.session), "Page.crash", json!({}));
        sent.expect("the page receives the command");
    }

    pub fn try_call(&self, method: &str, params: Value) -> Result<Value, String> {
        self.devtools.call(Some(&self.session), method, params)
    }

    #[track_caller]
    pub fn call(&self, method: &str, params: Value) -> Value {
        match self.try_call(method, params) {
            Ok(answer) => answer,
            Err(error) => panic!("{error}"),
        }
    }

    /// Runs a script and returns its value, once settled if it is a promise.
    pub fn try_eval(&self, script: &str) -> Result<Value, String> {
        let answer = self.try_call(
            "Runtime.evaluate",
            json!({ "expression": script, "awaitPromise": true, "returnByValue": true }),
        )?;
        match answer.get("exceptionDetails") {
            Some(details) => Err(format!("{script}: {details}")),
            None => Ok(answer["result"]["value"].clone()),
        }
    }

    #[track_caller]
    pub fn eval(&self, script: &str) -> Value {
        match self.try_eval(script) {
            Ok(value) => value,
            Err(error) => panic!("{error}"),
        }
    }

    /// Waits until a script gives something true.
    #[track_caller]
    pub fn until(&self, script: &str) {
        wait_for(script, || {
            // The script fails while the page is being replaced.
            let value = self.try_eval(&format!("Boolean({script})")).ok()?;
            (value == true).then_some(())
        });
    }

    /// Clicks with the left button in the middle of an element, like a user would.
    #[track_caller]
    pub fn click(&self, selector: &str) {
        self.press_mouse(selector, "left", 1, 0);
    }

    #[track_caller]
    pub fn ctrl_click(&self, selector: &str) {
        self.press_mouse(selector, "left", 1, 2);
    }

    #[track_caller]
    pub fn middle_click(&self, selector: &str) {
        self.press_mouse(selector, "middle", 4, 0);
    }

    #[track_caller]
    pub fn right_click(&self, selector: &str) {
        self.press_mouse(selector, "right", 2, 0);
    }

    /// Waits until a button that gives something answers, and goes over it like somebody who has read the question.
    #[track_caller]
    pub fn aim(&self, selector: &str) {
        self.until(&format!(
            "document.querySelector('{selector}')?.matches('[data-gives]:not([data-waits])')"
        ));
        for shift in [-10.0, 0.0] {
            let middle = self.middle_of(selector);
            let x = middle[0].as_f64().unwrap() + shift;
            self.call(
                "Input.dispatchMouseEvent",
                json!({ "type": "mouseMoved", "x": x, "y": middle[1], "button": "none" }),
            );
        }
    }

    /// Clicks on a button that gives something: a quicker click is ignored.
    #[track_caller]
    pub fn allow(&self, selector: &str) {
        self.aim(selector);
        self.click(selector);
    }

    /// The middle of an element, once the page has been drawn again: the engine ignores the mouse before the first
    /// time, and puts together the movements between two of them.
    #[track_caller]
    fn middle_of(&self, selector: &str) -> Value {
        self.eval(&format!(
            "new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => {{
               const box = document.querySelector('{selector}').getBoundingClientRect();
               done([box.x + box.width / 2, box.y + box.height / 2]);
             }})))"
        ))
    }

    /// Presses Enter on the element that has the keyboard.
    #[track_caller]
    pub fn enter(&self, is_repeated: bool) {
        for kind in ["keyDown", "keyUp"] {
            self.call(
                "Input.dispatchKeyEvent",
                json!({
                    "type": kind, "key": "Enter", "code": "Enter", "text": "\r",
                    "windowsVirtualKeyCode": 13, "autoRepeat": is_repeated,
                }),
            );
        }
    }

    #[track_caller]
    /// The button on the side of the mouse.
    pub fn go_with_the_mouse(&self, selector: &str, is_back: bool) {
        let (button, buttons) = if is_back {
            ("back", 8)
        } else {
            ("forward", 16)
        };
        self.press_mouse(selector, button, buttons, 0);
    }

    fn press_mouse(&self, selector: &str, button: &str, buttons: u8, modifiers: u8) {
        let middle = self.middle_of(selector);
        for (kind, buttons) in [
            ("mouseMoved", 0),
            ("mousePressed", buttons),
            ("mouseReleased", 0),
        ] {
            let button = if kind == "mouseMoved" { "none" } else { button };
            self.call(
                "Input.dispatchMouseEvent",
                json!({
                    "type": kind, "x": middle[0], "y": middle[1],
                    "button": button, "buttons": buttons, "clickCount": 1, "modifiers": modifiers,
                }),
            );
        }
    }

    /// Types a text in the element that has the keyboard.
    #[track_caller]
    pub fn type_text(&self, text: &str) {
        self.call("Input.insertText", json!({ "text": text }));
    }
}
