//! Compares the speed of Brume with the one of Edge on this machine: `cargo bench --bench speed`.
//!
//! Both open the same local page, on a desktop that is not shown, with a new profile that was already
//! used once. The page tells itself when it is drawn. The machine must do nothing else meanwhile.

// The other browsers, and the way to drive them, are those of Windows.
#[cfg(windows)]
#[path = "comparison.rs"]
mod comparison;

fn main() {
    // `cargo test --all-targets` also runs this program, without this argument.
    #[cfg(windows)]
    if std::env::args().any(|argument| argument == "--bench") {
        comparison::run();
    }
}
