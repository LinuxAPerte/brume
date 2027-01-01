use super::*;
use crate::{
    package::{File, Package},
    platform::shortcut::Shortcut,
    test_folder::{Held, TestFolder, content_of, link_folder, use_data},
};

fn installed(folder: &TestFolder) -> Places {
    let places = Places::under(folder.path());
    fs::create_dir_all(places.data.join("engine/Default")).unwrap();
    fs::write(places.data.join("bookmarks.json"), "[]").unwrap();
    fs::write(places.data.join("engine/Default/Cookies"), "cookies").unwrap();
    let files = [
        (installed::PROGRAM, &b"program"[..]),
        ("licenses/a/fonts.txt", b"fonts"),
    ];
    let package = Package {
        program: b"uninstaller",
        version: "0.2.0",
        files: files.map(|(name, content)| File { name, content }).into(),
    };
    install::run(&places, &package, true, Duration::ZERO, |_| ()).unwrap();
    places
}

/// What stays next to the data. Windows had the folder of the programs before Brume.
fn left<'a>(names: &[&'a str]) -> Vec<&'a str> {
    let programs = if cfg!(windows) {
        &["Programs"][..]
    } else {
        &[]
    };
    [names, programs].concat()
}

/// Files of an installation. On Linux, one of them has what Windows keeps in its registry.
const FILES: usize = if cfg!(windows) { 4 } else { 5 };

fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = (fs::read_dir(folder).unwrap().flatten())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn everything_goes_but_the_data() {
    let folder = TestFolder::new();
    let places = installed(&folder);
    let data = content_of(&places.data);
    #[cfg(windows)]
    assert!(crate::links::is_declared(&places.registry));
    let report = run(&places, false, Duration::ZERO).unwrap();
    assert!(matches!(report.data, Data::Kept) && !report.has_other_files);
    assert_eq!(content_of(&places.data), data);
    assert_eq!(
        names_in(&places.program),
        [installed::LIST, installed::UNINSTALLER]
    );
    assert!(!places.start_menu.exists() && !places.desktop.exists());
    let values = places.registry.read(entry::KEY, &["DisplayVersion"]);
    assert!(values.unwrap().is_empty());
    #[cfg(windows)]
    assert!(!crate::links::is_declared(&places.registry));

    finish(&places).unwrap();
    assert!(!places.program.exists());
    assert_eq!(names_in(places.start_folder()), left(&["Brume"]));
}

#[test]
fn the_data_goes_when_the_user_asks_but_not_what_a_link_leads_to() {
    let folder = TestFolder::new();
    let places = installed(&folder);
    let photos = folder.path().join("Photos");
    fs::create_dir_all(photos.join("2026")).unwrap();
    fs::write(photos.join("2026/a.jpg"), "photo").unwrap();
    link_folder(&places.data.join("engine/Default/Link"), &photos);
    fs::write(photos.join("read-only.txt"), "text").unwrap();

    let report = run(&places, true, Duration::ZERO).unwrap();
    assert!(matches!(report.data, Data::Deleted));
    // On Linux, the folder of the program is next to the one of the data.
    finish(&places).unwrap();
    assert_eq!(names_in(places.start_folder()), left(&[]));
    assert_eq!(content_of(&photos).len(), 2);
}

#[test]
fn data_moved_elsewhere_by_the_user_is_not_deleted() {
    let folder = TestFolder::new();
    let places = installed(&folder);
    let moved = folder.path().join("Moved");
    fs::rename(&places.data, &moved).unwrap();
    link_folder(&places.data, &moved);
    let report = run(&places, true, Duration::ZERO).unwrap();
    match report.data {
        Data::LinkedTo(target) => assert_eq!(target, moved),
        other => panic!("{other:?}"),
    }
    assert!(!places.data.is_symlink());
    assert_eq!(content_of(&moved).len(), 2);
}

#[test]
fn nothing_changes_while_the_data_is_in_use() {
    let folder = TestFolder::new();
    let places = installed(&folder);
    let brume = use_data(&places.data);
    let before = content_of(folder.path());
    assert!(matches!(
        run(&places, true, Duration::from_millis(100)),
        Err(Failure::DataInUse)
    ));
    assert!(content_of(folder.path()) == before);
    drop(brume);
    run(&places, true, Duration::ZERO).unwrap();
}

#[test]
fn data_is_put_back_when_the_program_cannot_be_removed() {
    let folder = TestFolder::new();
    let places = installed(&folder);
    let path = places.program.join("licenses/a/fonts.txt");
    let held = Held::new(&path);
    match run(&places, true, Duration::ZERO) {
        Err(Failure::Unfinished(fault)) => assert_eq!(fault.place, path.display().to_string()),
        other => panic!("{other:?}"),
    }
    assert_eq!(content_of(&places.data).len(), 2);
    drop(held);
    // It can be started again from where it stopped.
    let report = run(&places, true, Duration::ZERO).unwrap();
    assert!(matches!(report.data, Data::Deleted));
}

#[test]
fn data_that_cannot_be_put_back_is_found_by_its_new_name() {
    let folder = TestFolder::new();
    let places = installed(&folder);
    let aside = data::set_aside(&places.data, Duration::ZERO)
        .unwrap()
        .unwrap();
    // Another Brume started meanwhile, and made its own data.
    fs::create_dir(&places.data).unwrap();
    fs::write(places.data.join("settings.json"), "{}").unwrap();
    let fault = aside.put_back(&places.data).unwrap_err();
    assert_eq!(content_of(Path::new(&fault.place)).len(), 2);
    assert_eq!(content_of(&places.data).len(), 1);
}

#[test]
fn files_and_shortcuts_of_the_user_stay() {
    let folder = TestFolder::new();
    let places = installed(&folder);
    let portable = folder.path().join("Portable").join(installed::LAUNCHER);
    let theirs = Shortcut {
        target: &portable,
        arguments: &[],
        folder: folder.path(),
    };
    shortcut::create(&places.desktop, &theirs).unwrap();
    let note = places.program.join("licenses/note.txt");
    fs::write(&note, "from the user").unwrap();

    let report = run(&places, false, Duration::ZERO).unwrap();
    assert!(report.has_other_files);
    assert!(places.desktop.exists() && !places.start_menu.exists());
    finish(&places).unwrap();
    assert_eq!(content_of(&places.program).len(), 1);
    assert_eq!(fs::read(note).unwrap(), b"from the user");
}

#[test]
fn a_changed_list_does_not_lead_out_of_the_folder() {
    let folder = TestFolder::new();
    let places = installed(&folder);
    let program = installed::PROGRAM;
    let list = format!("../Brume/bookmarks.json\n../../Brume/bookmarks.json\n{program}\n");
    fs::write(places.program.join(installed::LIST), list).unwrap();
    let report = run(&places, false, Duration::ZERO).unwrap();
    assert!(report.has_other_files);
    assert_eq!(content_of(&places.data).len(), 2);
    assert!(!places.program_file().exists());
}

/// The update replaced an uninstaller that was waiting for an answer, and which then does the work.
#[cfg(windows)]
#[test]
fn an_uninstaller_replaced_while_it_was_open_goes_too() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = TestFolder::new();
    let places = installed(&folder);
    let own_file = places.program.join(".old/uninstall.exe");
    fs::create_dir(own_file.parent().unwrap()).unwrap();
    let running = fs::File::options()
        .write(true)
        .create(true)
        .truncate(true)
        .share_mode(0)
        .open(own_file)
        .unwrap();
    let report = run(&places, false, Duration::ZERO).unwrap();
    assert!(!report.has_other_files);
    drop(running);
    finish(&places).unwrap();
    assert!(!places.program.exists());
}

#[test]
fn a_new_installation_is_not_damaged_by_the_end_of_the_last_one() {
    let folder = TestFolder::new();
    let places = installed(&folder);
    finish(&places).unwrap();
    assert_eq!(content_of(&places.program).len(), FILES);
    let lock = waiting::lock(&places.lock, Duration::ZERO).unwrap();
    fs::remove_file(places.program_file()).unwrap();
    finish(&places).unwrap();
    assert_eq!(content_of(&places.program).len(), FILES - 1);
    drop(lock);
}
