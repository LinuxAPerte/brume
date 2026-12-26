//! An installer that did not arrive whole.

use std::fs;

use crate::harness::{Computer, PROGRAM};

#[test]
fn a_damaged_installer_installs_nothing() {
    let computer = Computer::new();
    let whole = fs::read(computer.download("0.2.0")).unwrap();
    let program = fs::read(PROGRAM).unwrap().len();
    let mut changed = whole.clone();
    changed[program + 100] ^= 1;
    let cuts = [
        &changed[..],
        &whole[..whole.len() - 1],
        &whole[..program + 100],
        // Nothing is left but the program, which is also the uninstaller.
        &whole[..program],
    ];
    for damaged in cuts {
        let quiet = computer.start(&computer.save(damaged), &["--quiet"]);
        assert_eq!(quiet.wait(), 1);
        assert_eq!(computer.left(), ["Places/Local/"]);
    }
    let setup = computer.start(&computer.save(&changed), &["--language fr"]);
    computer.wait_for("Fermer");
    assert_eq!(computer.buttons(), ["Fermer"]);
    computer.press("Fermer");
    assert_eq!(setup.wait(), 1);
    assert_eq!(computer.left(), ["Places/Local/"]);
}

#[test]
fn a_cut_installer_does_not_touch_the_installed_version() {
    let computer = Computer::new();
    computer
        .start(&computer.download("0.1.0"), &["--quiet"])
        .wait();
    let before = computer.left();
    let whole = fs::read(computer.download("0.2.0")).unwrap();
    let program = fs::read(PROGRAM).unwrap().len();
    let setup = computer.start(&computer.save(&whole[..program]), &["--quiet"]);
    assert_eq!(setup.wait(), 1);
    assert_eq!(computer.left(), before);
    assert_eq!(computer.registered("DisplayVersion").unwrap(), "0.1.0");
}
