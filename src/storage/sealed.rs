//! JSON files that only the current user of the computer can read.

use std::{fs, io, path::Path};

use serde::{Serialize, de::DeserializeOwned};

use super::files;
use crate::platform::{seal, secret::Secret};

/// Reads a file, or gives the default value only if there is no file. A file that this user cannot open is
/// an error of the kind `InvalidData`.
pub fn read<T: DeserializeOwned + Default>(path: &Path, purpose: &str) -> io::Result<T> {
    let sealed = files::retry(files::READ_PATIENCE, || match fs::read(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        result => result.map(Some),
    })?;
    let Some(sealed) = sealed else {
        return Ok(T::default());
    };
    // The errors of the JSON reader can quote the content.
    let damaged = || io::Error::from(io::ErrorKind::InvalidData);
    let data = seal::open(&sealed, purpose).map_err(|_| damaged())?;
    serde_json::from_slice(data.bytes()).map_err(|_| damaged())
}

pub fn write<T: Serialize>(path: &Path, purpose: &str, value: &T) -> io::Result<()> {
    let mut size = Size(0);
    serde_json::to_writer(&mut size, value)?;
    // A buffer that grows would leave copies behind.
    let mut data = Vec::with_capacity(size.0);
    let written = serde_json::to_writer(&mut data, value);
    let data = Secret::new(data);
    written?;
    files::write_bytes(path, &seal::seal(data.bytes(), purpose)?)
}

/// Like `write`, for a value that may also live only until Brume closes: this is what happens where there is no
/// safe place for the key.
pub fn write_if_possible<T: Serialize>(path: &Path, purpose: &str, value: &T) -> io::Result<()> {
    match write(path, purpose, value) {
        Err(error) if cfg!(target_os = "linux") && error.kind() == io::ErrorKind::Unsupported => {
            Ok(())
        }
        written => written,
    }
}

/// Only counts the bytes.
struct Size(usize);

impl io::Write for Size {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0 += bytes.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn without_a_safe_key_nothing_is_written() {
        let file = std::env::temp_dir().join(format!("brume-sealed-{}", std::process::id()));
        let error = write(&file, "test", &"secret").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Unsupported);
        write_if_possible(&file, "test", &"secret").unwrap();
        assert!(!file.exists());
        assert_eq!(read::<String>(&file, "test").unwrap(), "");
    }
}
