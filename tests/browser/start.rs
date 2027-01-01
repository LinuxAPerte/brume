//! What the start needs: files that can be read, and a data folder that no other browser uses.

use std::{
    fs::{self, File},
    os::windows::fs::OpenOptionsExt,
    path::Path,
    time::Duration,
};

use serde_json::{Value, json};

use crate::harness::{
    process::{Desktop, EXE, Process},
    profile::Profile,
    wait_until,
    window::Window,
};

const BOOKMARKS: &str = r#"{"items":[{"id":1,"title":"Kept","url":"https://kept.test/"}]}"#;

/// Opens a file as a program that shares it with nobody.
fn lock(path: &Path) -> File {
    let mut options = File::options();
    options.read(true).share_mode(0).open(path).unwrap()
}

fn names(folder: &Path) -> Vec<String> {
    let entries = fs::read_dir(folder).unwrap();
    let mut names: Vec<_> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// The message names the file, and nothing changed in the folder: the engine did not start.
#[track_caller]
fn is_refused(profile: &Profile, file: &Path, reason: [&str; 2]) {
    let before = names(&profile.data());
    let message = profile.refused_start();
    // In the language of Windows, as the one of the settings is unknown.
    let is_explained = reason.iter().any(|reason| message.contains(reason));
    assert!(is_explained, "{message}");
    assert!(message.contains(file.to_str().unwrap()), "{message}");
    assert_eq!(names(&profile.data()), before);
}

#[test]
fn unknown_settings_are_not_replaced_by_the_default_ones() {
    let profile = Profile::new("", json!({ "mullvad": true }));
    let path = profile.data().join("settings.json");
    let settings = fs::read_to_string(&path).unwrap();
    let truncated = &settings[..settings.len() - 1];
    let unknown_value = settings.replace("english", "klingon");
    for damaged in ["", truncated, &unknown_value] {
        fs::write(&path, damaged).unwrap();
        is_refused(&profile, &path, ["privacy choices", "vie privée"]);
        assert_eq!(fs::read_to_string(&path).unwrap(), damaged);
    }
    fs::write(&path, format!("\u{feff}{settings}")).unwrap();
    let lock = lock(&path);
    is_refused(&profile, &path, ["privacy choices", "vie privée"]);
    drop(lock);
    let browser = profile.start();
    assert_eq!(browser.get("S.settings.mullvad"), true);
    browser.close();
}

#[test]
fn bookmarks_that_cannot_be_read_are_not_replaced() {
    let profile = Profile::new("", json!({}));
    let path = profile.data().join("bookmarks.json");
    fs::write(&path, BOOKMARKS).unwrap();
    let lock = lock(&path);
    is_refused(&profile, &path, ["the bookmarks", "les favoris"]);
    drop(lock);
    assert_eq!(fs::read_to_string(&path).unwrap(), BOOKMARKS);
}

#[test]
fn a_change_that_cannot_be_written_is_said_and_tried_again() {
    let profile = Profile::new("", json!({}));
    let stored = |name: &str| -> Value {
        let text = fs::read(profile.data().join(name)).unwrap();
        serde_json::from_slice(&text).unwrap()
    };
    fs::write(profile.data().join("bookmarks.json"), BOOKMARKS).unwrap();
    let mut browser = profile.start();
    let bookmarks = lock(&profile.data().join("bookmarks.json"));
    let bookmark = json!({ "title": "New", "url": "https://new.test/", "folder": "" });
    browser.send("add-bookmark", bookmark);
    browser.wait_for_message("save-failed", "This could not be saved");

    // This change stops the interface that would have shown the message.
    let settings = lock(&profile.data().join("settings.json"));
    browser.post("set", json!({ "change": { "mullvad": true } }));
    browser.wait_for_new_engine();
    browser.wait_for_message("save-failed", "This could not be saved");
    drop((bookmarks, settings));
    browser.close();
    assert_eq!(stored("settings.json")["mullvad"], true);
    assert_eq!(stored("bookmarks.json")["items"][1]["title"], "New");
    let names = names(&profile.data());
    assert_eq!(names, ["blocker", "bookmarks.json", "settings.json"]);
}

#[test]
fn a_folder_has_one_browser_however_its_path_is_written() {
    let profile = Profile::new("", json!({}));
    let browser = profile.start();
    let data = profile.data().to_str().unwrap().to_owned();
    for (count, path) in [format!("{data}/"), data.to_uppercase()].iter().enumerate() {
        assert_eq!(browser.start_again_in(path, None), Some(0), "{path}");
        browser.until(&format!("S.tabs.list.length === {}", count + 2));
    }
    browser.close();
}

#[test]
fn a_path_too_long_for_the_engine_is_refused() {
    let profile = Profile::new("", json!({}));
    // Longer than the limit, wherever the folder of the build is.
    let data = profile.data().join("long".repeat(50));
    let message = profile.refused_start_in(&data);
    assert!(message.contains(data.to_str().unwrap()), "{message}");
    assert!(!data.exists());
}

#[test]
fn a_damaged_list_of_bookmarks_is_kept_and_reported() {
    let profile = Profile::new("", json!({ "language": "english" }));
    fs::write(profile.data().join("bookmarks.json"), "{ damaged").unwrap();
    let browser = profile.start();
    if browser.is_native() {
        wait_until("the message", || {
            let messages = browser.names_of("Notice");
            messages
                .iter()
                .any(|message| message.contains("was damaged"))
        });
    } else {
        browser.until("document.querySelector('.toast')?.textContent.includes('was damaged')");
    }
    browser.close();
    let kept = fs::read_to_string(profile.data().join("bookmarks.bad")).unwrap();
    assert_eq!(kept, "{ damaged");
}

/// A site can leave files in the folder of the downloads, where a program may also be started.
#[test]
fn a_library_next_to_the_program_is_not_loaded() {
    let profile = Profile::new("", json!({}));
    let folder = profile.output().with_file_name("program");
    fs::create_dir(&folder).unwrap();
    let program = folder.join("brume.exe");
    fs::copy(&*EXE, &program).unwrap();
    // Windows refuses to start a program with a library that it cannot read.
    for library in ["bcrypt", "crypt32", "dwmapi", "uxtheme", "wintrust"] {
        fs::write(folder.join(format!("{library}.dll")), "not a library").unwrap();
    }
    let desktop = Desktop::new();
    let command = format!(
        "\"{}\" --data-dir \"{}\" --browsers-dir \"{}\"",
        program.display(),
        profile.data().display(),
        folder.join("none").display()
    );
    let process = Process::run(&desktop, &command, &profile.output());
    Window::of_the_browser(&desktop).close();
    assert_eq!(process.wait(Duration::from_secs(20)), Some(0));
}
