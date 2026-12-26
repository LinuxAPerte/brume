//! What is done in a running browser, and what it costs.

use std::{collections::HashMap, thread, time::Duration};

use serde_json::{Value, json};
use windows::Win32::{
    Foundation::{CloseHandle, FILETIME},
    System::{
        ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
        Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    },
};

use super::{
    Browser, Kind,
    devtools::Devtools,
    firefox::Bidi,
    process::{Desktop, Process},
    text,
    waiting::wait_for,
    window::Window,
};

/// What the script `ui/bridge.js` gives to the others. It was still a file of its own in the builds before the interface
/// was in one document.
const BRIDGE: &str =
    "(typeof FILES === 'undefined' ? import('./bridge.js') : Promise.resolve(FILES['bridge.js']))";

/// A running browser.
pub struct Session<'a> {
    pub(super) browser: &'a Browser,
    pub(super) port: Option<u16>,
    pub(super) process: Process,
    pub(super) desktop: Desktop,
}

/// Memory of one process, in megabytes.
pub struct Used {
    pub process: u32,
    pub private: f64,
    pub resident: f64,
}

impl Session<'_> {
    pub(super) fn port(&self) -> u16 {
        self.port.expect("this session is driven")
    }

    pub(super) fn devtools(&self) -> Devtools {
        wait_for("the engine answers", || Devtools::connect(self.port()))
    }

    pub(super) fn version(&self) -> String {
        if self.browser.kind == Kind::Firefox {
            let firefox = wait_for("Firefox answers", || Bidi::connect(self.port()));
            return firefox.version.clone();
        }
        let version = self.devtools().call(None, "Browser.getVersion", json!({}));
        version.expect("the engine has a version")["product"].to_string()
    }

    /// Waits until a script of the interface gives something true.
    pub(super) fn wait_for_brume(&self, what: &str, script: &str) {
        let devtools = self.devtools();
        let interface = devtools.page("the interface", |url| url.contains("brume.invalid"));
        let script = format!("{BRIDGE}.then(({{ state, send }}) => {script})");
        wait_for(what, || {
            (interface.try_eval(&script).ok()? == true).then_some(())
        });
    }

    /// Silences the tab in front. The other browsers have an option that silences them entirely.
    pub fn mute(&self) {
        if self.browser.kind == Kind::Brume {
            self.wait_for_brume(
                "the tab is silent",
                "{
                    const tab = state.tabs.list.find(({ id }) => id === state.tabs.active);
                    if (tab?.kind !== 'page') return false;
                    if (!tab.muted) send('mute-tab', { id: tab.id, muted: true });
                    return tab.muted;
                }",
            );
        }
    }

    /// Opens an address in a new tab, like a link of another program does.
    pub fn open(&self, address: &str) {
        let command = self.browser.command(Some(address), None);
        let output = self.browser.profile.with_extension("open.txt");
        let sender = Process::run(&self.desktop, &command, &output);
        sender.wait(Duration::from_secs(20));
    }

    /// Addresses of the web pages that the engine has, without the frames and the workers of these pages.
    pub fn pages(&self) -> Vec<String> {
        let mut addresses = if self.browser.kind == Kind::Firefox {
            let firefox = Bidi::connect(self.port());
            firefox.map_or_else(Vec::new, |mut firefox| firefox.addresses())
        } else {
            let answer = self.devtools().call(None, "Target.getTargets", json!({}));
            let answer = answer.expect("the engine knows its pages");
            let targets = answer["targetInfos"].as_array().into_iter().flatten();
            let pages = targets.filter(|target| target["type"] == "page");
            pages.map(|target| text(&target["url"])).collect()
        };
        addresses.retain(|url| url.starts_with("http") && !url.contains("brume.invalid"));
        addresses
    }

    pub fn click_the_link_of(&self, number: usize) {
        let devtools = self.devtools();
        let path = format!("/page/{number}?");
        devtools
            .page("the page", |url| url.contains(&path))
            .click("a");
    }

    /// Runs a script that gives a text, as if the user had just clicked, in the page whose address
    /// contains `address`. `None` when the page cannot answer now.
    pub fn run_in(&self, address: &str, script: &str) -> Option<String> {
        if self.browser.kind == Kind::Firefox {
            return Bidi::connect(self.port())?.run_in(address, script);
        }
        let devtools = Devtools::connect(self.port())?;
        let mut targets = devtools.targets().into_iter();
        targets.find(|(url, _)| url.contains(address))?;
        let answer = devtools
            .page("the page", |url| url.contains(address))
            .try_call(
                "Runtime.evaluate",
                json!({ "expression": script, "userGesture": true, "returnByValue": true }),
            );
        answer.ok()?["result"]["value"].as_str().map(str::to_owned)
    }

    /// Gives the same size to the window of every browser.
    pub fn resize(&self) {
        self.window().resize(1400, 900);
    }

    fn window(&self) -> Window<'_> {
        let class = match self.browser.kind {
            Kind::Brume => "BrumeWindow",
            Kind::Edge | Kind::Brave => "Chrome_WidgetWin_1",
            Kind::Firefox => "MozillaWindowClass",
        };
        Window::wait(&self.desktop, "the window is open", class)
    }

    /// Memory of the browser and of all its processes.
    pub fn memory(&self) -> Vec<Used> {
        let processes = self.process.identifiers();
        processes.into_iter().filter_map(used_by).collect()
    }

    /// Work of the processor for each process since its start, in milliseconds.
    pub fn work(&self) -> HashMap<u32, f64> {
        let processes = self.process.identifiers();
        let known = processes.into_iter().map(|id| Some((id, times_of(id)?.1)));
        known.flatten().collect()
    }

    /// When each process was started, in milliseconds since 1970, and its work since, in milliseconds.
    pub fn lives(&self) -> Vec<(u32, (f64, f64))> {
        let processes = self.process.identifiers();
        let known = processes.into_iter().map(|id| Some((id, times_of(id)?)));
        known.flatten().collect()
    }

    /// Opens a new tab, begins to type an address, and opens it when it is written.
    pub fn type_in_new_tab(&self, address: &str, typing: Duration) {
        self.wait_for_brume(
            "the tab is opened",
            "(send('run', { action: 'new-tab' }), true)",
        );
        thread::sleep(Duration::from_millis(500));
        for text in ["h", "http"] {
            let input = json!({ "input": text });
            self.wait_for_brume(
                "a key is pressed",
                &format!("(send('guess', {input}), true)"),
            );
        }
        thread::sleep(typing);
        // The time counts from the last key.
        let page = address.split("since=").next().unwrap_or(address);
        self.ask_brume(&format!(
            "(send('navigate', {{ input: '{page}since=' + Date.now(), newTab: false, background: false }}), true)"
        ));
    }

    pub fn open_in_new_tab(&self, address: &str) {
        let input = json!({ "input": address, "newTab": true, "background": false });
        self.ask_brume(&format!("(send('navigate', {input}), true)"));
    }

    /// Shows the first tab, and returns when it was asked, in milliseconds since 1970.
    pub fn select_first_tab(&self) -> f64 {
        let time =
            self.ask_brume("(send('select-tab', { id: state.tabs.list[0].id }), Date.now())");
        time.as_f64().expect("a time")
    }

    /// Runs a script in the interface and returns its value.
    fn ask_brume(&self, script: &str) -> Value {
        let devtools = self.devtools();
        let interface = devtools.page("the interface", |url| url.contains("brume.invalid"));
        let script = format!("{BRIDGE}.then(({{ state, send }}) => {script})");
        interface.try_eval(&script).expect("the interface answers")
    }

    /// Closes the window like a user does, so that the next start is a normal one.
    pub fn close(self) {
        self.window().close();
        // Edge can stay in the background after its last window: it is then ended with its job.
        self.process.wait(Duration::from_secs(10));
        thread::sleep(Duration::from_secs(1));
    }
}

/// Windows counts from 1601: this is 1970, in milliseconds.
const UNIX_EPOCH: f64 = 11_644_473_600_000.0;

/// When a process was started, in milliseconds since 1970, and its work since.
fn times_of(process: u32) -> Option<(f64, f64)> {
    let mut times = [FILETIME::default(); 4];
    let [created, ended, kernel, user] = &mut times;
    // SAFETY: the structures outlive the call, and the handle is closed once.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let answer = GetProcessTimes(handle, created, ended, kernel, user);
        let _ = CloseHandle(handle);
        answer.ok()?;
    }
    let milliseconds = |time: &FILETIME| {
        (u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime)) as f64 / 10_000.0
    };
    let work = milliseconds(&times[2]) + milliseconds(&times[3]);
    Some((milliseconds(&times[0]) - UNIX_EPOCH, work))
}

/// `None` when the process ended meanwhile.
fn used_by(process: u32) -> Option<Used> {
    let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = size_of_val(&counters) as u32;
    // SAFETY: the buffer has the size given with it, and the handle is closed once.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let answer = GetProcessMemoryInfo(handle, (&raw mut counters).cast(), size);
        let _ = CloseHandle(handle);
        answer.ok()?;
    }
    Some(Used {
        process,
        private: counters.PrivateUsage as f64 / 1e6,
        resident: counters.WorkingSetSize as f64 / 1e6,
    })
}
