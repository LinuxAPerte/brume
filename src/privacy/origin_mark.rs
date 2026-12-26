//! What the computer keeps with the files that come from the Internet.

#[cfg(windows)]
use std::fs;
use std::{io, path::Path};

/// The mark of the Internet, without any address.
#[cfg(windows)]
const MARK: &str = "[ZoneTransfer]\r\nZoneId=3\r\n";

/// Takes the addresses of the file and of its page out of the mark. The mark itself stays, and is added
/// when it is missing: Windows is more careful with a file that has one.
#[cfg(windows)]
pub fn clean(file: &Path) -> io::Result<()> {
    let mut stream = file.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    let mark = match fs::read(&stream) {
        Err(error) if error.kind() == io::ErrorKind::NotFound && file.exists() => {
            return fs::write(&stream, MARK);
        }
        mark => String::from_utf8_lossy(&mark?).into_owned(),
    };
    let is_address = |line: &&str| line.starts_with("HostUrl=") || line.starts_with("ReferrerUrl=");
    if !mark.lines().any(|line| is_address(&line)) {
        return Ok(());
    }
    let kept: Vec<_> = mark.lines().filter(|line| !is_address(line)).collect();
    fs::write(&stream, kept.join("\r\n") + "\r\n")
}

/// Where the engine writes the full address of the file: next to it, and in the notes of the desktop.
#[cfg(target_os = "linux")]
const ADDRESSES: [&str; 2] = ["xattr::xdg.origin.url", "metadata::download-uri"];

/// Empties the addresses kept with the file. No mark is added: Linux does nothing with one.
#[cfg(target_os = "linux")]
pub fn clean(file: &Path) -> io::Result<()> {
    use gtk::gio::{self, prelude::*};

    let file = gio::File::for_path(file);
    for name in ADDRESSES {
        // Neither every disk nor every desktop has a place for them.
        let _ = file.set_attribute_string(
            name,
            "",
            gio::FileQueryInfoFlags::NONE,
            gio::Cancellable::NONE,
        );
    }
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn the_mark_stays_without_the_addresses() {
        let file = std::env::temp_dir().join(format!("brume-mark-{}.txt", std::process::id()));
        let stream = format!("{}:Zone.Identifier", file.display());
        assert!(clean(&file).is_err());
        assert!(!file.exists());
        fs::write(&file, "content").unwrap();
        clean(&file).unwrap();
        assert_eq!(fs::read_to_string(&stream).unwrap(), MARK);
        let mark = "[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=https://a.test/\r\nHostUrl=https://a.test/b\r\n";
        fs::write(&stream, mark).unwrap();
        clean(&file).unwrap();
        let (left, content) = (fs::read_to_string(&stream), fs::read_to_string(&file));
        fs::remove_file(&file).unwrap();
        assert_eq!(left.unwrap(), MARK);
        assert_eq!(content.unwrap(), "content");
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use gtk::gio::{self, prelude::*};

    use super::*;

    #[test]
    fn the_address_leaves_the_file() {
        let path = std::env::temp_dir().join(format!("brume-mark-{}.txt", std::process::id()));
        std::fs::write(&path, "content").unwrap();
        let file = gio::File::for_path(&path);
        let (none, never) = (gio::FileQueryInfoFlags::NONE, gio::Cancellable::NONE);
        let read = || {
            let found = file.query_info("xattr::*", none, never).unwrap();
            found.attribute_string(ADDRESSES[0]).unwrap_or_default()
        };
        let marked = file.set_attribute_string(ADDRESSES[0], "https://a.test/b", none, never);
        // Some disks keep nothing next to a file.
        if marked.is_ok() {
            assert_eq!(read(), "https://a.test/b");
        }
        clean(&path).unwrap();
        assert_eq!(read(), "");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "content");
        std::fs::remove_file(&path).unwrap();
    }
}
