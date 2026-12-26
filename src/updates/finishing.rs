//! The replacement of Brume, once it is closed. The installer cannot replace a program that runs, and never starts it
//! again: a copy of Brume, which nobody needs afterwards, runs the installer and then opens Brume.

use std::{
    env, fs, io,
    os::windows::fs::OpenOptionsExt,
    path::Path,
    process::{Command, ExitStatus},
};

use super::{KEY, MANIFEST, SIGNATURE, manifest, receiving::is_signed};
use crate::platform::shell;

/// Followed by the program to replace, then by the addresses to open with it. What comes before is for the new one.
const OPTION: &str = "--finish-update";
const COPY: &str = "finish-update.exe";
/// The place of the program among the data of the programs of the user: see `installer/src/places.rs`.
const PROGRAM: &str = r"Programs\Brume\brume.exe";
/// What the installer writes instead of the registry of Windows when it is given a folder.
const TEST_REGISTRY: &str = "registry.hiv";
/// The other programs can read the file, and neither change it nor take its place.
const FILE_SHARE_READ: u32 = 1;

/// The options that make the installer replace this program. Nothing for a program that it did not put there: it
/// would install another one.
fn places(program: &Path) -> Option<Vec<&Path>> {
    let is_here = |place: &Path| {
        let same = [program, place].map(|path| fs::canonicalize(path).ok());
        same[0].is_some() && same[0] == same[1]
    };
    if shell::local_data_folder().is_some_and(|local| is_here(&local.join(PROGRAM))) {
        // A test never replaces the program of the user.
        return (!cfg!(feature = "update-tests")).then(Vec::new);
    }
    let root = program.ancestors().nth(4)?;
    let is_test = is_here(&root.join("Local").join(PROGRAM)) && root.join(TEST_REGISTRY).is_file();
    is_test.then(|| vec!["--places".as_ref(), root])
}

pub fn can_replace_this_program() -> bool {
    env::current_exe().is_ok_and(|program| places(&program).is_some())
}

/// Leaves the end of the work to the copy. Must be the last thing that Brume does.
pub fn hand_over(
    folder: &Path,
    options: impl Iterator<Item = String>,
    addresses: &[String],
) -> io::Result<()> {
    let program = env::current_exe()?;
    let copy = folder.join(COPY);
    fs::copy(&program, &copy)?;
    Command::new(copy)
        .args(options)
        .arg(OPTION)
        .arg(program)
        .args(addresses)
        .spawn()?;
    Ok(())
}

/// Does the work of the copy, and tells whether this program is one.
pub fn finish() -> bool {
    let arguments: Vec<_> = env::args().skip(1).collect();
    let Some(at) = arguments.iter().position(|argument| argument == OPTION) else {
        return false;
    };
    let (options, [_, program, addresses @ ..]) = arguments.split_at(at) else {
        return true;
    };
    // Whatever happens to the new version, the user finds a Brume that works.
    if let Ok(copy) = env::current_exe() {
        let _ = copy
            .parent()
            .map(|folder| install(folder, program.as_ref()));
    }
    for address in addresses {
        let address = Some(address).filter(|address| !address.is_empty());
        let _ = Command::new(program).args(options).args(address).spawn();
    }
    true
}

/// Checks everything again: what was downloaded has waited in a folder that every program of the user can write in.
fn install(folder: &Path, program: &Path) -> Option<ExitStatus> {
    let places = places(program)?;
    let read = |name| fs::read_to_string(folder.join(name)).ok();
    let manifest = manifest::read(&read(MANIFEST)?, &read(SIGNATURE)?, KEY)?;
    if manifest.version <= super::current() {
        return None;
    }
    let signed = manifest.setup()?;
    let setup = folder.join(&signed.name);
    // Held until the installer has ended.
    let file = fs::File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(&setup)
        .ok()?;
    if !is_signed(&file, signed).ok()? {
        return None;
    }
    Command::new(&setup)
        .arg("--quiet")
        .args(places)
        .status()
        .ok()
}

/// Erases what a former start downloaded.
pub fn erase(folder: &Path) {
    if fs::remove_dir_all(folder).is_ok() || !folder.exists() {
        return;
    }
    // The copy that has just opened this program is about to end.
    let (copy, folder) = (folder.join(COPY), folder.to_owned());
    std::thread::spawn(move || {
        let patience = std::time::Duration::from_secs(5);
        let _ = crate::storage::files::retry(patience, || fs::remove_file(&copy));
        let _ = fs::remove_dir(&folder);
    });
}
