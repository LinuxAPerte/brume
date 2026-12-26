//! The style chosen at the installation, which the real Brume keeps in its settings.

use std::fs;

use crate::harness::Computer;

impl Computer {
    /// The settings of Brume, without the spaces. Nothing if there is no file.
    pub fn settings(&self) -> Option<String> {
        let text = fs::read_to_string(self.data().join("settings.json")).ok()?;
        Some(text.split_whitespace().collect())
    }

    pub fn write_settings(&self, text: &str) {
        fs::create_dir_all(self.data()).unwrap();
        fs::write(self.data().join("settings.json"), text).unwrap();
    }
}

#[test]
fn a_quiet_installation_keeps_the_chosen_style() {
    for (option, kept) in [
        ("--style pixel", r#""style":"cells","styles":["cells"]"#),
        (
            "--style both",
            r#""style":"simple","styles":["simple","cells"]"#,
        ),
    ] {
        let computer = Computer::new();
        let setup = computer.start(&computer.download_brume("0.4.0"), &["--quiet", option]);
        assert_eq!(setup.wait(), 0);
        let settings = computer.settings().unwrap();
        assert!(settings.contains(kept), "{option}: {settings}");
    }
    // A Brume without settings has the simple style: nothing is written for it.
    let computer = Computer::new();
    let setup = computer.start(
        &computer.download_brume("0.4.0"),
        &["--quiet --style simple"],
    );
    assert_eq!(setup.wait(), 0);
    assert_eq!(computer.settings(), None);
}

#[test]
fn an_update_without_a_choice_changes_no_setting() {
    const FORMER: &str = r#"{ "theme": "dark", "keptSites": ["example.com"] }"#;
    let computer = Computer::new();
    computer.write_settings(FORMER);
    let setup = computer.start(&computer.download_brume("0.4.0"), &["--quiet"]);
    assert_eq!(setup.wait(), 0);
    let path = computer.data().join("settings.json");
    assert_eq!(fs::read_to_string(path).unwrap(), FORMER);

    let setup = computer.start(
        &computer.download_brume("0.4.0"),
        &["--quiet --style simple"],
    );
    assert_eq!(setup.wait(), 0);
    let settings = computer.settings().unwrap();
    for part in [
        r#""style":"simple""#,
        r#""theme":"dark""#,
        r#""keptSites":["example.com"]"#,
    ] {
        assert!(settings.contains(part), "{part}: {settings}");
    }
}

/// It was installed, but never opened. Without a word from the installer, the new Brume would show the other style.
#[test]
fn an_update_without_settings_keeps_the_former_style() {
    let computer = Computer::new();
    for version in ["0.3.0", "0.4.0"] {
        assert_eq!(computer.settings(), None);
        let setup = computer.start(&computer.download_brume(version), &["--quiet"]);
        assert_eq!(setup.wait(), 0);
    }
    let settings = computer.settings().unwrap();
    let kept = r#""style":"cells","styles":["cells"]"#;
    assert!(settings.contains(kept), "{settings}");
}

#[test]
fn a_choice_that_brume_cannot_keep_is_said() {
    let computer = Computer::new();
    computer.write_settings("{oops");
    let options = ["--language en --style pixel"];
    let setup = computer.start(&computer.download_brume("0.4.0"), &options);
    computer.press("Install");
    computer.press("Continue");
    computer.press("Close");
    assert_eq!(setup.wait(), 0);
    assert_eq!(computer.registered("DisplayVersion").unwrap(), "0.4.0");
    assert_eq!(computer.settings().unwrap(), "{oops");
}
