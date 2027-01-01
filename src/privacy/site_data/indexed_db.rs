//! IndexedDB: one LevelDB folder per origin, with an optional folder for large values.
//!
//! Data partitioned under another site is stored elsewhere (`WebStorage`) and is not kept.

use std::fs;
use std::io;
use std::path::Path;

use super::allowed::AllowedSites;
use super::remove;

const DATABASE: &str = ".indexeddb.leveldb";
const BLOBS: &str = ".indexeddb.blob";

/// Returns the number of origins kept, or `None` if the data is unreadable.
pub fn copy(
    from_profile: &Path,
    to_profile: &Path,
    allowed: &AllowedSites,
) -> io::Result<Option<usize>> {
    let from = from_profile.join("IndexedDB");
    let to = to_profile.join("IndexedDB");
    let Ok(origins) = allowed_origins(&from, allowed) else {
        return Ok(None);
    };
    for origin in &origins {
        for kind in [DATABASE, BLOBS] {
            let name = format!("{origin}{kind}");
            let source = from.join(&name);
            if source.is_dir()
                && !source.is_symlink()
                && link_folder(&source, &to.join(&name)).is_err()
            {
                remove(&to)?;
                return Ok(None);
            }
        }
    }
    Ok(Some(origins.len()))
}

fn allowed_origins(dir: &Path, allowed: &AllowedSites) -> io::Result<Vec<String>> {
    let mut origins = Vec::new();
    if !dir.try_exists()? {
        return Ok(origins);
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        if let Some(name) = entry.file_name().to_str()
            && let Some(origin) = name.strip_suffix(DATABASE)
            && allowed.has_folder_origin(origin)
        {
            origins.push(origin.to_owned());
        }
    }
    Ok(origins)
}

/// Hard links avoid copying large databases at every start and exit. They need NTFS.
pub(super) fn link_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type()?;
        if kind.is_dir() {
            link_folder(&source, &target)?;
        } else if kind.is_file() && fs::hard_link(&source, &target).is_err() {
            fs::copy(&source, &target)?;
        }
    }
    Ok(())
}
