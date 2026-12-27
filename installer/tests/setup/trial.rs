//! The real Brume with its short guide, opened from the page of the styles.

use std::{fs, thread, time::Duration};

use crate::harness::{Computer, wait_until};

const TRY: &str = "Essayer d’abord";
const PIXEL: &str = "Pixel : dessiné au pixel, façon rétro.";

impl Computer {
    /// The folders of the demonstration in the temporary folder of this computer.
    fn trials(&self) -> usize {
        let left = self.left();
        let is_trial = |path: &&String| path.starts_with("Temp/brume-demo-");
        left.iter().filter(is_trial).count()
    }
}

#[test]
fn a_style_is_tried_then_nothing_is_left_of_it() {
    let computer = Computer::new();
    let setup = computer.start(&computer.download_brume("0.4.0"), &["--language fr"]);
    computer.wait_for("Installer");
    computer.press(PIXEL);
    computer.press(TRY);
    computer.wait_for_brume();
    // Each step of the installer stays at least this long.
    thread::sleep(Duration::from_secs(1));
    computer.picture("essai");
    assert!(computer.trials() > 0);
    // Nothing of the installer can be used meanwhile.
    assert!(computer.buttons().is_empty());
    computer.close_brume();
    computer.wait_for_focus(TRY);
    // The style that was tried is still chosen.
    assert!(computer.is_ticked(PIXEL));
    assert_eq!(computer.trials(), 0);
    computer.press("Annuler");
    assert_eq!(setup.wait(), 1);
    setup.wait_for_all();
    assert_eq!(computer.left(), ["Places/Local/"]);
}

/// The program that plays the part of Brume ends with an error, as it does not know the option.
#[test]
fn a_trial_that_fails_is_said() {
    let computer = Computer::new();
    let setup = computer.start(&computer.download("0.4.0"), &["--language fr"]);
    computer.press(TRY);
    wait_until("the end of the trial", || {
        let buttons = computer.buttons();
        if buttons.contains(&"Close".into()) {
            computer.press("Close");
        } else if buttons.contains(&"Fermer".into()) {
            computer.press("Fermer");
        }
        buttons.contains(&"Continuer".into())
    });
    computer.picture("essai-rate");
    assert_eq!(computer.trials(), 0);
    computer.press("Continuer");
    computer.press("Installer");
    computer.wait_for("Ouvrir Brume");
    computer.press("Fermer");
    assert_eq!(setup.wait(), 0);
    assert!(fs::exists(computer.program().join("brume.exe")).unwrap());
}
