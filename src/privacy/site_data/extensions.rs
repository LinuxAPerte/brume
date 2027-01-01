//! What the extensions chosen by the user keep for themselves: one folder per extension and per kind of storage.
//! Nothing of a site is there, except what the extension wrote itself.

use std::io;
use std::path::Path;

use super::indexed_db::link_folder;

pub fn copy(from_profile: &Path, to_profile: &Path, extensions: &[String]) -> io::Result<()> {
    for id in extensions.iter().filter(|id| is_id(id)) {
        for folder in [
            format!("Local Extension Settings/{id}"),
            format!("Sync Extension Settings/{id}"),
            format!("DNR Extension Rules/{id}"),
            format!("IndexedDB/chrome-extension_{id}_0.indexeddb.leveldb"),
            format!("IndexedDB/chrome-extension_{id}_0.indexeddb.blob"),
        ] {
            let source = from_profile.join(&folder);
            if source.is_dir() && !source.is_symlink() {
                link_folder(&source, &to_profile.join(&folder))?;
            }
        }
    }
    Ok(())
}

/// The name of a folder is made with it.
pub fn is_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|letter| (b'a'..=b'p').contains(&letter))
}
