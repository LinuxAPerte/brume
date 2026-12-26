//! A hidden screen, read from its file, and Brume on it.

use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub type Color = [u8; 3];

const WIDTH: usize = 1280;
const HEIGHT: usize = 800;
/// One point out of four in each direction is enough to follow what is drawn.
const STEP: usize = 4;
/// Part of the points that may still be moving when the screen is said to be complete.
const MOVING: f64 = 0.005;

pub struct Desk {
    pub screen: Child,
    pub brume: Child,
    others: Vec<Child>,
    pub started: Instant,
    program: PathBuf,
    home: PathBuf,
    display: String,
}

/// What the screen showed since a gesture.
pub struct Film(Vec<(Duration, Vec<Color>)>);

impl Desk {
    /// `home` keeps what a first start leaves there: the filters and the drawing programs already made.
    pub fn open(program: &Path, home: &Path, options: &[&str], address: &str) -> Self {
        let mut screen = Command::new("Xvfb")
            .args(["-displayfd", "1", "-screen", "0", "1280x800x24"])
            .arg("-fbdir")
            .arg(home)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("the measure needs Xvfb, openbox, xdotool and dbus-run-session");
        let mut number = String::new();
        let mut output = BufReader::new(screen.stdout.take().unwrap());
        output.read_line(&mut number).unwrap();
        let display = format!(":{}", number.trim());
        let manager = on_screen(&mut Command::new("openbox"), &display, home)
            .spawn()
            .unwrap();
        thread::sleep(Duration::from_secs(1));
        let mut brume = Command::new("dbus-run-session");
        brume.arg("--").arg(program).arg("--data-dir");
        brume.arg(home.join("data")).args(options).arg(address);
        let started = Instant::now();
        let brume = on_screen(&mut brume, &display, home).spawn().unwrap();
        Self {
            screen,
            brume,
            others: vec![manager],
            started,
            program: program.to_owned(),
            home: home.to_owned(),
            display,
        }
    }

    /// Opens another tab, as a link clicked in another program does.
    pub fn open_tab(&mut self, address: &str) {
        let mut second = Command::new(&self.program);
        second.arg("--data-dir").arg(self.home.join("data"));
        let status = on_screen(second.arg(address), &self.display, &self.home).status();
        assert!(status.unwrap().success(), "the running window took nothing");
    }

    /// The time counts from here: `xdotool` itself takes a few milliseconds.
    pub fn key(&self, keys: &str) -> Instant {
        let now = Instant::now();
        let mut command = Command::new("xdotool");
        command.args(["key", "--delay", "0", keys]);
        let status = on_screen(&mut command, &self.display, &self.home).status();
        assert!(status.unwrap().success());
        now
    }

    fn points(&self) -> Vec<Color> {
        // The format of `xwd`: numbers, a table of colors, then four bytes for each point.
        let image = fs::read(self.home.join("Xvfb_screen0")).unwrap();
        let start = image.len() - WIDTH * HEIGHT * 4;
        let lines = image[start..].chunks_exact(WIDTH * 4).step_by(STEP);
        lines
            .flat_map(|line| line.as_chunks().0.iter().step_by(STEP))
            .map(|&[blue, green, red, _]| [red, green, blue])
            .collect()
    }

    pub fn film(&self, since: Instant, length: Duration) -> Film {
        let mut frames = Vec::new();
        while since.elapsed() < length {
            let points = self.points();
            frames.push((since.elapsed(), points));
            thread::sleep(Duration::from_millis(4));
        }
        Film(frames)
    }

    /// Asks the window to close, then stops the screen. Returns false when Brume had to be stopped.
    pub fn close(mut self) -> bool {
        self.key("alt+F4");
        let limit = Instant::now() + Duration::from_secs(10);
        let mut is_over = false;
        while !is_over && Instant::now() < limit {
            is_over = self.brume.try_wait().unwrap().is_some();
            thread::sleep(Duration::from_millis(50));
        }
        let _ = self.screen.kill();
        let _ = self.screen.wait();
        let _ = self.brume.wait();
        for other in &mut self.others {
            let _ = other.wait();
        }
        is_over
    }
}

impl Film {
    /// First time that the middle of the page has this color, or what the picture of a closed page makes of it: its
    /// compression moves the colors a little.
    pub fn shows(&self, color: Color) -> Option<Duration> {
        let middle = HEIGHT / STEP / 2 * (WIDTH / STEP) + WIDTH / STEP * 5 / 8;
        let mut frames = self.0.iter();
        frames
            .find(|(_, points)| (0..3).all(|part| points[middle][part].abs_diff(color[part]) <= 4))
            .map(|(time, _)| *time)
    }

    /// First time that the buttons at the top right look like in the last picture. They are the part of the bars
    /// that depends on nothing.
    pub fn has_bars(&self) -> Option<Duration> {
        let (_, last) = self.0.last()?;
        let is_there = |points: &[Color]| {
            (0..last.len())
                .filter(|index| {
                    let (x, y) = (index % (WIDTH / STEP), index / (WIDTH / STEP));
                    y < 48 / STEP && x > (WIDTH - 240) / STEP && x < (WIDTH - 8) / STEP
                })
                .all(|index| points[index] == last[index])
        };
        let mut frames = self.0.iter();
        frames
            .find(|(_, points)| is_there(points))
            .map(|(time, _)| *time)
    }

    /// Time from which the screen looks like its last picture. What still moves at the end does not count.
    pub fn is_complete(&self) -> Option<Duration> {
        let (end, last) = self.0.last()?;
        let calm = end.checked_sub(Duration::from_secs(1))?;
        let is_still: Vec<bool> = (0..last.len())
            .map(|index| {
                let mut late = self.0.iter().filter(|(time, _)| *time > calm);
                late.all(|(_, points)| points[index] == last[index])
            })
            .collect();
        let limit = (last.len() as f64 * MOVING) as usize;
        let is_ready = |points: &[Color]| {
            let changed = (0..last.len()).filter(|&index| is_still[index]);
            changed
                .filter(|&index| points[index] != last[index])
                .count()
                <= limit
        };
        let ready = self
            .0
            .iter()
            .rev()
            .take_while(|(_, points)| is_ready(points));
        ready.last().map(|(time, _)| *time)
    }
}

fn on_screen<'a>(command: &'a mut Command, display: &str, home: &Path) -> &'a mut Command {
    command
        .env_remove("WAYLAND_DISPLAY")
        .env("DISPLAY", display)
        .env("GDK_BACKEND", "x11")
        .env("HOME", home)
        .env("XDG_RUNTIME_DIR", home)
        .env("PULSE_SERVER", "none")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
}
