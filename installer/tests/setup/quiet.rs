//! The quiet mode, for the tools that install programs.

use std::fs;

use crate::harness::Computer;

fn quiet_line(computer: &Computer) -> String {
    computer.registered("QuietUninstallString").unwrap()
}

#[test]
fn a_quiet_life_keeps_the_data() {
    let computer = Computer::new();
    computer.add_data();
    let setup = computer.start(&computer.download("0.2.0"), &["--quiet"]);
    assert_eq!(setup.wait(), 0);
    assert!(computer.start_menu().exists() && !computer.desktop_shortcut().exists());

    let uninstaller = computer.run_line(&quiet_line(&computer), &computer.program());
    assert_eq!(uninstaller.wait(), 0);
    uninstaller.wait_for_all();
    assert!(!computer.program().exists());
    assert_eq!(
        computer
            .left()
            .iter()
            .filter(|path| path.contains("Local/Brume/"))
            .count(),
        4
    );
    assert!(!computer.left().iter().any(|path| path.starts_with("Temp/")));
}

#[test]
fn a_wrong_option_does_not_open_a_dialog() {
    let computer = Computer::new();
    let setup = computer.start(&computer.download("0.2.0"), &["--unknown", "--quiet"]);
    assert_eq!(setup.wait(), 1);
    assert_eq!(computer.left(), ["Places/Local/"]);
}

#[test]
fn a_file_of_the_user_keeps_its_folder() {
    let computer = Computer::new();
    computer
        .start(&computer.download("0.2.0"), &["--quiet"])
        .wait();
    fs::write(computer.program().join("note.txt"), "from the user").unwrap();
    let uninstaller = computer.run_line(&quiet_line(&computer), &computer.program());
    assert_eq!(uninstaller.wait(), 0);
    uninstaller.wait_for_all();
    assert_eq!(
        computer.left(),
        [
            "Places/Local/",
            "Places/Local/Programs/",
            "Places/Local/Programs/Brume/",
            "Places/Local/Programs/Brume/note.txt",
            "Places/Start menu/",
        ]
    );
}
