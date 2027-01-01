//! Erases the engine folder once the engine has exited, except for the data of the allowed sites.
//!
//! What is kept is written to a new folder instead of being filtered in place, so data that is not
//! recognised is never kept.

mod allowed;
mod cookies;
mod extensions;
mod indexed_db;
mod leveldb;
mod local_storage;
#[cfg(test)]
mod tests;

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use allowed::AllowedSites;
pub use allowed::EVERY_SITE;
#[cfg(windows)]
pub use extensions::is_id as is_extension;

use crate::storage::files::retry;

/// Windows can keep files locked for a moment after the engine has exited.
const LOCK_PATIENCE: Duration = Duration::from_secs(5);
/// End of the names of the folders that only wait to be deleted. A number follows.
const GONE: &str = ".gone-";

/// What was kept by [`prune`].
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub kept_cookies: usize,
    pub kept_storage_keys: usize,
    /// Origins whose IndexedDB data was kept.
    pub kept_databases: usize,
    /// The kinds of data that could not be read and were deleted. Damaged records inside a readable
    /// local storage are skipped without being reported: their keys are lost, or get back an older
    /// value.
    pub dropped: Vec<String>,
}

/// Rebuilds `engine_dir` (the WebView2 user data folder) so that it only holds the data of
/// `allowed_sites`, as returned by `site::site_of_host`. The engine must have exited.
///
/// `extensions` are the identifiers of those that keep their own settings.
///
/// `profile` is the name given to the engine, or `Default` if none was given. All other profiles are
/// erased. When nothing is kept the folder does not exist any more: the engine creates it again.
///
/// The previous content is gone when this returns `Ok`. After an error, call it again before starting
/// the engine: the data of the allowed sites can be waiting next to the folder.
pub fn prune(
    engine_dir: &Path,
    allowed_sites: &[String],
    extensions: &[String],
    profile: &str,
) -> io::Result<Report> {
    let report = set_aside(engine_dir, allowed_sites, extensions, profile);
    // What an earlier call left goes away in any case.
    erase_gone(engine_dir).and(report)
}

/// The same as [`prune`], but the previous content is only moved out of the reach of the engine, which can
/// start: [`erase_gone`] deletes it. Whenever this program stops in between, the next call of `prune`, or of
/// both, finds what is left by its name.
pub fn set_aside(
    engine_dir: &Path,
    allowed_sites: &[String],
    extensions: &[String],
    profile: &str,
) -> io::Result<Report> {
    // The next call must be able to finish the work from any point:
    // 1. engine -> old. Windows refuses it while a file inside is open, so after this step the data
    //    is complete, and a read error means that it is unreadable, not that it is still in use.
    // 2. The allowed data is copied from old to new. As long as the engine folder is missing, old is
    //    the reference and new is incomplete.
    // 3. new -> engine. Once the engine folder exists, old and new are leftovers.
    // 4. old gets a name that says that nothing in it is needed.
    if engine_dir.is_symlink() {
        return Err(io::Error::other("the engine folder is a link"));
    }
    let new = sibling(engine_dir, ".new");
    let old = sibling(engine_dir, ".old");
    discard(&new, engine_dir)?;
    if engine_dir.try_exists()? {
        discard(&old, engine_dir)?;
        retry(LOCK_PATIENCE, || fs::rename(engine_dir, &old))?;
    }
    let mut report = Report::default();
    if !(allowed_sites.is_empty() && extensions.is_empty()) && old.try_exists()? {
        match rebuild(
            &old,
            &new,
            engine_dir,
            &AllowedSites(allowed_sites),
            extensions,
            profile,
        ) {
            Ok(rebuilt) => report = rebuilt,
            Err(error) => {
                // Best effort: if this fails too, the next call starts from old.
                let _ = fs::rename(&old, engine_dir);
                return Err(error);
            }
        }
    }
    discard(&old, engine_dir)?;
    Ok(report)
}

/// Deletes what [`set_aside`] left. Two calls at the same time wait for each other: once this returns `Ok`,
/// nothing is left.
pub fn erase_gone(engine_dir: &Path) -> io::Result<()> {
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let start = sibling(engine_dir, GONE);
    let start = start.file_name().unwrap_or_default().as_encoded_bytes();
    let folder = engine_dir.parent().unwrap_or(engine_dir);
    let mut result = Ok(());
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_name().as_encoded_bytes().starts_with(start) {
            // The other ones are deleted even if this one cannot be.
            result = result.and(remove(&entry.path()));
        }
    }
    result
}

/// Gives a folder that nobody needs a name for [`erase_gone`].
fn discard(dir: &Path, engine_dir: &Path) -> io::Result<()> {
    if !dir.try_exists()? && !dir.is_symlink() {
        return Ok(());
    }
    let free = (0..)
        .map(|number| sibling(engine_dir, &format!("{GONE}{number}")))
        .find(|gone| fs::symlink_metadata(gone).is_err());
    match free.map(|gone| fs::rename(dir, gone)) {
        Some(Ok(())) => Ok(()),
        // A file inside is still open.
        _ => remove(dir),
    }
}

/// Fills `new` with the allowed data of `old`, then moves it to `engine_dir`.
fn rebuild(
    old: &Path,
    new: &Path,
    engine_dir: &Path,
    allowed: &AllowedSites,
    extensions: &[String],
    profile: &str,
) -> io::Result<Report> {
    let (from, to) = (old.join("EBWebView"), new.join("EBWebView"));
    let folder = profile_folder(profile);
    let (from_profile, to_profile) = (from.join(&folder), to.join(&folder));

    let mut dropped = Vec::new();
    let mut count = |kind: &str, kept: Option<usize>| {
        kept.unwrap_or_else(|| {
            dropped.push(kind.to_owned());
            0
        })
    };
    let kept_cookies = count("cookies", cookies::copy(&from, &to, &folder, allowed)?);
    let kept_storage_keys = count(
        "local storage",
        local_storage::copy(&from_profile, &to_profile, allowed)?,
    );
    let kept_databases = count(
        "IndexedDB",
        indexed_db::copy(&from_profile, &to_profile, allowed)?,
    );
    extensions::copy(&from_profile, &to_profile, extensions)?;
    // Nothing is written when there is nothing to keep.
    if new.try_exists()? {
        retry(LOCK_PATIENCE, || fs::rename(new, engine_dir))?;
    }
    Ok(Report {
        kept_cookies,
        kept_storage_keys,
        kept_databases,
        dropped,
    })
}

fn profile_folder(profile: &str) -> String {
    match profile {
        "Default" => profile.to_owned(),
        _ => format!("WV2Profile_{profile}"),
    }
}

fn sibling(dir: &Path, suffix: &str) -> PathBuf {
    let mut name = dir.file_name().unwrap_or_default().to_owned();
    name.push(suffix);
    dir.with_file_name(name)
}

/// Links inside `dir` are deleted, not followed.
fn remove(dir: &Path) -> io::Result<()> {
    retry(LOCK_PATIENCE, || match fs::remove_dir_all(dir) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    })
}

/// Writes a file that survives a power cut following the rename of its folder.
fn write_synced(path: &Path, content: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(content)?;
    file.sync_all()
}
