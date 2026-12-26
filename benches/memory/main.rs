//! Compares the memory of Brume with the one of the other browsers of this machine:
//! `cargo bench --bench memory`. The conditions are described in `docs/development.md`.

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
