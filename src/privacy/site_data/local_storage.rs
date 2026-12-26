//! Local storage: a single LevelDB database shared by all origins.
//!
//! - `VERSION`
//! - `META:<origin>` and `METAACCESS:<origin>`: sizes and dates
//! - `_<origin>\0<key>`: the data

use std::error::Error;
use std::io;
use std::path::Path;

use super::allowed::AllowedSites;
use super::leveldb::{self, Entry};

const VERSION: (&[u8], &[u8]) = (b"VERSION", b"1");

/// Returns the number of keys kept, or `None` if the data is unreadable.
pub fn copy(
    from_profile: &Path,
    to_profile: &Path,
    allowed: &AllowedSites,
) -> io::Result<Option<usize>> {
    let folder = Path::new("Local Storage").join("leveldb");
    let source = from_profile.join(&folder);
    if !source.try_exists()? {
        return Ok(Some(0));
    }
    let Ok(entries) = allowed_entries(&source, allowed) else {
        return Ok(None);
    };
    let keys = entries.iter().filter(|(key, _)| key[0] == b'_').count();
    if keys > 0 {
        leveldb::create(&to_profile.join(&folder), &entries)?;
    }
    Ok(Some(keys))
}

fn allowed_entries(dir: &Path, allowed: &AllowedSites) -> Result<Vec<Entry>, Box<dyn Error>> {
    let mut entries = leveldb::read(dir)?;
    if !entries.iter().any(|(k, v)| (&k[..], &v[..]) == VERSION) {
        return Err("unknown version".into());
    }
    entries.retain(|(key, _)| key == VERSION.0 || is_allowed(key, allowed));
    Ok(entries)
}

fn is_allowed(key: &[u8], allowed: &AllowedSites) -> bool {
    let origin = if let Some(data) = key.strip_prefix(b"_") {
        data.split(|&byte| byte == 0).next()
    } else {
        key.strip_prefix(b"META:")
            .or_else(|| key.strip_prefix(b"METAACCESS:"))
    };
    origin
        .and_then(|origin| str::from_utf8(origin).ok())
        .is_some_and(|origin| allowed.has_origin(origin))
}
