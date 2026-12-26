//! Files moved from one folder to another.

use std::{fs, io, path::Path};

/// Moves a file, even to another disk. Fails when `to` exists, unless it `replaces` it.
pub fn move_file(from: &Path, to: &Path, replaces: bool) -> io::Result<()> {
    if replaces {
        if fs::rename(from, to).is_ok() {
            return Ok(());
        }
    } else {
        match fs::hard_link(from, to) {
            Ok(()) => return fs::remove_file(from),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Err(error),
            // Another disk, or one without links.
            Err(_) => {}
        }
    }
    let mut source = fs::File::open(from)?;
    let mut target = fs::File::options()
        .write(true)
        .create(replaces)
        .truncate(replaces)
        .create_new(!replaces)
        .open(to)?;
    let copied = io::copy(&mut source, &mut target).and_then(|_| target.sync_all());
    if let Err(error) = copied {
        let _ = fs::remove_file(to);
        return Err(error);
    }
    fs::remove_file(from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_only_when_asked() {
        let folder = std::env::temp_dir().join(format!("brume-move-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (from, to) = (folder.join("from"), folder.join("to"));
        fs::write(&from, "new").unwrap();
        fs::write(&to, "old").unwrap();
        assert!(move_file(&from, &to, false).is_err());
        assert_eq!(fs::read_to_string(&to).unwrap(), "old");
        move_file(&from, &to, true).unwrap();
        assert_eq!(fs::read_to_string(&to).unwrap(), "new");
        assert!(!from.exists());
        move_file(&to, &from, false).unwrap();
        assert_eq!(fs::read_to_string(&from).unwrap(), "new");
        fs::remove_dir_all(&folder).unwrap();
    }
}
