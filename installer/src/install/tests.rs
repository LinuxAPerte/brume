use std::process::{Child, Command, Stdio};

use super::*;
use crate::{
    package::File,
    platform::registry::{Registry, Value},
    test_folder::{Held, TestFolder, content_of, waiting_program},
};

const OLD_FILES: &[(&str, &[u8])] = &[
    (installed::PROGRAM, b"old program"),
    ("LICENSE", b"old licence"),
    ("licenses/fonts.txt", b"old fonts"),
    ("old/only.txt", b"gone in the new version"),
];
const NEW_FILES: &[(&str, &[u8])] = &[
    (installed::PROGRAM, b"new program"),
    ("LICENSE", b"new licence"),
    ("licenses/fonts.txt", b"new fonts"),
    ("licenses/new.txt", b"new"),
];

fn package(version: &'static str, files: &'static [(&str, &[u8])]) -> Package<'static> {
    Package {
        program: b"uninstaller",
        version,
        files: (files.iter())
            .map(|&(name, content)| File { name, content })
            .collect(),
    }
}

fn places(folder: &TestFolder) -> Places {
    let places = Places::under(folder.path());
    fs::create_dir_all(places.start_folder()).unwrap();
    places
}

fn install_old(places: &Places) {
    let package = package("0.1.0", OLD_FILES);
    run(places, &package, true, Duration::ZERO, |_| ()).unwrap();
}

fn update(places: &Places) -> Result<(), Failure> {
    let package = package("0.2.0", NEW_FILES);
    run(places, &package, false, Duration::ZERO, |_| ())
}

/// It can be neither read nor written.
fn missing_registry(folder: &TestFolder) -> Registry {
    Registry::File(folder.path().join("missing/registry.hiv"))
}

fn registered(places: &Places) -> Vec<(&'static str, Value)> {
    let names = entry::values(places, "", 0);
    let names: Vec<_> = names.iter().map(|(name, _)| *name).collect();
    places.registry.read(entry::KEY, &names).unwrap()
}

/// Names of the installed files, as on Windows, without what Linux has instead of the registry. Sorted.
fn names(places: &Places) -> Vec<String> {
    let mut names: Vec<_> = (content_of(&places.program).keys())
        .map(|path| match path.to_str().unwrap() {
            installed::PROGRAM => "brume.exe".into(),
            installed::UNINSTALLER => "uninstall.exe".into(),
            name => name.replace('\\', "/"),
        })
        .filter(|name| name != "installation.txt")
        .collect();
    names.sort();
    names
}

/// The files, the shortcuts and the entry in the registry.
type State = (
    std::collections::BTreeMap<PathBuf, Vec<u8>>,
    [Vec<u8>; 2],
    Vec<(&'static str, Value)>,
);

fn state(places: &Places) -> State {
    (
        content_of(&places.program),
        [&places.start_menu, &places.desktop].map(|path| fs::read(path).unwrap()),
        registered(places),
    )
}

#[test]
fn a_first_installation() {
    let folder = TestFolder::new();
    let places = places(&folder);
    run(
        &places,
        &package("0.2.0", NEW_FILES),
        false,
        Duration::ZERO,
        |_| (),
    )
    .unwrap();
    assert_eq!(
        names(&places),
        [
            "LICENSE",
            "brume.exe",
            "installed-files.txt",
            "licenses/fonts.txt",
            "licenses/new.txt",
            "uninstall.exe"
        ]
    );
    let uninstaller = places.program.join(installed::UNINSTALLER);
    assert_eq!(fs::read(&uninstaller).unwrap(), b"uninstaller");
    assert_eq!(
        shortcut::target(&places.start_menu).unwrap(),
        places.launcher()
    );
    assert!(!places.desktop.exists() && !places.lock.exists());
    assert!(!places.data.exists());
    check_entry(&places, &folder, &uninstaller);
}

#[cfg(target_os = "linux")]
fn check_entry(places: &Places, _folder: &TestFolder, uninstaller: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let version = Value::Text("0.2.0".into());
    assert_eq!(registered(places), [("DisplayVersion", version)]);
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    // This one only has a text here. The mask of the user can only take rights away.
    assert_eq!(mode(uninstaller) & 0o700, 0o600);
    assert_eq!(mode(&places.start_menu) & 0o700, 0o700);
}

#[cfg(windows)]
fn check_entry(places: &Places, folder: &TestFolder, uninstaller: &Path) {
    let root = folder.path().display();
    let uninstall = format!("\"{}\" \"--places\" \"{root}\"", uninstaller.display());
    let text = |text: String| Value::Text(text);
    assert_eq!(
        registered(places),
        [
            ("DisplayName", text("Brume".into())),
            ("DisplayVersion", text("0.2.0".into())),
            ("Publisher", text("Brume".into())),
            (
                "DisplayIcon",
                text(places.program_file().display().to_string())
            ),
            (
                "InstallLocation",
                text(places.program.display().to_string())
            ),
            ("UninstallString", text(uninstall.clone())),
            ("QuietUninstallString", text(format!("{uninstall} --quiet"))),
            ("EstimatedSize", Value::Number(1)),
            ("NoModify", Value::Number(1)),
            ("NoRepair", Value::Number(1)),
        ]
    );
}

#[test]
fn an_update_replaces_only_what_was_installed() {
    let folder = TestFolder::new();
    let places = places(&folder);
    install_old(&places);
    let note = places.program.join("licenses/note.txt");
    fs::write(&note, "from the user").unwrap();
    assert_eq!(entry::installed_version(&places).as_deref(), Some("0.1.0"));

    update(&places).unwrap();
    assert_eq!(entry::installed_version(&places).as_deref(), Some("0.2.0"));
    assert_eq!(fs::read(places.program_file()).unwrap(), b"new program");
    assert_eq!(fs::read(note).unwrap(), b"from the user");
    // The file that the new version no longer has is gone, with its folder.
    assert_eq!(
        names(&places),
        [
            "LICENSE",
            "brume.exe",
            "installed-files.txt",
            "licenses/fonts.txt",
            "licenses/new.txt",
            "licenses/note.txt",
            "uninstall.exe"
        ]
    );
    assert!(!places.program.join("old").exists());
    assert!(places.desktop.exists());
}

#[test]
fn a_failure_in_the_middle_of_an_update_changes_nothing() {
    let folder = TestFolder::new();
    let places = places(&folder);
    install_old(&places);
    let before = state(&places);
    for held in [
        "licenses/fonts.txt",
        "old/only.txt",
        #[cfg(windows)]
        "uninstall.exe",
    ] {
        let path = places.program.join(held);
        let file = Held::new(&path);
        match update(&places) {
            Err(Failure::Undone(fault)) => assert_eq!(fault.place, path.display().to_string()),
            other => panic!("{held}: {other:?}"),
        }
        drop(file);
        assert!(state(&places) == before, "{held}");
        assert!(!places.lock.exists());
    }
    update(&places).unwrap();
}

#[test]
fn a_failure_at_the_end_of_an_update_changes_nothing() {
    let folder = TestFolder::new();
    let mut places = places(&folder);
    install_old(&places);
    let before = state(&places);
    let registry = std::mem::replace(&mut places.registry, missing_registry(&folder));
    assert!(matches!(update(&places), Err(Failure::Undone(_))));
    places.registry = registry;
    assert!(state(&places) == before);
}

#[test]
fn a_failed_first_installation_leaves_nothing() {
    let folder = TestFolder::new();
    let mut places = places(&folder);
    places.registry = missing_registry(&folder);
    let result = run(
        &places,
        &package("0.2.0", NEW_FILES),
        true,
        Duration::ZERO,
        |_| (),
    );
    assert!(matches!(result, Err(Failure::Undone(_))));
    let left: Vec<_> = fs::read_dir(folder.path()).unwrap().flatten().collect();
    assert_eq!(left.len(), 1, "{left:?}");
    assert_eq!(fs::read_dir(places.start_folder()).unwrap().count(), 0);
}

#[cfg(target_os = "linux")]
#[test]
fn a_damaged_registry_does_not_stop_an_update() {
    let folder = TestFolder::new();
    let places = places(&folder);
    install_old(&places);
    let Registry::File(file) = &places.registry;
    fs::write(file, b"DisplayVersion=\xff\xfe\n").unwrap();
    update(&places).unwrap();
    assert_eq!(fs::read(places.program_file()).unwrap(), b"new program");
    assert_eq!(entry::installed_version(&places).unwrap(), "0.2.0");
}

#[cfg(target_os = "linux")]
#[test]
fn a_failure_puts_back_a_menu_entry_that_is_a_link() {
    let folder = TestFolder::new();
    let mut places = places(&folder);
    let kept = folder.path().join("kept.desktop");
    fs::write(&kept, "mine").unwrap();
    fs::create_dir_all(places.start_menu.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&kept, &places.start_menu).unwrap();
    places.registry = missing_registry(&folder);
    assert!(matches!(update(&places), Err(Failure::Undone(_))));
    assert_eq!(fs::read_link(&places.start_menu).unwrap(), kept);
    assert_eq!(fs::read_to_string(&kept).unwrap(), "mine");
}

#[test]
fn a_folder_of_the_user_is_never_replaced_by_a_file() {
    let folder = TestFolder::new();
    let places = places(&folder);
    let theirs = places.program.join("LICENSE");
    fs::create_dir_all(&theirs).unwrap();
    fs::write(theirs.join("note.txt"), "from the user").unwrap();
    assert!(matches!(update(&places), Err(Failure::Undone(_))));
    assert_eq!(names(&places), ["LICENSE/note.txt"]);
}

fn start(program: &Path) -> Child {
    Command::new(program)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap()
}

#[test]
fn brume_must_be_closed() {
    let folder = TestFolder::new();
    let places = places(&folder);
    install_old(&places);
    let program = places.program_file();
    fs::copy(waiting_program(), &program).unwrap();
    let before = state(&places);
    let mut brume = start(&program);
    assert!(matches!(update(&places), Err(Failure::ProgramInUse)));
    assert!(state(&places) == before);

    // It is given the time to close.
    std::thread::scope(|scope| {
        let updated = scope.spawn(|| {
            let package = package("0.2.0", NEW_FILES);
            run(&places, &package, false, Duration::from_secs(10), |_| ())
        });
        std::thread::sleep(Duration::from_millis(500));
        drop(brume.stdin.take());
        brume.wait().unwrap();
        updated.join().unwrap().unwrap();
    });
    assert_eq!(fs::read(program).unwrap(), b"new program");
    assert!(!places.program.join(OLD).exists());
}

#[test]
fn only_one_installer_works_at_a_time() {
    let folder = TestFolder::new();
    let places = places(&folder);
    let lock = waiting::lock(&places.lock, Duration::ZERO).unwrap();
    assert!(matches!(update(&places), Err(Failure::AlreadyAtWork)));
    assert!(!places.program.exists());
    drop(lock);
    update(&places).unwrap();
}

/// Only opens the registry of the user: nothing is written there.
#[cfg(windows)]
#[test]
fn the_registry_of_the_user_can_be_opened() {
    let values = Registry::CurrentUser.read(r"Control Panel\Desktop", &["WallPaper", "-"]);
    assert_eq!(values.unwrap().len(), 1);
}

/// A program and a script can be started, and nothing else.
#[cfg(target_os = "linux")]
#[test]
fn only_the_programs_can_be_started() {
    use std::os::unix::fs::PermissionsExt;
    let folder = TestFolder::new();
    for (name, content, mode) in [
        ("brume", &b"\x7fELF..."[..], 0o755),
        ("start.sh", b"#!/bin/sh\n", 0o755),
        ("LICENSE", b"text", 0o644),
    ] {
        let path = folder.path().join(name);
        write_new(&path, content).unwrap();
        let given = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        // The mask of the user can only take rights away.
        assert_eq!(given & 0o700, mode & 0o700, "{name}");
    }
}
