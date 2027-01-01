//! Data folder of one test, and what can be found in it.

use std::{
    env, fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use super::{
    Browser, PATIENCE, Slot,
    bars::ANSWER,
    process::{self, Desktop, Process},
    used, wait_until,
    window::Window,
};

/// Name of the only filter list. The browser downloads its lists when it has none, or when they are
/// a day old: this one is written just before the start.
const LIST: &str = "test";

/// Options of a test that needs a camera and a microphone. The engine finds none on the machines of GitHub, and answers before
/// any question. With `BRUME_FALSE_DEVICES=1`, it imitates them, and everything else stays the same: the question comes. A
/// computer must try its real ones.
pub fn devices() -> &'static [&'static str] {
    if env::var_os("BRUME_FALSE_DEVICES").is_some_and(|value| value == "1") {
        &["--engine-options", "--use-fake-device-for-media-stream"]
    } else {
        &[]
    }
}

/// Folder deleted at the end of the test.
pub struct Profile {
    root: PathBuf,
}

impl Profile {
    /// `filters` are the lines of the filter list, `settings` replace the default ones.
    pub fn new(filters: &str, settings: Value) -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("browser-{}-{count}", std::process::id()));
        let profile = Self { root };
        fs::create_dir_all(profile.downloads()).unwrap();
        fs::create_dir_all(profile.lists()).unwrap();
        let list = format!("[Adblock Plus 2.0]\n/never-requested/\n{filters}\n");
        fs::write(profile.lists().join(LIST), list).unwrap();
        profile.set_fake_sites("");
        let file = profile.data().join("settings.json");
        // The browser asks GitHub for its new versions when it starts: only `updates.rs` gives it an answer.
        let mut stored = json!({
            "downloadFolder": profile.downloads(), "language": "english", "updateCheck": false,
            // Or each test would start under the mist of a new version.
            "arrived": env!("CARGO_PKG_VERSION"),
        });
        if used::is_asked() {
            fs::write(&file, stored.to_string()).unwrap();
            profile.serve_once();
            stored = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        }
        fs::write(file, used::changed(stored, &settings).to_string()).unwrap();
        profile
    }

    /// The list of the pages that pretend to be another one. Without this file, the browser downloads it.
    pub fn set_fake_sites(&self, addresses: &str) {
        let file = self.data().join("blocker").join("phishing.txt");
        fs::write(file, format!("! Title: test\n{addresses}\n")).unwrap();
    }

    /// A whole start with a page, before the one of the test.
    fn serve_once(&self) {
        let site = used::site();
        let browser = self.start_at(&site.url("/"));
        wait_until("the page of the first start", || {
            site.count(used::READY) > 0
        });
        browser.close();
    }

    /// Where an installer writes everything, with its option `--places`.
    pub fn places(&self) -> PathBuf {
        self.root.join("places")
    }

    /// The program that an installer has put there.
    pub fn installed(&self) -> PathBuf {
        self.places().join(r"Local\Programs\Brume\brume.exe")
    }

    /// The one that this profile starts.
    pub fn program(&self) -> String {
        let installed = self.installed();
        if installed.exists() {
            installed.display().to_string()
        } else {
            process::EXE.clone()
        }
    }

    pub fn data(&self) -> PathBuf {
        self.root.join("data")
    }

    /// Where the program looks for the other browsers.
    pub fn browsers(&self) -> PathBuf {
        self.root.join("browsers")
    }

    pub fn downloads(&self) -> PathBuf {
        self.root.join("downloads")
    }

    /// What the program printed since its last start.
    pub fn output(&self) -> PathBuf {
        self.root.join("output.txt")
    }

    /// The steps of every start.
    pub fn steps(&self) -> PathBuf {
        self.root.join("steps.txt")
    }

    /// What a test that fails leaves behind it: the output, the steps of the starts, and the crashes of the engine.
    fn show(&self) {
        for name in ["output.txt", "steps.txt", "timeline.txt"] {
            if let Ok(text) = fs::read_to_string(self.root.join(name)) {
                // What the test asked is not what the program says.
                let lines = text.lines().filter(|line| !line.starts_with(ANSWER));
                eprintln!("{name}:\n{}", lines.collect::<Vec<_>>().join("\n"));
            }
        }
        let mut folders = vec![self.data()];
        while let Some(folder) = folders.pop() {
            for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|end| end == "dmp") {
                    let name = path.file_name().unwrap();
                    let to = Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("results")
                        .join(name);
                    let copied = fs::copy(&path, &to);
                    eprintln!("crash of the engine: {} {copied:?}", path.display());
                }
            }
        }
    }

    /// What was printed by a start while the program was already running.
    pub fn second_output(&self) -> PathBuf {
        self.root.join("second-output.txt")
    }

    fn lists(&self) -> PathBuf {
        self.data().join("blocker").join("lists")
    }

    pub fn has_only_the_test_list(&self) -> bool {
        let names = fs::read_dir(self.lists()).unwrap();
        names.map(|entry| entry.unwrap().file_name()).eq([LIST])
    }

    /// The user chose the bars that Brume draws itself.
    pub fn wants_fast_bars(&self) -> bool {
        let settings = fs::read(self.data().join("settings.json")).unwrap_or_default();
        let settings: Value = serde_json::from_slice(&settings).unwrap_or_default();
        settings["fastBars"] == true && settings["style"] == "simple"
    }

    pub fn start(&self) -> Browser<'_> {
        Browser::start(self, &[])
    }

    pub fn start_with(&self, options: &[&str]) -> Browser<'_> {
        Browser::start(self, options)
    }

    pub fn start_at(&self, address: &str) -> Browser<'_> {
        Browser::start(self, &[address])
    }

    /// The user does not wait for the browser: `act` comes as soon as the program runs.
    pub fn start_and(&self, options: &[&str], act: impl FnOnce(&Desktop)) -> Browser<'_> {
        Browser::start_and(self, options, act)
    }

    /// Without waiting for anything.
    pub fn launch(&self, options: &[&str]) -> Browser<'_> {
        Browser::launch(self, options, |_| ())
    }

    /// As on a screen where Windows draws everything bigger.
    pub fn start_scaled(&self, scale: &str) -> Browser<'_> {
        Browser::start(self, &["--scale", scale])
    }

    /// Starts the program when it must refuse to work, and returns the message it shows.
    #[track_caller]
    pub fn refused_start(&self) -> String {
        self.refused_start_in(&self.data())
    }

    #[track_caller]
    pub fn refused_start_in(&self, data: &Path) -> String {
        self.start_alone(data, |desktop| {
            let message = Window::of_a_message(desktop);
            let text = message.text();
            message.close();
            (text, 1)
        })
    }

    /// Starts the program and closes its window soon after it appeared.
    #[track_caller]
    pub fn start_and_close(&self, delay: Duration) {
        self.start_alone(&self.data(), |desktop| {
            let window = Window::of_the_browser(desktop);
            thread::sleep(delay);
            window.close();
            ((), 0)
        });
    }

    /// Starts the program and kills it as soon as it is time.
    #[track_caller]
    pub fn start_and_kill(&self, is_time: impl Fn() -> bool) {
        let _slot = Slot::take();
        let desktop = Desktop::new();
        let data = self.data();
        let arguments = ["--data-dir", data.to_str().unwrap()];
        let process = Process::start(&desktop, &self.program(), &arguments, &self.output());
        let deadline = Instant::now() + PATIENCE;
        while !is_time() {
            assert!(Instant::now() < deadline, "the time never comes");
            thread::sleep(Duration::from_millis(1));
        }
        process.kill();
        process.wait_for_all();
    }

    /// Starts the program without connecting to its engine. `drive` returns the exit code to expect.
    #[track_caller]
    fn start_alone<T>(&self, data: &Path, drive: impl FnOnce(&Desktop) -> (T, u32)) -> T {
        let _slot = Slot::take();
        let desktop = Desktop::new();
        let arguments = ["--data-dir", data.to_str().unwrap()];
        let process = Process::start(&desktop, &self.program(), &arguments, &self.output());
        let (result, code) = drive(&desktop);
        assert_eq!(process.wait(PATIENCE), Some(code));
        process.wait_for_all();
        result
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        if thread::panicking() {
            self.show();
        }
        let deadline = Instant::now() + PATIENCE;
        // Windows can keep files locked for a moment after the end of their process.
        while self.root.exists() && fs::remove_dir_all(&self.root).is_err() {
            if Instant::now() > deadline {
                // A second panic would hide the first one.
                assert!(thread::panicking(), "the folder of the test stays");
                return;
            }
            thread::sleep(Duration::from_millis(15));
        }
    }
}

/// Files and folders whose name or content holds `text`, inside `folder`. Every file must be readable:
/// no process may use the folder any more.
pub fn holders_of(folder: &Path, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(current) = folders.pop() {
        for entry in fs::read_dir(&current).expect("the folder can be read") {
            let path = entry.expect("the folder can be read").path();
            let name = path
                .strip_prefix(folder)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            let is_folder = path.is_dir();
            if is_folder {
                folders.push(path.clone());
            }
            let is_in_file = || holds(&fs::read(&path).expect("the file can be read"), text);
            if name.contains(text) || !is_folder && is_in_file() {
                found.push(name);
            }
        }
    }
    found
}

/// Searches a text as the engine can store it: one or two bytes for each character.
fn holds(content: &[u8], text: &str) -> bool {
    let wide: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    [text.as_bytes(), &wide].iter().any(|wanted| {
        content
            .windows(wanted.len())
            .any(|window| window == *wanted)
    })
}
