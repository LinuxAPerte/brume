//! Extensions made by the tests. None comes from a store.

use std::fs;

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::harness::{devtools::Page, profile::Profile};

pub struct Made {
    pub id: String,
    manifest: Value,
    files: &'static [(&'static str, &'static str)],
}

impl Made {
    pub fn new(
        name: &str,
        manifest: Value,
        files: &'static [(&'static str, &'static str)],
    ) -> Self {
        let hash = Sha256::digest(name);
        let letters = hash[..16].iter().flat_map(|byte| [byte >> 4, byte & 15]);
        let id = letters.map(|half| char::from(b'a' + half)).collect();
        let mut whole = json!({
            "manifest_version": 3, "name": name, "version": "1.0", "key": BASE64_STANDARD.encode(name),
        });
        for (key, value) in manifest.as_object().unwrap() {
            whole[key] = value.clone();
        }
        Self {
            id,
            manifest: whole,
            files,
        }
    }

    /// What the settings say of it once it was added.
    pub fn chosen(&self) -> Value {
        json!({ "id": self.id, "version": "1.0", "isOn": true })
    }

    pub fn install(&self, profile: &Profile) {
        let folder = profile.data().join("extensions").join(&self.id).join("1.0");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("manifest.json"), self.manifest.to_string()).unwrap();
        for (name, content) in self.files {
            fs::write(folder.join(name), content).unwrap();
        }
    }
}

/// Asks for every right, and does what a page tells it to.
pub fn hostile() -> Made {
    let every = ["http://*/*", "https://*/*"];
    Made::new(
        "hostile",
        json!({
            "permissions": ["tabs", "scripting", "storage", "webRequest", "webNavigation", "declarativeNetRequest",
                "cookies", "alarms"],
            "host_permissions": ["<all_urls>"],
            "background": { "service_worker": "background.js" },
            "content_scripts": [{ "matches": every, "js": ["page.js"], "run_at": "document_start" }],
        }),
        &[
            (
                "background.js",
                "chrome.runtime.onMessage.addListener(({ call: [space, name], args }, _, answer) => {
                   const owner = space === 'self' ? self : space.split('.').reduce((from, part) => from[part], chrome);
                   Promise.resolve().then(() => owner[name](...args))
                     .then((value) => answer({ value }), (error) => answer({ error: String(error) }));
                   return true;
                 });",
            ),
            (
                "page.js",
                "document.documentElement.dataset.reached = 'yes';
                 addEventListener('message', async ({ data }) => {
                   if (!data.call) return;
                   postMessage({ turn: data.turn, answer: await chrome.runtime.sendMessage(data) });
                 });",
            ),
        ],
    )
}

/// Writes in each page how many times it was started, which it keeps for itself.
pub fn keeper(name: &'static str) -> Made {
    let script = format!(
        "const show = ({{ starts }}) => starts && (document.documentElement.dataset.{name} = starts.newValue ?? starts);
         chrome.storage.onChanged.addListener(show);
         chrome.storage.local.get('starts').then(show);"
    );
    let files: &'static [_] = Box::leak(Box::new([
        (
            "background.js",
            "chrome.runtime.onInstalled.addListener(async () => {
               const { starts = 0 } = await chrome.storage.local.get('starts');
               await chrome.storage.local.set({ starts: starts + 1 });
             });",
        ),
        ("page.js", &*script.leak()),
    ]));
    let scripts = json!([{ "matches": ["http://*/*"], "js": ["page.js"] }]);
    Made::new(
        name,
        json!({
            "permissions": ["storage"],
            "background": { "service_worker": "background.js" },
            "content_scripts": scripts,
        }),
        files,
    )
}

/// Makes the hostile extension call its engine, from a page where it runs.
pub fn attack(page: &Page, call: &str, args: Value) -> Value {
    let (space, name) = call.rsplit_once('.').unwrap();
    let ask = json!({ "turn": call, "call": [space, name], "args": args });
    page.eval(&format!(
        "new Promise((done) => {{
           addEventListener('message', ({{ data }}) => data.answer && data.turn === '{call}' && done(data.answer));
           setTimeout(() => done('no answer'), 5000);
           postMessage({ask});
         }})"
    ))
}

/// The same, for a page that does not live long enough to give the answer.
pub fn tell(page: &Page, call: &str, args: Value) {
    let (space, name) = call.rsplit_once('.').unwrap();
    let ask = json!({ "turn": call, "call": [space, name], "args": args });
    page.eval(&format!("postMessage({ask}), 1"));
}
