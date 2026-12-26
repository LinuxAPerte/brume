//! Brume with its example pages, to try a style before the installation. It lives in a temporary folder, with its data,
//! and everything goes away when its window is closed.

use std::{
    env, fs, io,
    path::Path,
    process::{self, Command},
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

use crate::{
    failure::{Fault, at},
    install, installed,
    package::Package,
    platform::registry::{Registry, Value, Values},
    styles::Style,
    waiting::retry,
};

/// Time left to the processes of the engine and to the antivirus, which hold some files after the end of Brume.
const PATIENCE: Duration = Duration::from_secs(15);

/// Whether this computer has WebView2, which Brume needs to show anything.
pub fn is_possible() -> bool {
    // The numbers are those of WebView2, where Microsoft says that programs must look.
    const USER: &str =
        r"Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    const COMPUTER: &str =
        r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    [
        (Registry::Computer, COMPUTER),
        (Registry::CurrentUser, USER),
    ]
    .iter()
    .any(|(registry, path)| (registry.read(path, &["pv"])).is_ok_and(|values| has_version(&values)))
}

/// An engine that was removed can leave an empty version, or this one.
fn has_version(values: &Values) -> bool {
    let is_version = |value: &Value| matches!(value, Value::Text(text) if !["", "0.0.0.0"].contains(&text.as_str()));
    values.iter().any(|(_, value)| is_version(value))
}

/// Opens Brume in this style, and waits for the end of it. `reached` receives 1 once it is open.
pub fn run(package: &Package, style: Style, reached: &AtomicUsize) -> Result<(), Fault> {
    let folder = env::temp_dir().join(format!("brume-demo-{}", process::id()));
    run_in(&folder, package, style, reached)
}

fn run_in(
    folder: &Path,
    package: &Package,
    style: Style,
    reached: &AtomicUsize,
) -> Result<(), Fault> {
    // It must be new: nothing that was already there is started, nor deleted.
    fs::create_dir(folder).map_err(at(folder))?;
    let result = open(folder, package, style, reached);
    let removed = retry(PATIENCE, || fs::remove_dir_all(folder));
    result.and(removed.map_err(at(folder)))
}

fn open(
    folder: &Path,
    package: &Package,
    style: Style,
    reached: &AtomicUsize,
) -> Result<(), Fault> {
    for file in &package.files {
        let path = folder.join(file.name);
        install::write_new(&path, file.content).map_err(at(&path))?;
    }
    let program = folder.join(installed::PROGRAM);
    let mut brume = Command::new(&program)
        .args(["--demo", "--style", style.code(), "--data-dir"])
        .arg(folder.join("demo-data"))
        // Windows does not delete the folder where a program was started.
        .current_dir(env::temp_dir())
        .spawn()
        .map_err(at(&program))?;
    reached.store(1, Ordering::Relaxed);
    let status = brume.wait().map_err(at(&program))?;
    if status.success() {
        Ok(())
    } else {
        Err(at(&program)(io::Error::other(status.to_string())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_engine_has_a_version() {
        let value = |text: &str| vec![("pv", Value::Text(text.into()))];
        assert!(has_version(&value("159.0.4402.78")));
        for values in [vec![], value(""), value("0.0.0.0")] {
            assert!(!has_version(&values));
        }
    }

    #[test]
    fn a_folder_that_was_already_there_is_not_used() {
        let folder = crate::test_folder::TestFolder::new();
        let package = Package {
            program: b"",
            version: "0.4.0",
            files: Vec::new(),
        };
        let reached = AtomicUsize::new(0);
        assert!(run_in(folder.path(), &package, Style::Simple, &reached).is_err());
        assert!(folder.path().exists());
        assert_eq!(reached.load(Ordering::Relaxed), 0);
    }
}
