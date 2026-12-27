//! The dialogs without a mouse, and the ways to leave them.

use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_ESCAPE, VK_RETURN, VK_TAB};

use crate::harness::Computer;

#[test]
fn escape_and_the_cross_refuse() {
    let leave: [fn(&Computer); 2] = [
        |computer| computer.press_key("Install", VK_ESCAPE),
        |computer| computer.use_cross("Install"),
    ];
    for leave in leave {
        let computer = Computer::new();
        let setup = computer.start(&computer.download("0.2.0"), &["--language en"]);
        leave(&computer);
        assert_eq!(setup.wait(), 1);
        assert_eq!(computer.left(), ["Places/Local/"]);
    }
}

#[test]
fn enter_presses_the_button_that_has_the_focus() {
    let computer = Computer::new();
    let setup = computer.start(&computer.download("0.2.0"), &["--language en"]);
    // The key that opened the program may still be down.
    computer.hold_key("Install", VK_RETURN);
    computer.press_key("Install", VK_TAB);
    computer.press_key("Try it first", VK_TAB);
    computer.press_key("Install", VK_RETURN);
    assert_eq!(setup.wait(), 1);
    assert_eq!(computer.left(), ["Places/Local/"]);

    let setup = computer.start(&computer.download("0.2.0"), &["--language en"]);
    computer.press_key("Install", VK_RETURN);
    computer.press_key("Open Brume", VK_ESCAPE);
    assert_eq!(setup.wait(), 0);
    assert!(computer.start_menu().exists());
}

#[test]
fn the_arrows_choose_what_to_do_with_the_data() {
    const DELETE: &str =
        "Delete my data: bookmarks, settings, saved passwords and the sites that stay signed in";
    let computer = Computer::new();
    computer.add_data();
    computer
        .start(&computer.download("0.2.0"), &["--quiet"])
        .wait();
    let line = computer.registered("UninstallString").unwrap();
    let uninstaller = computer.run_line(&format!("{line} --language en"), &computer.program());
    // From the first button to the last one, then to the choices.
    computer.press_key("Uninstall", VK_TAB);
    computer.press_key("Cancel", VK_TAB);
    computer.press_key("Keep my data", VK_DOWN);
    crate::harness::wait_until("the other choice", || computer.is_ticked(DELETE));
    assert!(!computer.is_ticked("Keep my data"));
    computer.press_key(DELETE, VK_ESCAPE);
    assert_eq!(uninstaller.wait(), 1);
}

#[test]
fn a_refusal_is_kept_when_the_window_comes_back() {
    let computer = Computer::new();
    computer
        .start(&computer.download("0.2.0"), &["--quiet"])
        .wait();
    let before = computer.left();
    let line = computer.registered("UninstallString").unwrap();
    let uninstaller = computer.run_line(&format!("{line} --language en"), &computer.program());
    computer.press_key("Uninstall", VK_TAB);
    computer.wait_for_focus("Cancel");
    computer.reduce_and_restore("Cancel");
    computer.press_key("Cancel", VK_RETURN);
    assert_eq!(uninstaller.wait(), 1);
    assert_eq!(computer.left(), before);
}
