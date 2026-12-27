//! The choice of the style, with the real Brume, which keeps it in its settings.

use std::{env, fs, path::Path, thread};

use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN, VK_RIGHT, VK_TAB};

use crate::harness::{Computer, Process, wait_until};

const SIMPLE: &str = "Simple : clair et moderne.";
const PIXEL: &str = "Pixel : dessiné au pixel, façon rétro.";
const TRY: &str = "Essayer d’abord";
const FORMER: &str = r#"{ "theme": "dark", "keptSites": ["example.com"] }"#;

impl Computer {
    /// A computer where this version is installed, with the settings of a user.
    fn with_former(version: &str) -> Self {
        let computer = Self::new();
        let setup = computer.start(&computer.download_brume(version), &["--quiet"]);
        assert_eq!(setup.wait(), 0);
        computer.write_settings(FORMER);
        computer
    }

    /// Opens the installed Brume, with the data of this computer.
    fn open_brume(&self) -> Process {
        let program = self.program().join("brume.exe");
        let (program, data) = (program.display(), self.data());
        let line = format!("\"{program}\" --data-dir \"{}\"", data.display());
        let brume = self.run_line(&line, &self.places());
        self.wait_for_brume();
        brume
    }

    fn version(&self) -> String {
        self.registered("DisplayVersion").unwrap()
    }
}

#[test]
fn a_new_installation_with_each_style() {
    // What is pressed on the page, then what the settings keep.
    let choices: [(&[&str], _); 3] = [
        (&[], None),
        (&[PIXEL], Some(r#""style":"cells","styles":["cells"]"#)),
        (&[PIXEL, SIMPLE], None),
    ];
    thread::scope(|scope| {
        for (number, (pressed, kept)) in choices.into_iter().enumerate() {
            scope.spawn(move || {
                let computer = Computer::new();
                let setup = computer.start(&computer.download_brume("0.4.0"), &["--language fr"]);
                computer.wait_for("Installer");
                assert!(computer.is_ticked(SIMPLE) && !computer.is_ticked(PIXEL));
                for style in pressed {
                    computer.press(style);
                    // Only one of them is chosen.
                    let other = [SIMPLE, PIXEL].into_iter().find(|other| other != style);
                    wait_until("the style is chosen", || {
                        computer.is_ticked(style) && !computer.is_ticked(other.unwrap())
                    });
                }
                computer.picture(&format!("neuve-{number}-1"));
                computer.press("Installer");
                computer.wait_for("Ouvrir Brume");
                computer.picture(&format!("neuve-{number}-fin"));
                computer.press("Fermer");
                assert_eq!(setup.wait(), 0);
                assert_eq!(computer.version(), "0.4.0");
                let settings = computer.settings();
                match kept {
                    Some(kept) => {
                        assert!(settings.as_ref().unwrap().contains(kept), "{settings:?}")
                    }
                    None => assert_eq!(settings, None),
                }
            });
        }
    });
}

#[test]
fn a_choice_that_is_given_up_leaves_nothing() {
    let computer = Computer::new();
    let setup = computer.start(&computer.download("0.4.0"), &["--language fr"]);
    computer.press(PIXEL);
    wait_until("the style is chosen", || computer.is_ticked(PIXEL));
    computer.press("Annuler");
    assert_eq!(setup.wait(), 1);
    assert_eq!(computer.left(), ["Places/Local/"]);
}

/// Without the mouse: the Tab key goes through everything, in the order of the page, and an arrow changes the style.
#[test]
fn the_page_is_used_with_the_keyboard_alone() {
    let computer = Computer::new();
    let setup = computer.start(&computer.download_brume("0.4.0"), &["--language fr"]);
    computer.wait_for_focus("Installer");
    let order = [
        TRY,
        "Annuler",
        SIMPLE,
        "Raccourci sur le bureau",
        "Installer",
        TRY,
        "Annuler",
        SIMPLE,
    ];
    let mut focused = "Installer";
    for next in order {
        computer.press_key(focused, VK_TAB);
        computer.wait_for_focus(next);
        focused = next;
    }
    computer.press_key(SIMPLE, VK_RIGHT);
    computer.wait_for_focus(PIXEL);
    wait_until("the style is chosen", || {
        computer.is_ticked(PIXEL) && !computer.is_ticked(SIMPLE)
    });
    let shortcut = "Raccourci sur le bureau";
    assert!(computer.is_ticked(shortcut));
    computer.press_space(shortcut);
    wait_until("the box is empty", || !computer.is_ticked(shortcut));
    // Enter on a card accepts, as on the first button.
    computer.press_key(PIXEL, VK_RETURN);
    computer.press_key("Fermer", VK_ESCAPE);
    assert_eq!(setup.wait(), 0);
    let settings = computer.settings().unwrap();
    assert!(settings.contains(r#""styles":["cells"]"#), "{settings}");
    assert!(!computer.desktop_shortcut().exists());
}

#[test]
fn an_update_proposes_the_new_style_and_changes_nothing_alone() {
    let computer = Computer::with_former("0.3.0");
    let settings = computer.data().join("settings.json");
    let update = |pressed: &[&str]| {
        let setup = computer.start(&computer.download_brume("0.4.0"), &["--language fr"]);
        for button in pressed {
            computer.press(button);
        }
        setup.wait()
    };
    // A refusal on each page.
    let see = "Voir le nouveau style";
    assert_eq!(update(&["Annuler"]), 1);
    assert_eq!(update(&[see, SIMPLE, "Annuler"]), 1);
    let setup = computer.start(&computer.download_brume("0.4.0"), &["--language fr"]);
    computer.wait_for(see);
    computer.picture("mise-a-jour-1");
    computer.press(see);
    computer.wait_for(SIMPLE);
    assert!(!computer.is_ticked(SIMPLE) && computer.is_ticked(PIXEL));
    computer.picture("mise-a-jour-2");
    computer.press(SIMPLE);
    wait_until("the style is chosen", || computer.is_ticked(SIMPLE));
    computer.picture("mise-a-jour-3");
    computer.press("Annuler");
    assert_eq!(setup.wait(), 1);
    assert_eq!(computer.version(), "0.3.0");
    assert_eq!(fs::read_to_string(&settings).unwrap(), FORMER);

    assert_eq!(update(&["Mettre à jour", "Fermer"]), 0);
    assert_eq!(computer.version(), "0.4.0");
    assert_eq!(fs::read_to_string(&settings).unwrap(), FORMER);
    // The next ones say nothing of the styles.
    let setup = computer.start(&computer.download_brume("0.4.0"), &["--language fr"]);
    computer.wait_for("Réinstaller");
    computer.picture("reinstallation");
    assert!(!computer.buttons().contains(&see.into()));
    computer.press("Réinstaller");
    computer.press("Fermer");
    assert_eq!(setup.wait(), 0);
    assert_eq!(fs::read_to_string(&settings).unwrap(), FORMER);
}

#[test]
fn an_update_adds_the_style_that_is_asked() {
    let computer = Computer::with_former("0.3.0");
    let setup = computer.start(&computer.download_brume("0.4.0"), &["--language fr"]);
    for button in ["Voir le nouveau style", SIMPLE, "Mettre à jour"] {
        computer.press(button);
    }
    computer.press("Fermer");
    assert_eq!(setup.wait(), 0);
    let settings = computer.settings().unwrap();
    for part in [
        r#""style":"simple","styles":["simple","cells"]"#,
        r#""theme":"dark""#,
        r#""keptSites":["example.com"]"#,
    ] {
        assert!(settings.contains(part), "{part}: {settings}");
    }
}

/// The installer that people have, whose path is in `BRUME_FORMER_SETUP`, then an update, a new installation over it,
/// and the end.
#[test]
#[ignore = "needs the installer of version 0.3.0"]
fn the_life_of_the_real_former_version() {
    let former = env::var("BRUME_FORMER_SETUP").expect("the path of the former installer");
    let computer = Computer::new();
    let setup = computer.start(Path::new(&former), &["--quiet"]);
    assert_eq!(setup.wait(), 0);
    assert_eq!(computer.version(), "0.3.0");
    let brume = computer.open_brume();
    computer.close_brume();
    assert_eq!(brume.wait(), 0);
    // It writes them without being asked anything: the new one knows that the user is not new.
    assert!(computer.settings().is_some());
    computer.add_data();
    computer.write_settings(FORMER);
    let is_kept = || {
        [
            ("settings.json", FORMER),
            ("bookmarks.json", "[]"),
            ("engine/Cookies", "cookies"),
        ]
        .iter()
        .all(|(file, content)| {
            fs::read_to_string(computer.data().join(file)).is_ok_and(|kept| kept == *content)
        })
    };

    for button in ["Mettre à jour", "Réinstaller"] {
        let setup = computer.start(&computer.download_brume("0.4.0"), &["--language fr"]);
        computer.press(button);
        computer.wait_for("Ouvrir Brume");
        computer.press("Fermer");
        assert_eq!(setup.wait(), 0);
        assert_eq!(computer.version(), "0.4.0");
        assert!(is_kept(), "{button}");
    }

    let line = computer.registered("UninstallString").unwrap();
    let line = format!("{line} --language fr");
    let uninstaller = computer.run_line(&line, &computer.program());
    computer.wait_for("Désinstaller");
    assert!(computer.is_ticked("Garder mes données"));
    computer.picture("desinstallation-1");
    computer.press("Désinstaller");
    computer.wait_for("Fermer");
    computer.picture("desinstallation-2");
    computer.press("Fermer");
    assert_eq!(uninstaller.wait(), 0);
    uninstaller.wait_for_all();
    assert!(is_kept() && !computer.program().exists());
    assert!(!computer.start_menu().exists() && !computer.desktop_shortcut().exists());
}

#[test]
fn an_update_that_is_given_up_changes_nothing() {
    let computer = Computer::with_former("0.3.0");
    // Brume is open, so its files cannot be replaced.
    let brume = computer.open_brume();
    // It writes down that its first opening was shown.
    let is_written = || {
        computer
            .settings()
            .is_some_and(|settings| settings.contains("arrived"))
    };
    wait_until("Brume has written its settings", is_written);
    let settings = computer.settings();
    let setup = computer.start(&computer.download_brume("0.4.0"), &["--language fr"]);
    for button in ["Voir le nouveau style", SIMPLE, PIXEL, "Mettre à jour"] {
        computer.press(button);
    }
    computer.wait_for("Réessayer");
    computer.picture("brume-ouvert");
    computer.press("Annuler");
    assert_eq!(setup.wait(), 1);
    assert_eq!(computer.version(), "0.3.0");
    assert_eq!(computer.settings(), settings);
    computer.close_brume();
    brume.wait_for_all();
}
