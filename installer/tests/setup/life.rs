//! The life of an installation, from the first dialog to the last file.

use std::{fs, path::Path};

use crate::harness::Computer;

/// Starts the uninstallation as Windows does: from its folder, with the command line of the registry.
fn uninstall(computer: &Computer, options: &str) -> crate::harness::Process {
    let line = computer.registered("UninstallString").unwrap();
    computer.run_line(&format!("{line} {options}"), &computer.program())
}

#[test]
fn a_life_in_french() {
    let computer = Computer::new();
    computer.add_data();

    let setup = computer.start(&computer.download("0.1.0"), &["--language fr"]);
    computer.press("Installer");
    computer.press("Ouvrir Brume");
    // The program that plays the part of Brume does not know the option that gives the data folder:
    // its dialog shows that it was started with it, and not with the data of the user.
    computer.wait_for(closing());
    assert_eq!(setup.wait(), 0);
    assert_eq!(computer.registered("DisplayVersion").unwrap(), "0.1.0");
    assert!(computer.start_menu().exists() && computer.desktop_shortcut().exists());

    let update = computer.start(&computer.download("0.2.0"), &["--language fr"]);
    computer.wait_for("Mettre à jour");
    computer.press("Mettre à jour");
    // Brume is open. Trying again changes nothing until it is closed.
    computer.wait_for("Réessayer");
    assert_eq!(
        fs::read(computer.program().join("LICENSE")).unwrap(),
        b"0.1.0"
    );
    computer.press(closing());
    setup.wait_for_all();
    computer.press("Réessayer");
    computer.wait_for("Ouvrir Brume");
    computer.press("Fermer");
    assert_eq!(update.wait(), 0);
    assert_eq!(computer.registered("DisplayVersion").unwrap(), "0.2.0");
    assert_eq!(
        fs::read(computer.program().join("LICENSE")).unwrap(),
        b"0.2.0"
    );

    let uninstaller = uninstall(&computer, "--language fr");
    computer.wait_for("Désinstaller");
    assert!(computer.is_ticked("Garder mes données"));
    computer.press("Désinstaller");
    computer.press("Fermer");
    assert_eq!(uninstaller.wait(), 0);
    uninstaller.wait_for_all();
    assert_eq!(computer.registered("DisplayVersion"), None);
    assert_eq!(
        computer.left(),
        [
            "Places/Desktop/",
            "Places/Local/",
            "Places/Local/Brume/",
            "Places/Local/Brume/bookmarks.json",
            "Places/Local/Brume/engine/",
            "Places/Local/Brume/engine/Cookies",
            "Places/Local/Programs/",
            "Places/Start menu/",
        ]
    );
}

/// The last button of the dialog of an unknown option, which follows the language of Windows.
fn closing() -> &'static str {
    // Read once from the program itself: `Close` or `Fermer`.
    static TEXT: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        let computer = Computer::new();
        let program = Path::new(crate::harness::PROGRAM);
        let _process = computer.start(program, &["--unknown"]);
        crate::harness::wait_until("a dialog", || !computer.buttons().is_empty());
        computer.buttons().remove(0)
    });
    &TEXT
}

#[test]
fn a_life_in_english_until_nothing_is_left() {
    let computer = Computer::new();
    let setup = computer.start(&computer.download("0.2.0"), &["--language en"]);
    computer.empty_box("Install");
    computer.press("Install");
    computer.wait_for("Open Brume");
    computer.press("Close");
    assert_eq!(setup.wait(), 0);
    assert!(!computer.desktop_shortcut().exists() && computer.start_menu().exists());

    computer.add_data();
    let uninstaller = uninstall(&computer, "--language en");
    computer.press(
        "Delete my data: bookmarks, settings, saved passwords and the sites that stay signed in",
    );
    computer.press("Uninstall");
    computer.press("Close");
    assert_eq!(uninstaller.wait(), 0);
    uninstaller.wait_for_all();
    assert_eq!(
        computer.left(),
        [
            "Places/Local/",
            "Places/Local/Programs/",
            "Places/Start menu/"
        ]
    );
}

#[test]
fn nothing_happens_without_a_yes() {
    let computer = Computer::new();
    let setup = computer.start(&computer.download("0.2.0"), &["--language en"]);
    computer.press("Cancel");
    assert_eq!(setup.wait(), 1);
    assert_eq!(computer.left(), ["Places/Local/"]);

    computer
        .start(&computer.download("0.2.0"), &["--quiet"])
        .wait();
    let before = computer.left();
    let uninstaller = uninstall(&computer, "--language en");
    computer.wait_for("Uninstall");
    // There is no data, so there is no question about it.
    assert_eq!(computer.buttons(), ["Cancel", "Uninstall"]);
    computer.press("Cancel");
    assert_eq!(uninstaller.wait(), 1);
    assert_eq!(computer.left(), before);
}
