//! The window, on a hidden screen, with the keys of a real keyboard. It needs Xvfb, openbox and xdotool.

use std::{
    fs,
    io::{BufRead, BufReader},
    process::{Child, Command, Stdio},
};

use super::{Computer, names, ready, waiting::wait_until, write_program};

struct Screen<'a> {
    computer: &'a Computer,
    display: String,
    programs: Vec<Child>,
}

impl<'a> Screen<'a> {
    fn new(computer: &'a Computer) -> Self {
        let mut screen = Command::new("Xvfb")
            .args(["-displayfd", "1", "-screen", "0", "1000x760x24"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("these tests need Xvfb, openbox and xdotool");
        let mut number = String::new();
        let mut output = BufReader::new(screen.stdout.take().unwrap());
        output.read_line(&mut number).unwrap();
        let mut screen = Self {
            computer,
            display: format!(":{}", number.trim()),
            programs: vec![screen],
        };
        screen.start("openbox", &[]);
        screen
    }

    fn command(&self, program: &str) -> Command {
        let mut command = self.computer.command(program.as_ref());
        command
            .env("DISPLAY", &self.display)
            .env("GDK_BACKEND", "x11")
            .stderr(Stdio::null());
        command
    }

    fn start(&mut self, program: &str, arguments: &[&str]) {
        let program = ready(|| self.command(program).args(arguments).spawn());
        self.programs.push(program);
    }

    /// Waits for the screen of the installer that has this title.
    fn shows(&self, title: &str) {
        wait_until(title, || {
            let mut question = self.command("xdotool");
            let answer = question.args(["getactivewindow", "getwindowname"]).output();
            String::from_utf8_lossy(&answer.unwrap().stdout).trim() == title
        });
    }

    fn key(&self, keys: &[&str]) {
        let status = self.command("xdotool").arg("key").args(keys).status();
        assert!(status.unwrap().success());
    }

    /// Tells whether the last program did what it was asked.
    fn end(&mut self) -> bool {
        self.programs.pop().unwrap().wait().unwrap().success()
    }
}

impl Drop for Screen<'_> {
    fn drop(&mut self) {
        for program in self.programs.iter_mut().rev() {
            let _ = program.kill();
            let _ = program.wait();
        }
    }
}

#[test]
fn the_keyboard_is_enough_to_install_open_and_uninstall() {
    let computer = Computer::new();
    let installer = computer.installer();
    let mut screen = Screen::new(&computer);
    screen.start(installer.to_str().unwrap(), &["--language", "fr"]);
    screen.shows("Choisissez votre style");
    assert!(!computer.program().exists());
    screen.key(&["Return"]);
    screen.shows("Brume est installé");
    screen.key(&["Return"]);
    assert!(screen.end());
    wait_until("the start of Brume", || computer.0.join("opened").exists());

    let launcher = computer.program().join("start.sh");
    let launcher = launcher.to_str().unwrap();
    screen.start(launcher, &["--uninstall", "--language", "en"]);
    screen.shows("Uninstall Brume?");
    screen.key(&["Escape"]);
    assert!(!screen.end() && computer.entry().exists());

    screen.start(launcher, &["--uninstall", "--language", "en"]);
    screen.shows("Uninstall Brume?");
    screen.key(&["Return"]);
    screen.shows("Brume is uninstalled");
    screen.key(&["Return"]);
    assert!(screen.end());
    assert!(!computer.program().exists() && !computer.entry().exists());
}

#[test]
fn the_style_is_chosen_with_the_keyboard() {
    for (keys, style) in [
        (&["Up", "Right", "Return"][..], Some("pixel")),
        (&["shift+Tab", "Left", "Down", "Return"], Some("pixel")),
        (&["Up", "Right", "Right", "Return"], None),
        // The Tab key only goes to the card that is chosen.
        (
            &["Up", "Right", "Tab", "shift+Tab", "Return"],
            Some("pixel"),
        ),
    ] {
        let computer = Computer::new();
        let installer = computer.installer();
        let mut screen = Screen::new(&computer);
        screen.start(installer.to_str().unwrap(), &["--language", "en"]);
        screen.shows("Choose your style");
        for key in keys {
            screen.key(&[key]);
        }
        screen.shows("Brume is installed");
        screen.key(&["Escape"]);
        assert!(screen.end());
        // Without this file, Brume is in the simple style.
        let kept = fs::read_to_string(computer.0.join("style"));
        assert_eq!(kept.ok().as_deref(), style, "{keys:?}");
    }
}

#[test]
fn the_style_is_asked_once() {
    let computer = Computer::new();
    computer.install();
    let settings = computer.data().join("Brume/settings.json");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(settings, "{}").unwrap();
    let mut screen = Screen::new(&computer);
    let installer = computer.installer();
    screen.start(installer.to_str().unwrap(), &["--language", "en"]);
    screen.shows("Install Brume again");
    screen.key(&["Escape"]);
    assert!(!screen.end());
}

#[test]
fn a_refusal_changes_nothing() {
    let computer = Computer::new();
    let installer = computer.installer();
    let mut screen = Screen::new(&computer);
    for keys in [&["Escape"][..], &["Tab", "Return"]] {
        screen.start(installer.to_str().unwrap(), &["--language", "en"]);
        screen.shows("Choose your style");
        screen.key(keys);
        assert!(!screen.end());
        assert!(!computer.data().exists() || names(&computer.data()).is_empty());
    }
}

#[test]
fn what_is_missing_can_be_added_while_the_window_waits() {
    let computer = Computer::new();
    let lists_libraries = computer.0.join("bin/ldd");
    let answer = b"#!/bin/sh\necho 'libwebkitgtk-6.0.so.4 => not found'\n";
    write_program(&lists_libraries, answer);
    let installer = computer.installer();
    let mut screen = Screen::new(&computer);
    screen.start(installer.to_str().unwrap(), &["--language", "en"]);
    screen.shows("Choose your style");
    screen.key(&["Return"]);
    screen.shows("Brume is installed, but something is missing");
    screen.key(&["Return"]);
    screen.shows("Brume is installed, but something is missing");
    fs::remove_file(lists_libraries).unwrap();
    screen.key(&["Return"]);
    screen.shows("Brume is installed");
    screen.key(&["Escape"]);
    assert!(screen.end());
}
