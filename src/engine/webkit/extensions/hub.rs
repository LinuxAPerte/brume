//! Carries what the scripts of one extension say to each other, and keeps what they store.
//!
//! The engine only calls a script in the main frame of a page. Each script asks for its news instead, and has the answer once
//! there are some.
//!
//! Nothing that a script says of itself is believed. The engine tells which page speaks and its address, and a secret that
//! only the right script receives tells whether it is the page itself, not one of its frames.

mod storage;
mod tabs;

use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap},
    fs, mem,
    path::PathBuf,
    rc::Rc,
};

use ring::rand::{SecureRandom, SystemRandom};
use serde_json::{Map, Value, json};
use webkit::{javascriptcore as jsc, prelude::*};

use super::{super::views::Page, SCHEME, sites::Access, texts};

/// The background code in the place of the name of a frame. The name of a page always starts with its number.
const BACKGROUND: &str = "background";
pub const WINDOW: &str = "window";
const NOBODY: &str = "Could not establish connection. Receiving end does not exist.";

pub struct Hub {
    id: String,
    /// The file of what it stores, and the folder of its own files.
    storage: PathBuf,
    folder: PathBuf,
    /// Where it may add a style or a script by itself.
    pub access: Option<Access>,
    /// Knows the address of every tab, even on the sites that it did not ask for.
    sees_tabs: bool,
    areas: RefCell<Map<String, Value>>,
    frames: RefCell<BTreeMap<String, Frame>>,
    /// The questions that wait for an answer, and who can still give one.
    calls: RefCell<HashMap<u64, (Answer, Vec<String>)>>,
    /// The two ends of each open line.
    ports: RefCell<HashMap<String, [String; 2]>>,
    last: Cell<u64>,
    /// The scripts that the background code has just chosen.
    pub wanted: RefCell<Option<Vec<Value>>>,
    /// The address that one of its own pages has just asked to open.
    pub opened: RefCell<Option<String>>,
    /// What only the main frame of each view receives.
    proofs: RefCell<HashMap<String, String>>,
    /// The pages of the sites can read the area `session`, which Chrome keeps from them at first.
    is_session_shared: Cell<bool>,
}

/// Who speaks, as the engine tells it.
pub enum Speaker {
    Background,
    /// The small window of the extension, with its address.
    Window(String),
    /// One of the pages of the extension, in a tab.
    Own(Rc<Page>),
    /// Its scripts in the page of a site.
    Page(Rc<Page>),
}

/// A place where scripts of the extension run.
#[derive(Default)]
struct Frame {
    /// `None` for the background code and the small window.
    tab: Option<i64>,
    /// The background code or a page of the extension, not its scripts in the page of a site.
    is_own: bool,
    /// 0 for the page itself.
    number: u64,
    /// Told by the engine, or empty.
    url: String,
    news: Vec<Value>,
    asked: Option<Answer>,
}

struct Answer {
    reply: webkit::ScriptMessageReply,
    context: jsc::Context,
}

impl Answer {
    fn send(self, answer: &Value) {
        let text = jsc::Value::new_string(&self.context, Some(&answer.to_string()));
        self.reply.return_value(&text);
    }

    fn give(self, value: impl Into<Value>) {
        self.send(&json!({ "value": value.into() }));
    }

    fn refuse(self, reason: &str) {
        self.send(&json!({ "error": reason }));
    }
}

impl Hub {
    pub fn new(
        id: String,
        storage: PathBuf,
        folder: PathBuf,
        manifest: &Map<String, Value>,
    ) -> Rc<Self> {
        let kept = fs::read(&storage).ok();
        let areas = kept.and_then(|kept| serde_json::from_slice(&kept).ok());
        Rc::new(Self {
            id,
            storage,
            folder,
            access: Access::of(manifest),
            sees_tabs: texts(manifest.get("permissions")).contains(&"tabs".to_owned()),
            areas: RefCell::new(areas.unwrap_or_default()),
            frames: RefCell::default(),
            calls: RefCell::default(),
            ports: RefCell::default(),
            last: Cell::default(),
            wanted: RefCell::default(),
            opened: RefCell::default(),
            proofs: RefCell::default(),
            is_session_shared: Cell::default(),
        })
    }

    /// The background code is coming: what is said to it waits.
    pub fn expect(&self) {
        let mut frames = self.frames.borrow_mut();
        let frame = frames.entry(BACKGROUND.into()).or_default();
        frame.is_own = true;
    }

    /// Makes the secret of a view, which replaces the one before.
    pub fn prove(&self, place: String) -> String {
        let mut bytes = [0; 16];
        // Without it, the page is only treated as a frame.
        let _ = SystemRandom::new().fill(&mut bytes);
        let secret: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        self.proofs.borrow_mut().insert(place, secret.clone());
        secret
    }

    /// The small window is closed, or a tab left the page of the extension: nobody waits for its answers.
    pub fn leave(&self, place: &str) {
        self.proofs.borrow_mut().remove(place);
        let within = format!("{place}/");
        self.forget(|key, _| key != place && !key.starts_with(&within));
    }

    /// The user pressed its button, which opens nothing.
    pub fn press(&self) {
        let mut pages = Self::pages();
        if let Some(page) = pages.find(|page| page.web.is_mapped()) {
            self.tell(
                BACKGROUND,
                json!({ "kind": "pressed", "tab": self.describe(&page) }),
            );
        }
    }

    fn next(&self) -> u64 {
        self.last.set(self.last.get() + 1);
        self.last.get()
    }

    pub fn receive(
        &self,
        speaker: &Speaker,
        message: &jsc::Value,
        reply: &webkit::ScriptMessageReply,
    ) {
        let Some(context) = message.context() else {
            return;
        };
        let answer = Answer {
            reply: reply.clone(),
            context,
        };
        let Ok(mut said) = serde_json::from_str::<Value>(&message.to_str()) else {
            return answer.refuse("not a message");
        };
        let name = said["frame"].as_str().unwrap_or_default();
        let proof = said["proof"].as_str();
        let proves = |place: &str| {
            let proofs = self.proofs.borrow();
            proof.is_some() && proofs.get(place).map(String::as_str) == proof
        };
        let (key, page, is_top) = match speaker {
            Speaker::Background => (BACKGROUND.to_owned(), None, true),
            Speaker::Window(address) => {
                let is_there = is_of(&self.id, address);
                (WINDOW.to_owned(), None, is_there && proves(WINDOW))
            }
            Speaker::Own(page) => {
                let is_there = is_of(&self.id, &page.address());
                let is_top = is_there && proves(&own_place(page.id));
                (format!("{}/own/{name}", page.id), Some(page), is_top)
            }
            Speaker::Page(page) => {
                let is_top = proves(&page.id.to_string());
                (format!("{}/page/{name}", page.id), Some(page), is_top)
            }
        };
        let is_own = !matches!(speaker, Speaker::Page(_));
        // A frame in one of its pages can hold any site.
        if is_own && !is_top {
            return answer.refuse("not a page of the extension");
        }
        let tab = page.map(|page| page.id);
        if let (true, Some(page)) = (is_top, page)
            && let Some(frame) = self.frames.borrow_mut().get_mut(&key)
            && origin(&frame.url) == origin(&page.address())
        {
            // A page changes the end of its address by itself.
            frame.url = page.address();
        }
        let port = said["port"].as_str().unwrap_or_default().to_owned();
        match said["op"].as_str().unwrap_or_default() {
            "next" => {
                let claimed = said["url"].as_str().unwrap_or_default();
                let url = match (speaker, page) {
                    (Speaker::Window(address), _) => address.clone(),
                    (_, Some(page)) if is_top => page.address(),
                    (_, Some(page)) if page.has_opened(claimed) => claimed.to_owned(),
                    (_, Some(_)) => String::new(),
                    (_, None) => format!("{SCHEME}://{}/", self.id),
                };
                let frame = Frame {
                    tab,
                    is_own,
                    url,
                    ..Frame::default()
                };
                self.listen(key, frame, is_top, said["arrives"] == true, answer);
            }
            "loaded" if is_top => {
                self.tell_visit(tab, "complete");
                answer.give(Value::Null);
            }
            "send" => {
                let targets = self.targets(&key, is_own, &said);
                if targets.is_empty() {
                    return answer.refuse(NOBODY);
                }
                let call = self.next();
                let sender = self.sender(&key);
                self.calls
                    .borrow_mut()
                    .insert(call, (answer, targets.clone()));
                for target in targets {
                    self.tell(
                        &target,
                        json!({ "kind": "message", "call": call, "message": said["message"], "sender": sender }),
                    );
                }
            }
            "answer" => {
                answer.give(Value::Null);
                self.answered(said["call"].as_u64().unwrap_or_default(), &key, &mut said);
            }
            // The name of a line belongs to those who opened it.
            "connect" if self.ports.borrow().contains_key(&port) => answer.refuse("already open"),
            "connect" => {
                answer.give(Value::Null);
                match self.targets(&key, is_own, &said).into_iter().next() {
                    Some(target) => {
                        let sender = self.sender(&key);
                        let ends = [key, target.clone()];
                        self.ports.borrow_mut().insert(port.clone(), ends);
                        self.tell(
                            &target,
                            json!({ "kind": "connect", "port": port, "name": said["name"], "sender": sender }),
                        );
                    }
                    None => self.tell(&key, json!({ "kind": "disconnect", "port": port })),
                }
            }
            "port" => {
                answer.give(Value::Null);
                let ends = self.ports.borrow().get(&port).cloned();
                if let Some(other) = ends.and_then(|ends| other(ends, &key)) {
                    self.tell(
                        &other,
                        json!({ "kind": "port", "port": port, "message": said["message"] }),
                    );
                }
            }
            "disconnect" => {
                answer.give(Value::Null);
                let ends = self.ports.borrow().get(&port).cloned();
                if let Some(other) = ends.and_then(|ends| other(ends, &key)) {
                    self.ports.borrow_mut().remove(&port);
                    self.tell(&other, json!({ "kind": "disconnect", "port": port }));
                }
            }
            "storage" if said["area"] == "session" && !self.hears_session(is_own) => {
                answer.refuse("Access to storage is not allowed from this context.");
            }
            "storage" => answer.give(self.store(&said)),
            // The pages only have what Chrome gives to a script of a page.
            _ if !is_own => answer.refuse("only for the extension itself"),
            "share-session" => {
                self.is_session_shared.set(said["isShared"] == true);
                answer.give(Value::Null);
            }
            "open" => {
                let address = said["address"].as_str().unwrap_or_default();
                if may_open(&self.id, address) {
                    *self.opened.borrow_mut() = Some(address.to_owned());
                }
                answer.give(Value::Null);
            }
            "log" => {
                if cfg!(debug_assertions) {
                    eprintln!("extension: {}", said["text"].as_str().unwrap_or_default());
                }
                answer.give(Value::Null);
            }
            "scripts" if key == BACKGROUND => {
                *self.wanted.borrow_mut() = said["scripts"].as_array().cloned();
                answer.give(Value::Null);
            }
            "tabs" => answer.give(
                Self::pages()
                    .map(|page| self.describe(&page))
                    .collect::<Value>(),
            ),
            "css" => match self.page(&said) {
                Some(page) => {
                    self.add_style(&page, &said);
                    answer.give(Value::Null);
                }
                None => answer.refuse("Cannot access contents of the page."),
            },
            "run" => self.run(&said, answer),
            _ => answer.refuse("unknown"),
        }
    }

    fn listen(&self, key: String, mut frame: Frame, is_top: bool, arrives: bool, answer: Answer) {
        let is_new = !self.frames.borrow().contains_key(&key);
        if is_new {
            // A page that was left lives on for a while: it does not take the place of the next one.
            if !arrives {
                return answer.refuse("this page was left");
            }
            let tab = frame.tab;
            // A new page takes the place of the one before, with its frames.
            self.forget(|_, frame| {
                frame
                    .tab
                    .is_none_or(|id| Page::with_id(id).is_some() && !(is_top && tab == Some(id)))
            });
            frame.number = if is_top { 0 } else { self.next() };
            self.frames.borrow_mut().insert(key.clone(), frame);
            if is_top {
                self.tell_visit(tab, "loading");
            }
        }
        if let Some(frame) = self.frames.borrow_mut().get_mut(&key) {
            frame.asked = Some(answer);
        }
        self.flush(&key);
    }

    fn forget(&self, stays: impl Fn(&str, &Frame) -> bool) {
        self.frames
            .borrow_mut()
            .retain(|key, frame| stays(key, frame));
        // Nobody else can answer for those that are gone.
        let mut calls = self.calls.borrow_mut();
        for (_, left) in calls.values_mut() {
            left.retain(|key| self.frames.borrow().contains_key(key));
        }
        let lost: Vec<_> = calls.extract_if(|_, (_, left)| left.is_empty()).collect();
        drop(calls);
        for (_, (answer, _)) in lost {
            answer.give(Value::Null);
        }
        let mut left = Vec::new();
        self.ports.borrow_mut().retain(|port, ends| {
            let frames = self.frames.borrow();
            let is_open = ends.iter().all(|end| frames.contains_key(end));
            if !is_open {
                left.extend(ends.iter().map(|end| (end.clone(), port.clone())));
            }
            is_open
        });
        for (end, port) in left {
            self.tell(&end, json!({ "kind": "disconnect", "port": port }));
        }
    }

    fn tell_visit(&self, tab: Option<i64>, status: &str) {
        if let Some(page) = tab.and_then(Page::with_id) {
            let news = json!({ "kind": "visited", "status": status, "tab": self.describe(&page) });
            self.tell(BACKGROUND, news);
        }
    }

    fn tell(&self, key: &str, news: Value) {
        if let Some(frame) = self.frames.borrow_mut().get_mut(key) {
            frame.news.push(news);
        }
        self.flush(key);
    }

    fn flush(&self, key: &str) {
        let mut frames = self.frames.borrow_mut();
        let frame = frames.get_mut(key).filter(|frame| !frame.news.is_empty());
        let ready = frame.and_then(|frame| Some((frame.asked.take()?, mem::take(&mut frame.news))));
        drop(frames);
        if let Some((answer, news)) = ready {
            answer.give(news);
        }
    }

    /// Who hears a message: the frames of the tab that it names, or the background code and the pages of the extension.
    /// The page of a site only speaks to these.
    fn targets(&self, from: &str, is_own: bool, said: &Value) -> Vec<String> {
        let frames = self.frames.borrow();
        let number = said["frameId"].as_u64();
        let is_heard = |frame: &Frame| match said["tab"].as_i64().filter(|_| is_own) {
            Some(tab) => frame.tab == Some(tab) && number.is_none_or(|it| it == frame.number),
            None => frame.is_own,
        };
        let heard = frames
            .iter()
            .filter(|(key, frame)| *key != from && is_heard(frame));
        let mut heard: Vec<_> = heard.map(|(key, _)| key.clone()).collect();
        // A line only goes to the first one.
        heard.sort_by_key(|key| key != BACKGROUND);
        heard
    }

    /// The first answer is the one that counts, among those of who was asked.
    fn answered(&self, call: u64, key: &str, said: &mut Value) {
        let mut calls = self.calls.borrow_mut();
        let is_asked =
            |(_, left): &mut (Answer, Vec<String>)| left.iter().any(|asked| asked == key);
        if !calls.get_mut(&call).is_some_and(is_asked) {
            return;
        }
        let Some((answer, mut left)) = calls.remove(&call) else {
            return;
        };
        if said["none"] != true {
            drop(calls);
            return answer.give(said["value"].take());
        }
        left.retain(|asked| asked != key);
        if !left.is_empty() {
            calls.insert(call, (answer, left));
        } else {
            drop(calls);
            answer.give(Value::Null);
        }
    }
}

/// The place of the secret of its own page in this tab.
pub fn own_place(page: i64) -> String {
    format!("{page}/own")
}

/// Whether an address is one of the extension.
pub fn is_of(id: &str, address: &str) -> bool {
    let rest = address.strip_prefix(SCHEME);
    let rest = rest.and_then(|rest| rest.strip_prefix("://")?.strip_prefix(id));
    rest.is_some_and(|rest| rest.starts_with('/'))
}

/// Whether a page of the extension may open this address: a site or itself, never a file of the computer.
pub fn may_open(id: &str, address: &str) -> bool {
    let is_site = address.starts_with("https://") || address.starts_with("http://");
    is_site || is_of(id, address)
}

fn origin(address: &str) -> String {
    let origin = url::Url::parse(address).map(|url| url.origin().ascii_serialization());
    origin.unwrap_or_default()
}

fn other([one, two]: [String; 2], end: &str) -> Option<String> {
    match end {
        _ if end == one => Some(two),
        _ if end == two => Some(one),
        _ => None,
    }
}
