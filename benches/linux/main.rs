//! Measures Brume on Linux, on a hidden screen: `scripts/measure-linux.sh`.
//!
//! Every round is printed, even the bad ones. What it needs: Xvfb, openbox, xdotool and dbus-run-session.
//!
//! - `times`: from the start to the page on the screen, a new tab, the return to a tab that was closed by the sleep;
//! - `rest`: memory and processor when nobody touches anything, with an empty page, the page of a new tab, ten tabs.
//!
//! The private memory is the one to compare. The shared part of the other figure (PSS) goes down when another
//! WebKit runs on the machine. The pages are drawn by the processor: a graphics card would change the figures.

#[cfg(target_os = "linux")]
mod processes;
#[cfg(target_os = "linux")]
mod rounds;
#[cfg(target_os = "linux")]
mod screen;
#[cfg(target_os = "linux")]
mod site;

#[cfg(target_os = "linux")]
fn main() {
    // `cargo test --all-targets` also runs this program, without this argument.
    if std::env::args().any(|argument| argument == "--bench") {
        rounds::run();
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}
