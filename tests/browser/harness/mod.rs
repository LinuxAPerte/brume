//! Starts the real program and drives it through the DevTools protocol.

pub mod accidents;
pub mod bars;
pub mod devtools;
pub mod keyboard;
pub mod process;
pub mod profile;
pub mod real_keys;
mod screen;
mod used;
mod waiting;
pub mod window;

use std::{
    cell::RefCell,
    sync::{Condvar, Mutex, atomic::AtomicBool, mpsc},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY;

use bars::Channel;
use devtools::{Devtools, Page};
use process::{Desktop, Process};
use profile::Profile;
pub use waiting::{free_port, wait_for, wait_until};
use window::Window;

/// Longest time left to anything that is expected to happen.
const PATIENCE: Duration = Duration::from_secs(20);
/// What the script `ui/bridge.js` gives to the others.
pub const BRIDGE: &str = "Promise.resolve(FILES['bridge.js'])";

/// Browsers running at the same time. Windows starts the programs of the engine almost one by one: with eight, each start
/// takes three times longer than with five, and the whole series takes more time.
const MAX_BROWSERS: usize = 5;

/// The right to run one browser.
struct Slot;

static RUNNING: Mutex<usize> = Mutex::new(0);
static FREED: Condvar = Condvar::new();

impl Slot {
    fn take() -> Self {
        let running = RUNNING.lock().unwrap();
        *FREED
            .wait_while(running, |running| *running >= MAX_BROWSERS)
            .unwrap() += 1;
        Self
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        *RUNNING.lock().unwrap() -= 1;
        FREED.notify_one();
    }
}

/// A running browser. Dropping it kills it.
pub struct Browser<'a> {
    profile: &'a Profile,
    port: u16,
    devtools: Devtools,
    process: Process,
    desktop: Desktop,
    /// The bars are drawn by Brume, which answers here in place of the page of the interface.
    channel: Option<Channel>,
    /// Who had each key.
    places: RefCell<Vec<String>>,
    _slot: Slot,
}

impl<'a> Browser<'a> {
    fn start(profile: &'a Profile, options: &[&str]) -> Self {
        Self::start_and(profile, options, |_| ())
    }

    /// `act` comes as soon as the program runs, long before it can answer.
    fn start_and(profile: &'a Profile, options: &[&str], act: impl FnOnce(&Desktop)) -> Self {
        let browser = Self::launch(profile, options, act);
        browser.wait_for_the_interface();
        browser
    }

    fn launch(profile: &'a Profile, options: &[&str], act: impl FnOnce(&Desktop)) -> Self {
        let slot = Slot::take();
        let port = free_port();
        let desktop = Desktop::new();
        let (data, port_text) = (profile.data(), port.to_string());
        let mut arguments = vec!["--data-dir", data.to_str().unwrap()];
        arguments.extend(["--remote-debugging-port", &port_text]);
        let more = std::env::var("BRUME_OPTIONS").unwrap_or_default();
        // The last one counts.
        arguments.extend(more.split_whitespace().chain(options.iter().copied()));
        let is_choice = |option: &&&str| matches!(**option, "--native" | "--web");
        let choice = arguments.iter().rfind(is_choice);
        let is_native = choice.map_or_else(|| profile.wants_fast_bars(), |one| *one == "--native");
        let (input, listen) = is_native.then(Channel::new).unzip();
        if is_native {
            arguments.push("--steered");
        }
        let (steps, output) = (profile.steps(), profile.output());
        if !options.contains(&"--timeline") {
            arguments.extend(["--timeline", steps.to_str().unwrap()]);
        }
        let process = Process::start_with(&desktop, &profile.program(), &arguments, &output, input);
        act(&desktop);
        Self {
            profile,
            port,
            devtools: connect(port),
            process,
            desktop,
            channel: listen.map(|listen| listen(&output)),
            places: RefCell::default(),
            _slot: slot,
        }
    }

    pub fn wait_for_the_interface(&self) {
        if !self.is_native() {
            self.interface().call("Runtime.enable", json!({}));
            self.until("S.settings && document.querySelector('.frame')");
        }
        self.until("S.settings && S.blocker?.phase === 'ready'");
        let downloads = "S.blocker.updating || S.blocker.updated === null";
        assert_eq!(
            self.get(downloads),
            false,
            "the filter lists are downloaded"
        );
    }

    /// Waits for the engine that replaces the current one after some changes of the settings.
    pub fn wait_for_new_engine(&mut self) {
        self.devtools.wait_for_end();
        self.devtools = connect(self.port);
        // A view asked for at the wrong moment starts the former engine again, for a moment: it is not the new one.
        wait_until("the interface opens in the new engine", || {
            let targets = self.devtools.targets();
            let wanted = if self.channel.is_some() {
                "/control.html"
            } else {
                "brume.invalid"
            };
            let is_there = targets.iter().any(|(url, _)| url.contains(wanted));
            if let (false, Some(devtools)) = (is_there, Devtools::connect(self.port)) {
                self.devtools = devtools;
            }
            is_there
        });
        self.wait_for_the_interface();
    }

    /// Waits until the browser gives up.
    #[track_caller]
    pub fn message(&self) -> Window<'_> {
        Window::of_a_message(&self.desktop)
    }

    pub fn interface(&self) -> Page<'_> {
        self.devtools
            .page("the interface opens", |url| url.contains("brume.invalid"))
    }

    /// Evaluates an expression in the interface. `S` is the state received from the browser, `V` is
    /// what only the interface knows.
    #[track_caller]
    pub fn get(&self, expression: &str) -> Value {
        let (page, script) = self.evaluator(expression);
        page.eval(&script)
    }

    /// Waits until an expression gives something true in the interface.
    #[track_caller]
    pub fn until(&self, condition: &str) {
        let read = |expression: &str| {
            let (page, script) = self.evaluator(expression);
            page.try_eval(&script)
        };
        let is_true = format!("Boolean({condition})");
        let deadline = Instant::now() + PATIENCE;
        while read(&is_true) != Ok(json!(true)) {
            if Instant::now() > deadline {
                let state =
                    "[S.page, S.question, S.proxy, S.window, S.blocker, S.tabs, S.downloads]";
                let focus = "[document.activeElement?.id, document.activeElement?.value, document.hasFocus()]";
                // The drawn bars have no document.
                let focus = self.channel.is_none().then(|| read(focus));
                panic!("too long: {condition}\n{focus:?}\n{:?}", read(state));
            }
            thread::sleep(Duration::from_millis(15));
        }
    }

    /// Sends a command without waiting. For the ones that stop the engine.
    #[track_caller]
    pub fn post(&self, command: &str, data: Value) {
        if let Some(channel) = &self.channel {
            channel.order(bars::command(command, data));
            return;
        }
        let script = format!("{BRIDGE}.then((b) => b.send('{command}', {data}))");
        self.interface().eval(&script);
    }

    /// Sends a command and waits until the state shows its immediate effects.
    #[track_caller]
    pub fn send(&self, command: &str, data: Value) {
        if let Some(channel) = &self.channel {
            channel.ask(bars::command(command, data));
            return;
        }
        // Commands are handled in order, and a batch of them ends with the new state. The first
        // answer can belong to the same batch as the command, the second one comes after its end.
        self.interface().eval(&format!(
            "{BRIDGE}.then(async (bridge) => {{
               const echo = () => new Promise((done) => {{
                 const input = String(Math.random());
                 const listener = ({{ data }}) => {{
                   if (data.type !== 'guess' || data.input !== input) return;
                   window.chrome.webview.removeEventListener('message', listener);
                   done();
                 }};
                 window.chrome.webview.addEventListener('message', listener);
                 bridge.send('guess', {{ input }});
               }});
               bridge.send('{command}', {data});
               await echo();
               await echo();
             }})"
        ));
    }

    /// Runs an action that also has a keyboard shortcut.
    #[track_caller]
    pub fn run(&self, action: &str) {
        self.send("run", json!({ "action": action }));
    }

    /// Holds keys down until a condition is true in the interface.
    #[track_caller]
    pub fn press(&self, modifiers: &[VIRTUAL_KEY], key: VIRTUAL_KEY, effect: &str) {
        self.hold(modifiers, key, || self.until(effect));
    }

    /// Holds keys down until `wait` returns. The browser reads the modifiers when it receives the
    /// key: released too early, they are missed.
    #[track_caller]
    pub fn hold(&self, modifiers: &[VIRTUAL_KEY], key: VIRTUAL_KEY, wait: impl FnOnce()) {
        self.hold_down(modifiers, key, false, wait);
    }

    /// Holds keys down for so long that Windows repeats them.
    #[track_caller]
    pub fn hold_long(&self, modifiers: &[VIRTUAL_KEY], key: VIRTUAL_KEY, time: Duration) {
        self.hold_down(modifiers, key, true, || thread::sleep(time));
    }

    /// Who had each key since the last time.
    pub fn take_places(&self) -> Vec<String> {
        self.places.take()
    }

    /// Types a letter without a pause during `act`, and returns how many times.
    pub fn type_during(&self, letter: VIRTUAL_KEY, act: impl FnOnce()) -> usize {
        let (stop, end) = mpsc::channel();
        thread::scope(|scope| {
            let desktop = &self.desktop;
            let typing =
                scope.spawn(move || desktop.run(move || keyboard::type_without_end(letter, end)));
            act();
            drop(stop);
            typing.join().unwrap()
        })
    }

    fn hold_down(
        &self,
        modifiers: &[VIRTUAL_KEY],
        key: VIRTUAL_KEY,
        is_repeated: bool,
        wait: impl FnOnce(),
    ) {
        let (release, released) = mpsc::channel();
        let (press, pressed) = mpsc::channel();
        thread::scope(|scope| {
            let desktop = &self.desktop;
            scope.spawn(move || {
                desktop.run(move || keyboard::hold(modifiers, key, is_repeated, press, released))
            });
            // It ends when the other side is closed.
            self.places.borrow_mut().extend(pressed.recv());
            wait();
            drop(release);
        });
    }

    /// Clicks at a place of the window, in proportion of its size.
    pub fn click_window(&self, x: f64, y: f64) {
        self.desktop.run(move || screen::click((x, y)));
    }

    /// Colour shown at a place of the window, in proportion of its size.
    pub fn color(&self, x: f64, y: f64) -> [u8; 3] {
        self.desktop.run(move || screen::color((x, y)))
    }

    /// The whole window, as a file of Windows for pictures.
    pub fn picture(&self) -> Vec<u8> {
        self.desktop.run(screen::picture)
    }

    /// Number of windows that the engine shows besides the one of the browser.
    pub fn windows_of_the_engine(&self) -> usize {
        self.desktop.run(screen::windows_of_the_engine)
    }

    /// Number of open pages that have this address.
    pub fn pages_of(&self, address: &str) -> usize {
        let targets = self.devtools.targets();
        targets.iter().filter(|(url, _)| url == address).count()
    }

    /// Number of pages that the engine holds, even if they are not shown.
    pub fn pages_of_the_engine(&self) -> usize {
        self.devtools.targets().len()
    }

    /// The same in the picture that covers the window, when there is one.
    pub fn cover_color(&self, x: f64, y: f64) -> Option<[u8; 3]> {
        self.desktop.run(move || screen::cover_color((x, y)))
    }

    /// Work for another thread: puts another program in front until `is_over`, and gives false if the
    /// picture that covers the window goes above it.
    pub fn other_program<'b>(
        &'b self,
        is_over: &'b AtomicBool,
    ) -> impl FnOnce() -> bool + Send + 'b {
        let desktop = &self.desktop;
        move || desktop.run(move || screen::stays_in_front(is_over))
    }

    /// Identifier of the process of the engine that draws.
    pub fn graphics_process(&self) -> Option<u64> {
        let answer = self
            .devtools
            .call(None, "SystemInfo.getProcessInfo", json!({}));
        let processes = answer.expect("the engine knows its processes");
        let processes = processes["processInfo"].as_array().unwrap();
        processes.iter().find(|process| process["type"] == "GPU")?["id"].as_u64()
    }

    /// What the graphics card does for the engine.
    pub fn graphics_feature(&self, name: &str) -> Value {
        let answer = self.devtools.call(None, "SystemInfo.getInfo", json!({}));
        answer.expect("the engine knows the graphics card")["gpu"]["featureStatus"][name].clone()
    }

    /// Tells whether a shared screen would show the window.
    pub fn is_captured(&self) -> bool {
        self.desktop.run(screen::is_captured)
    }

    /// The same for each window that Brume shows above the page: the drawn bars have a few.
    pub fn captured_above_the_page(&self) -> Vec<bool> {
        self.desktop.run(screen::captured_above_the_page)
    }

    pub fn window(&self) -> Window<'_> {
        Window::of_the_browser(&self.desktop)
    }

    /// Changes one setting.
    #[track_caller]
    pub fn set(&self, name: &str, value: Value) {
        self.send("set", json!({ "change": { name: value } }));
    }

    /// Opens an address in the active tab and waits for its page.
    #[track_caller]
    pub fn open(&self, address: &str) -> Page<'_> {
        self.send("navigate", json!({ "input": address }));
        self.loaded(address)
    }

    /// Opens an address in a new active tab and waits for its page.
    #[track_caller]
    pub fn open_tab(&self, address: &str) -> Page<'_> {
        self.send("navigate", json!({ "input": address, "newTab": true }));
        self.loaded(address)
    }

    /// Waits until the active tab shows the page of this address.
    #[track_caller]
    pub fn loaded(&self, address: &str) -> Page<'_> {
        self.until(&format!(
            "S.page.url === '{address}' && S.page.painted && !S.page.loading && !S.page.problem"
        ));
        self.page(address)
    }

    /// Waits until the active tab explains why it shows nothing, and returns the explanation.
    #[track_caller]
    pub fn problem(&self) -> Value {
        self.until("S.page.problem && !S.page.loading");
        self.get("S.page.problem")
    }

    /// The hidden page of the extension that blocks requests.
    pub fn blocker(&self) -> Page<'_> {
        self.devtools
            .page("the extension", |url| url.ends_with("/control.html"))
    }

    /// An open page, whatever its tab.
    #[track_caller]
    pub fn page(&self, address: &str) -> Page<'_> {
        self.devtools.page(address, |url| url == address)
    }

    /// Starts the program a second time with the same data folder and returns its exit code.
    pub fn start_again(&self, address: Option<&str>) -> Option<u32> {
        self.start_again_in(self.profile.data().to_str().unwrap(), address)
    }

    /// The same with another way of writing the path of the data folder.
    pub fn start_again_in(&self, data: &str, address: Option<&str>) -> Option<u32> {
        let mut arguments = vec!["--data-dir", data];
        arguments.extend(address);
        let output = self.profile.second_output();
        Process::start(&self.desktop, &self.profile.program(), &arguments, &output).wait(PATIENCE)
    }

    /// What Windows starts for a link of another program, written as the installer asks.
    pub fn start_with_link(&self, address: &str) -> Option<u32> {
        let program = self.profile.program();
        let data = self.profile.data().display().to_string();
        let command = format!("\"{program}\" --data-dir \"{data}\" --link \"{address}\"");
        Process::run(&self.desktop, &command, &self.profile.second_output()).wait(PATIENCE)
    }

    /// Closes the window like the user would, and waits for the end of every process.
    #[track_caller]
    pub fn close(self) {
        assert_eq!(self.devtools.exceptions(), [""; 0]);
        self.post("window", json!({ "action": "close" }));
        assert_eq!(self.process.wait(PATIENCE), Some(0));
        self.wait_for_processes();
        assert!(self.profile.has_only_the_test_list());
    }

    /// The same with a text in a page: Brume asks first, for this reason alone, and the user leaves.
    #[track_caller]
    pub fn close_with_a_text(self) {
        assert_eq!(self.devtools.exceptions(), [""; 0]);
        self.post("window", json!({ "action": "close" }));
        self.until(
            "S.question?.kind === 'leaving' && S.question.texts > 0 && S.question.count === 0",
        );
        self.post("answer-leaving", json!({ "leave": true }));
        assert_eq!(self.process.wait(PATIENCE), Some(0));
        self.wait_for_processes();
        assert!(self.profile.has_only_the_test_list());
    }

    /// Closes the window although it asks to stay, and waits for the end of every process.
    pub fn close_anyway(self) {
        assert_eq!(self.devtools.exceptions(), [""; 0]);
        self.post("window", json!({ "action": "close" }));
        self.until("S.question");
        self.post("answer-leaving", json!({ "leave": true }));
        assert_eq!(self.process.wait(PATIENCE), Some(0));
        self.wait_for_processes();
    }

    /// Waits for the end of a browser that gave up.
    pub fn wait_for_failure(self) {
        assert_eq!(self.process.wait(PATIENCE), Some(1));
        self.wait_for_processes();
    }

    /// Kills the browser, but not its engine, which stops by itself.
    pub fn kill(self) {
        self.process.kill();
        self.wait_for_processes();
    }

    fn wait_for_processes(&self) {
        self.process.wait_for_all();
    }
}

fn connect(port: u16) -> Devtools {
    wait_for("the engine starts", || Devtools::connect(port))
}

fn with_state(expression: &str) -> String {
    format!("{BRIDGE}.then(({{ state: S, view: V }}) => ({expression}))")
}
