//! Brume on a hidden screen of its own, driven by the keyboard and the mouse.

mod hands;
mod sessions;
mod steered;

use std::{
    cell::RefCell,
    ffi::OsString,
    fs::{self, OpenOptions},
    io::{BufRead, BufReader},
    ops::Range,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicU32, Ordering},
    thread,
    time::{Duration, SystemTime},
};

use serde_json::{Value, json};

use self::{sessions::WITH_KEYRING, steered::Channel};
use crate::{harness::wait_until, used};

/// Name of the file that receives the errors of all the programs of a screen.
const OUTPUT: &str = "output.txt";

/// Brume asks GitHub for its new versions when it starts, which no test needs.
const QUIET: &str = r#"{ "updateCheck": false }"#;

/// Time that a page or the interface needs to follow a gesture.
pub const GESTURE: Duration = Duration::from_millis(1500);

/// Several folders of sources can share one folder of builds: each one then tries its own copy.
pub fn program() -> OsString {
    std::env::var_os("BRUME_PROGRAM").unwrap_or_else(|| env!("CARGO_BIN_EXE_brume").into())
}

pub struct Desk {
    screen: Child,
    display: String,
    folder: PathBuf,
    programs: Vec<Child>,
    options: Vec<String>,
    /// With the option `--steered`.
    channel: Option<RefCell<Channel>>,
    /// The desktop has a keyring, which is open.
    has_keyring: bool,
}

impl Desk {
    /// Whether a file has this name in the folder of the downloads.
    pub fn has_received(&self, name: &str) -> bool {
        self.folder.join("Downloads").join(name).exists()
    }

    /// What a file of the folder of the downloads holds.
    pub fn content(&self, name: &str) -> Vec<u8> {
        fs::read(self.folder.join("Downloads").join(name)).unwrap()
    }

    /// Names of the files in the folder of the downloads.
    pub fn received(&self) -> Vec<String> {
        let files = fs::read_dir(self.folder.join("Downloads"));
        let names = files.into_iter().flatten().flatten();
        names
            .map(|file| file.file_name().to_string_lossy().into_owned())
            .collect()
    }

    pub fn start(settings: &Value, address: &str) -> Self {
        Self::start_with(&[], settings, address)
    }

    /// `options` are those of the command line of Brume.
    pub fn start_with(options: &[&str], settings: &Value, address: &str) -> Self {
        Self::start_behind(None, options, settings, address)
    }

    /// `filters` are the lines of the only filter list.
    pub fn start_with_filters(filters: &str, settings: &Value, address: &str) -> Self {
        Self::start_all(None, &[], settings, address, filters, "")
    }

    /// The user turned the animations of the desktop off.
    pub fn start_still(options: &[&str], address: &str) -> Self {
        let look = "[Settings]\ngtk-enable-animations=false\n";
        Self::start_all(None, options, &json!({}), address, "", look)
    }

    /// `proxy` is the one of the system, for HTTP.
    pub fn start_behind(
        proxy: Option<&str>,
        options: &[&str],
        settings: &Value,
        address: &str,
    ) -> Self {
        Self::start_all(proxy, options, settings, address, "", "")
    }

    fn start_all(
        proxy: Option<&str>,
        options: &[&str],
        settings: &Value,
        address: &str,
        filters: &str,
        look: &str,
    ) -> Self {
        let mut desk = Self::prepare(options, settings, filters, look);
        desk.launch_brume(proxy, address);
        desk
    }

    /// A screen with everything but Brume.
    fn prepare(options: &[&str], settings: &Value, filters: &str, look: &str) -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        // Not in the folder of the build: the name of a socket has to be short.
        let folder =
            std::env::temp_dir().join(format!("brume-test-{}-{count}", std::process::id()));
        let lists = folder.join("data/blocker/lists");
        fs::create_dir_all(&lists).unwrap();
        // The browser downloads its lists when it has none.
        fs::write(
            lists.join("test"),
            format!("[Adblock Plus 2.0]\n/never-requested/\n##.advert\n{filters}\n"),
        )
        .unwrap();

        let system = folder.join(".config/gtk-4.0");
        fs::create_dir_all(&system).unwrap();
        fs::write(system.join("settings.ini"), look).unwrap();

        let mut screen = Command::new("Xvfb")
            .args(["-displayfd", "1", "-screen", "0", "1280x800x24"])
            .arg("-fbdir")
            .arg(&folder)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("these tests need Xvfb, openbox and xdotool");
        let mut number = String::new();
        let mut output = BufReader::new(screen.stdout.take().unwrap());
        output.read_line(&mut number).unwrap();
        let mut desk = Self {
            screen,
            display: format!(":{}", number.trim()),
            folder,
            programs: Vec::new(),
            options: options.iter().map(|&option| option.to_owned()).collect(),
            channel: None,
            has_keyring: false,
        };
        desk.launch(Command::new("openbox"));
        let settings = if used::is_asked() {
            desk.serve_once();
            used::changed(desk.settings(), settings)
        } else {
            used::changed(serde_json::from_str(QUIET).unwrap(), settings)
        };
        fs::write(desk.folder.join("data/settings.json"), settings.to_string()).unwrap();
        desk
    }

    fn launch_brume(&mut self, proxy: Option<&str>, address: &str) {
        let mut brume = self.brume(address);
        brume.envs(proxy.map(|proxy| ("http_proxy", proxy)));
        if !self.has_option("--steered") {
            return self.launch(brume);
        }
        on_display(&mut brume, &self.display, &self.folder);
        brume.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut program = brume.spawn().unwrap();
        self.channel = Channel::of(&mut program).map(RefCell::new);
        self.programs.push(program);
    }

    fn has_option(&self, name: &str) -> bool {
        self.options.iter().any(|option| option == name)
    }

    fn brume(&self, address: &str) -> Command {
        let mut brume = Command::new("dbus-run-session");
        brume.arg("--");
        if self.has_keyring {
            brume.args(["sh", "-c", WITH_KEYRING, "sh"]);
        }
        brume.arg(program()).arg("--data-dir");
        brume.arg(self.folder.join("data")).args(&self.options);
        brume.arg(address);
        // The whole series can be run again with an option, such as `--native`. A test that is about the web interface
        // says so, and keeps it.
        let more = std::env::var("BRUME_OPTIONS").unwrap_or_default();
        let is_web = self.has_option("--web");
        let more = more.split_whitespace();
        let more = more.filter(|option| !(is_web && *option == "--native"));
        brume.args(more.filter(|option| !self.has_option(option)));
        let extensions = self.folder.join("extensions");
        if extensions.exists() {
            brume.env("BRUME_TRY_EXTENSIONS", extensions);
        }
        brume
    }

    /// A whole start with a page, before the one of the test.
    fn serve_once(&mut self) {
        let site = used::site();
        fs::write(self.folder.join("data/settings.json"), QUIET).unwrap();
        self.launch_brume(None, &site.url("/"));
        wait_until("the page of the first start", || {
            site.count(used::READY) > 0
        });
        self.close();
    }

    /// Closes Brume as a user does.
    pub fn close(&mut self) {
        let mut brume = self.programs.pop().unwrap();
        wait_until("Brume is closed", || {
            self.key("alt+F4");
            brume.try_wait().unwrap().is_some()
        });
    }

    /// Closes Brume, then starts it again with what it kept.
    pub fn start_again(&mut self, address: &str) {
        self.close();
        self.launch_brume(None, address);
    }

    /// Starts Brume again with this extension, without the question.
    pub fn add_extension(&mut self, file: &[u8], address: &str) {
        let folder = self.folder.join("extensions");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("made.zip"), file).unwrap();
        self.start_again(address);
    }

    /// Replaces a file of the folder of Brume.
    pub fn store(&self, name: &str, content: &str) {
        fs::write(self.folder.join("data").join(name), content).unwrap();
    }

    /// When Brume wrote this file of its folder.
    pub fn written(&self, name: &str) -> SystemTime {
        let file = fs::metadata(self.folder.join("data").join(name));
        file.unwrap().modified().unwrap()
    }

    /// The window goes away for a moment, as when the user reads something else, and comes back in front.
    pub fn leave_for_another_program(&self) {
        // GTK has a second window, which is never shown: once this one is away, a search would find the other.
        let mut command = Command::new("xdotool");
        command.args(["search", "--onlyvisible", "--class", "brume"]);
        let found = on_display(&mut command, &self.display, &self.folder)
            .stdout(Stdio::piped())
            .output();
        let found = String::from_utf8(found.unwrap().stdout).unwrap();
        let window = found.trim();
        self.act(&["windowminimize", window]);
        thread::sleep(GESTURE);
        self.act(&["windowactivate", "--sync", window]);
        thread::sleep(GESTURE);
    }

    /// Of the window of Brume.
    fn corner(&self) -> (i32, i32) {
        let mut command = Command::new("xdotool");
        command.args(["search", "--onlyvisible", "--class", "brume"]);
        command.args(["getwindowgeometry", "--shell"]);
        let found = on_display(&mut command, &self.display, &self.folder)
            .stdout(Stdio::piped())
            .output();
        let text = String::from_utf8(found.unwrap().stdout).unwrap();
        let number = |name: &str| {
            let line = text.lines().rev().find_map(|line| line.strip_prefix(name));
            line.and_then(|number| number.parse().ok()).unwrap_or(0)
        };
        (number("X="), number("Y="))
    }

    /// Names of the programs that Brume runs, itself included.
    pub fn processes(&self) -> Vec<String> {
        let list = fs::read_dir("/proc").unwrap().flatten();
        let about = list.filter_map(|entry| {
            let id: u32 = entry.file_name().to_str()?.parse().ok()?;
            let status = fs::read_to_string(entry.path().join("stat")).ok()?;
            // The name is between brackets, then come the state and the parent.
            let (start, end) = (status.find('(')?, status.rfind(')')?);
            let parent = status[end + 1..].split_whitespace().nth(1)?.parse().ok()?;
            Some((id, parent, status[start + 1..end].to_owned()))
        });
        let about: Vec<(u32, u32, String)> = about.collect();
        let mut family: Vec<u32> = self.programs.iter().map(Child::id).collect();
        let mut names = Vec::new();
        let mut next = 0;
        while let Some(&one) = family.get(next) {
            next += 1;
            for (id, parent, name) in &about {
                if *parent == one && !family.contains(id) {
                    family.push(*id);
                    names.push(name.clone());
                }
            }
        }
        names.sort();
        names
    }

    pub fn settings(&self) -> Value {
        self.stored("settings.json")
    }

    /// What Brume wrote in this file of its folder.
    pub fn stored(&self, name: &str) -> Value {
        let stored = fs::read(self.folder.join("data").join(name)).unwrap();
        serde_json::from_slice(&stored).unwrap()
    }

    /// Where the screen shows exactly this color, from top to bottom.
    pub fn pixels(&self, color: [u8; 3]) -> Vec<(u32, u32)> {
        self.pixels_where(|pixel| pixel == color)
    }

    /// Number of pixels of this color, or of what a compressed picture makes of it.
    pub fn pixels_near(&self, color: [u8; 3]) -> usize {
        let is_near = |pixel: [u8; 3]| (0..3).all(|part| pixel[part].abs_diff(color[part]) <= 4);
        self.pixels_where(is_near).len()
    }

    fn pixels_where(&self, is_wanted: impl Fn([u8; 3]) -> bool) -> Vec<(u32, u32)> {
        // The format of `xwd`: numbers, a table of colors, then four bytes for each pixel.
        let image = fs::read(self.folder.join("Xvfb_screen0")).unwrap();
        let number = |index: usize| {
            u32::from_be_bytes(image[index * 4..index * 4 + 4].try_into().unwrap()) as usize
        };
        let (header, line, colors) = (number(0), number(12), number(19));
        image[header + colors * 12..]
            .chunks(line)
            .zip(0..)
            .flat_map(|(pixels, y)| {
                pixels
                    .chunks(4)
                    .zip(0..)
                    .map(move |(pixel, x)| (pixel, x, y))
            })
            .filter(|(pixel, ..)| is_wanted([pixel[2], pixel[1], pixel[0]]))
            .map(|(_, x, y)| (x, y))
            .collect()
    }

    /// Whether the lower part of the screen changes by itself in the next two seconds: the stroke is at the bottom of the tabs.
    pub fn moves(&self) -> bool {
        self.changes_in(7..10)
    }

    /// Whether the large stroke of a new tab moves. It is over the field, whose caret blinks.
    pub fn welcomes(&self) -> bool {
        self.changes_in(0..3)
    }

    /// Whether the picture beside the bookmarks moves. It goes on, and it is under the field.
    pub fn draws(&self) -> bool {
        self.changes_in(4..6)
    }

    /// The same for the whole screen, with the caret of the field.
    pub fn changes(&self) -> bool {
        self.changes_in(0..10)
    }

    /// `part` is in tenths of the height of the screen.
    fn changes_in(&self, part: Range<usize>) -> bool {
        let look = || {
            let image = fs::read(self.folder.join("Xvfb_screen0")).unwrap();
            let tenth = image.len() / 10;
            image[part.start * tenth..part.end * tenth].to_vec()
        };
        let first = look();
        (0..20).any(|_| {
            thread::sleep(Duration::from_millis(100));
            look() != first
        })
    }

    fn launch(&mut self, mut command: Command) {
        let program = on_display(&mut command, &self.display, &self.folder)
            .spawn()
            .unwrap();
        self.programs.push(program);
    }

    /// Shows what a test that fails had before its eyes. `convert` of ImageMagick and Gimp read this format.
    fn leave_picture(&self) {
        let test = thread::current()
            .name()
            .unwrap_or("test")
            .replace("::", "-");
        let picture = std::env::temp_dir().join(format!("brume-test-{test}.xwd"));
        match fs::copy(self.folder.join("Xvfb_screen0"), &picture) {
            Ok(_) => eprintln!("the screen is in {}", picture.display()),
            Err(error) => eprintln!("no picture of the screen: {error}"),
        }
    }

    /// Shows why Brume stopped, if it did. The system says a lot around it.
    fn leave_output(&self) {
        let output = fs::read_to_string(self.folder.join(OUTPUT)).unwrap_or_default();
        match output.find("panicked at") {
            Some(start) => eprintln!("Brume stopped: {}", &output[start..]),
            None => eprintln!("no program said that it stopped"),
        }
    }

    /// Processes of the engine that draw the pages and the interface.
    pub fn engine_processes(&self) -> Vec<u32> {
        let mut found = Vec::new();
        let mut waiting: Vec<_> = self.programs.iter().map(Child::id).collect();
        while let Some(process) = waiting.pop() {
            let folder = format!("/proc/{process}");
            // The names are cut after 15 letters.
            if fs::read_to_string(format!("{folder}/comm"))
                .is_ok_and(|name| name == "WebKitWebProces\n")
            {
                found.push(process);
            }
            let threads = fs::read_dir(format!("{folder}/task"))
                .into_iter()
                .flatten()
                .flatten();
            for thread in threads {
                let children =
                    fs::read_to_string(thread.path().join("children")).unwrap_or_default();
                waiting.extend(
                    children
                        .split_whitespace()
                        .filter_map(|child| child.parse::<u32>().ok()),
                );
            }
        }
        found
    }

    pub fn signal(&self, name: &str, process: u32) {
        let mut command = Command::new("kill");
        let status = command.args(["-s", name, &process.to_string()]).status();
        assert!(status.unwrap().success(), "{name}");
    }

    /// Number of windows on the screen, with the ones of the system.
    pub fn windows(&self) -> usize {
        let mut command = Command::new("xdotool");
        command.args(["search", "--onlyvisible", "--name", "Brume"]);
        let found = on_display(&mut command, &self.display, &self.folder)
            .stdout(Stdio::piped())
            .output();
        found.unwrap().stdout.split(|byte| *byte == b'\n').count() - 1
    }
}

/// Without the screen, the programs stop by themselves.
impl Drop for Desk {
    fn drop(&mut self) {
        if thread::panicking() {
            self.leave_picture();
            self.leave_output();
        }
        let _ = self.screen.kill();
        let _ = self.screen.wait();
        for program in &mut self.programs {
            let _ = program.wait();
        }
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn on_display<'a>(command: &'a mut Command, display: &str, folder: &Path) -> &'a mut Command {
    let output = OpenOptions::new()
        .create(true)
        .append(true)
        .open(folder.join(OUTPUT));
    command
        .env_remove("WAYLAND_DISPLAY")
        .env("DISPLAY", display)
        .env("GDK_BACKEND", "x11")
        .env("HOME", folder)
        .env("XDG_RUNTIME_DIR", folder)
        .env("PULSE_SERVER", "none")
        .stdout(Stdio::null())
        .stderr(output.unwrap())
}
