//! Firefox is driven with the WebDriver BiDi protocol: it no longer has the one of the other engines.

use std::{
    env, fs,
    net::{Ipv4Addr, SocketAddr, TcpStream},
    path::{Path, PathBuf},
    time::Duration,
};

use serde_json::{Value, json};
use tungstenite::{Message, WebSocket};

use super::{installed, text};

/// The version of the Microsoft Store is only reached through this alias.
const ALIAS: &str = r"Microsoft\WindowsApps\firefox.exe";

pub fn program() -> Option<PathBuf> {
    installed(r"Mozilla Firefox\firefox.exe").or_else(|| {
        let alias = PathBuf::from(env::var_os("LOCALAPPDATA")?).join(ALIAS);
        // The alias cannot be opened as a file, so `exists` does not see it.
        alias.symlink_metadata().is_ok().then_some(alias)
    })
}

/// No sound, no first run page, and the ordinary settings even though Firefox is driven. On a desktop
/// that is not shown, it would stop the film, and its graphics process cannot start: the main one draws.
pub fn write_preferences(profile: &Path) {
    let preferences = "\
        user_pref(\"media.volume_scale\", \"0.0\");\n\
        user_pref(\"media.autoplay.default\", 0);\n\
        user_pref(\"remote.prefs.recommended\", false);\n\
        user_pref(\"layers.gpu-process.enabled\", false);\n\
        user_pref(\"widget.windows.window_occlusion_tracking.enabled\", false);\n\
        user_pref(\"browser.aboutwelcome.enabled\", false);\n\
        user_pref(\"browser.shell.checkDefaultBrowser\", false);\n\
        user_pref(\"datareporting.policy.dataSubmissionEnabled\", false);\n";
    fs::write(profile.join("user.js"), preferences).expect("the profile can be written");
}

pub struct Bidi {
    socket: WebSocket<TcpStream>,
    last_id: u64,
    pub version: String,
}

impl Bidi {
    /// Connects to Firefox, or returns `None` when it is not there yet.
    pub fn connect(port: u16) -> Option<Self> {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let stream = TcpStream::connect(address).ok()?;
        stream
            .set_read_timeout(Some(Duration::from_secs(20)))
            .ok()?;
        let (socket, _) = tungstenite::client(format!("ws://{address}/session"), stream).ok()?;
        let mut client = Self {
            socket,
            last_id: 0,
            version: String::new(),
        };
        let session = client.call("session.new", json!({ "capabilities": {} }))?;
        client.version = format!(
            "Firefox/{}",
            text(&session["capabilities"]["browserVersion"])
        );
        Some(client)
    }

    fn call(&mut self, method: &str, params: Value) -> Option<Value> {
        self.last_id += 1;
        let message = json!({ "id": self.last_id, "method": method, "params": params });
        self.socket.send(Message::text(message.to_string())).ok()?;
        loop {
            let Message::Text(answer) = self.socket.read().ok()? else {
                continue;
            };
            let mut answer: Value = serde_json::from_str(&answer).ok()?;
            if answer["id"] == self.last_id {
                return (answer["type"] == "success").then(|| answer["result"].take());
            }
        }
    }

    fn pages(&mut self) -> Vec<Value> {
        let tree = self.call("browsingContext.getTree", json!({ "maxDepth": 0 }));
        let pages = tree.and_then(|tree| tree["contexts"].as_array().cloned());
        pages.unwrap_or_default()
    }

    pub fn addresses(&mut self) -> Vec<String> {
        self.pages().iter().map(|page| text(&page["url"])).collect()
    }

    pub fn run_in(&mut self, address: &str, script: &str) -> Option<String> {
        let pages = self.pages();
        let page = pages
            .iter()
            .find(|page| text(&page["url"]).contains(address))?;
        let answer = self.call(
            "script.evaluate",
            json!({
                "expression": script,
                "target": { "context": page["context"] },
                "awaitPromise": false,
                "userActivation": true,
            }),
        )?;
        answer["result"]["value"].as_str().map(str::to_owned)
    }
}

impl Drop for Bidi {
    fn drop(&mut self) {
        // Firefox accepts one session at a time.
        self.call("session.end", json!({}));
    }
}
