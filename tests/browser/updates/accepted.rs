//! A version that the program accepts, from the search to the installation. The program was put by the real installer in a
//! folder of the test, and is replaced there.

use std::{env, fs, process::Command, sync::OnceLock};

use serde_json::json;

use super::*;
use crate::harness::process::EXE;

#[path = "../../../installer/tests/setup/writer.rs"]
mod writer;

/// The button of the card that does something.
const STRONG: &str = ".update-card [data-gives]";

/// The bytes that `writer` puts at the end of an installer.
fn sha256(content: &[u8]) -> std::io::Result<Vec<u8>> {
    let text = super::sha256(content)?;
    let byte = |index| u8::from_str_radix(&text[index..index + 2], 16).unwrap();
    Ok((0..text.len()).step_by(2).map(byte).collect())
}

/// What tells the new program from the former one: the same, with these bytes at its end.
const NEW: &[u8] = b"the next version";

/// The installer without its files, built from this folder.
fn empty_setup() -> &'static [u8] {
    static SETUP: OnceLock<Vec<u8>> = OnceLock::new();
    SETUP.get_or_init(|| {
        let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".into());
        let build = ["build", "--locked", "--quiet", "--package", "brume-setup"];
        let status = Command::new(cargo).args(build).status().unwrap();
        assert!(status.success());
        fs::read(std::path::Path::new(&*EXE).with_file_name("brume-setup.exe")).unwrap()
    })
}

fn setup(version: &str, program: &[u8]) -> Vec<u8> {
    let files: [(&str, &[u8]); 2] = [("brume.exe", program), ("LICENSE", b"text")];
    writer::installer(empty_setup(), version, &files)
}

/// The installer of the next version.
fn next_setup() -> &'static [u8] {
    static SETUP: OnceLock<Vec<u8>> = OnceLock::new();
    SETUP.get_or_init(|| setup(VERSION, &[&fs::read(&*EXE).unwrap(), NEW].concat()))
}

/// Installs the program of this folder where the profile then starts it.
fn install(profile: &Profile) {
    let setup_file = profile.places().with_file_name("setup.exe");
    fs::write(&setup_file, setup("0.0.1", &fs::read(&*EXE).unwrap())).unwrap();
    let mut setup = Command::new(setup_file);
    let status = setup
        .arg("--quiet")
        .arg("--places")
        .arg(profile.places())
        .status();
    assert!(status.unwrap().success());
    assert!(!is_replaced(profile));
}

fn is_replaced(profile: &Profile) -> bool {
    let program = fs::read(profile.installed()).unwrap();
    let former = fs::read(&*EXE).unwrap();
    assert!(program.starts_with(&former));
    match &program[former.len()..] {
        b"" => false,
        NEW => true,
        _ => panic!("a program that nobody signed is installed"),
    }
}

fn downloaded(profile: &Profile) -> std::path::PathBuf {
    profile.data().join("updates")
}

/// The former program works as before, and can be asked again.
fn assert_nothing_changed(profile: &Profile, browser: &Browser) {
    assert!(!is_replaced(profile));
    assert_eq!(browser.get("S.update.phase"), "found");
    assert!(!downloaded(profile).exists());
}

/// A version that waits for a click, in an installed browser.
fn found<'a>(github: &GitHub, profile: &'a Profile) -> Browser<'a> {
    install(profile);
    let browser = github.start(profile);
    browser.until("S.update.phase === 'found'");
    assert_eq!(browser.get("S.update.canInstall"), true);
    assert!(github.asked().iter().all(|path| !path.contains("setup")));
    browser
}

#[test]
fn a_new_version_is_announced_and_can_wait() {
    let github = GitHub::with(Published::new(b"MZ"));
    let profile = github.profile();
    let browser = github.start(&profile);
    browser.until("document.querySelector('.update-card')");
    let lines = "[...document.querySelectorAll('.update-card li')].map((line) => line.textContent)";
    assert_eq!(browser.get(lines), json!(["One", "Two", "Three"]));
    assert_eq!(
        browser.get("document.querySelector('.update-card strong').textContent.includes('9.0.0')"),
        true
    );

    // Never above a film.
    browser.run("fullscreen");
    browser.until("S.window.fullscreen && !document.querySelector('.update-card')");
    browser.run("fullscreen");
    browser.until("!S.window.fullscreen && document.querySelector('.update-card')");

    // This program was not installed: it only shows the page of the version.
    assert_eq!(browser.get("S.update.canInstall"), false);
    browser.interface().allow(STRONG);
    let page = "https://github.com/LinuxAPerte/brume/releases/tag/v9.0.0";
    browser.until(&format!("S.page.url === '{page}'"));
    assert!(!downloaded(&profile).exists());
    browser
        .interface()
        .click(".update-actions .button:first-child");
    browser.until("!document.querySelector('.update-card')");
    let dot = "Boolean(document.querySelector('#menu-button[data-news]'))";
    assert_eq!(browser.get(dot), true);
    browser.close();
}

#[test]
fn a_new_version_is_installed_and_opened_again() {
    let github = GitHub::with(Published::new(next_setup()));
    let profile = github.profile();
    let mut browser = found(&github, &profile);
    browser.interface().allow(STRONG);
    browser.until("S.update.phase === 'ready'");
    assert!(!is_replaced(&profile));
    assert!(
        browser.get("document.querySelector('.update-card').textContent.includes('tabs')") == true
    );

    browser.interface().allow(STRONG);
    browser.wait_for_new_engine();
    assert!(is_replaced(&profile));
    // What was downloaded is erased, with the copy that did the work.
    wait_until("nothing is left of the installation", || {
        !downloaded(&profile).exists()
    });
    browser.close();
}

#[test]
fn a_new_version_is_installed_when_the_window_is_closed() {
    let github = GitHub::with(Published::new(next_setup()));
    let profile = github.profile();
    let browser = found(&github, &profile);
    browser.send("install-update", json!({}));
    browser.until("S.update.phase === 'ready'");
    // Waits for the end of every process: Brume does not open again.
    browser.close();
    assert!(is_replaced(&profile));
}

#[test]
fn a_file_changed_before_the_installation_is_refused() {
    let github = GitHub::with(Published::new(next_setup()));
    let profile = github.profile();
    let mut browser = found(&github, &profile);
    browser.send("install-update", json!({}));
    browser.until("S.update.phase === 'ready'");
    // Another installer that works, which nobody signed.
    let other = setup(
        VERSION,
        &[&fs::read(&*EXE).unwrap(), &b"another"[..]].concat(),
    );
    fs::write(downloaded(&profile).join(SETUP), other).unwrap();

    browser.post("restart-to-update", json!({}));
    browser.wait_for_new_engine();
    assert!(!is_replaced(&profile));
    browser.close();
}

/// Clicks, and expects this refusal.
fn assert_refused(given: Answer, trouble: &str) {
    let github = GitHub::with(Published {
        given,
        ..Published::new(next_setup())
    });
    let profile = github.profile();
    let browser = found(&github, &profile);
    browser.send("install-update", json!({}));
    browser.until(&format!("S.update.trouble === '{trouble}'"));
    assert_nothing_changed(&profile, &browser);
    assert_eq!(
        browser.get("Boolean(document.querySelector('.update-trouble'))"),
        true
    );
    browser.close();
    assert!(!is_replaced(&profile));
}

#[test]
fn an_installer_with_one_changed_byte_is_refused() {
    let mut changed = next_setup().to_vec();
    let middle = changed.len() / 2;
    changed[middle] ^= 1;
    assert_refused(Answer::Bytes(changed.leak()), "content");
}

#[test]
fn an_installer_that_is_cut_is_refused() {
    let half = Answer::Half {
        content: next_setup(),
        stays_open: false,
    };
    assert_refused(half, "offline");
}

#[test]
fn an_installer_that_is_shorter_is_refused() {
    let content = next_setup();
    assert_refused(Answer::Bytes(&content[..content.len() - 1]), "content");
}

#[test]
fn a_version_with_a_false_signature_is_refused() {
    let github = GitHub::with(Published {
        changes_the_manifest: true,
        ..Published::new(b"MZ")
    });
    let profile = github.profile();
    let browser = github.start(&profile);
    browser.until("S.update.trouble === 'signature'");
    assert_eq!(browser.get(SHOWN), json!([false, null, null]));
    browser.close();
}

#[test]
fn an_older_version_under_a_newer_name_is_refused() {
    let github = GitHub::with(Published {
        signed: "0.0.1",
        ..Published::new(b"MZ")
    });
    let profile = github.profile();
    let browser = github.start(&profile);
    browser.until("S.update.trouble === 'older'");
    assert_eq!(browser.get(SHOWN), json!([false, null, null]));
    browser.close();
}

#[test]
fn an_older_version_is_not_read() {
    let github = GitHub::with(Published {
        listed: "0.0.1",
        ..Published::new(b"MZ")
    });
    let profile = github.profile();
    let browser = github.start(&profile);
    browser.until(IS_IDLE);
    assert_eq!(browser.get("S.update.trouble"), json!(null));
    assert_eq!(github.asked(), [LIST]);
    browser.close();
}

#[test]
fn a_sudden_stop_during_the_download_leaves_nothing() {
    let github = GitHub::with(Published {
        given: Answer::Half {
            content: next_setup(),
            stays_open: true,
        },
        ..Published::new(next_setup())
    });
    let profile = github.profile();
    let browser = found(&github, &profile);
    browser.send("install-update", json!({}));
    browser.until("S.update.progress >= 40");
    assert!(downloaded(&profile).join(SETUP).exists());
    browser.kill();

    let browser = start(&profile);
    assert!(!downloaded(&profile).exists());
    assert!(!is_replaced(&profile));
    browser.send("check-updates", json!({}));
    browser.until("S.update.phase === 'found'");
    browser.close();
}
