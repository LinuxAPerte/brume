//! Values of the registry, or of a private file that the tests use instead.

use std::{io, path::PathBuf};

use windows::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR},
        System::Registry::{
            HKEY, HKEY_LOCAL_MACHINE, KEY_ALL_ACCESS, KEY_READ, KEY_SET_VALUE, REG_DWORD,
            REG_OPTION_NON_VOLATILE, REG_SZ, REG_VALUE_TYPE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
            RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegDeleteTreeW, RegGetValueW,
            RegLoadAppKeyW, RegOpenCurrentUser, RegOpenKeyExW, RegSetValueExW,
        },
    },
    core::HSTRING,
};

/// Longest text read, in UTF-16 units.
const MAX_TEXT: usize = 4096;

pub enum Registry {
    CurrentUser,
    /// What every user shares. It can only be read.
    Computer,
    /// This file, which no other program sees.
    File(PathBuf),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    Number(u32),
}

pub type Values = Vec<(&'static str, Value)>;

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: the key was opened by this module and has a single owner.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn check(status: WIN32_ERROR) -> io::Result<()> {
    status.ok().map_err(io::Error::from)
}

impl Registry {
    /// The name of a key in the messages.
    pub fn place(&self, path: &str) -> String {
        path.into()
    }

    fn open(&self) -> io::Result<Key> {
        let mut key = HKEY::default();
        // SAFETY: the new key goes in `key`, and the path is zero-terminated.
        check(unsafe {
            match self {
                Self::CurrentUser => RegOpenCurrentUser(KEY_ALL_ACCESS.0, &mut key),
                Self::Computer => RegOpenKeyExW(HKEY_LOCAL_MACHINE, None, None, KEY_READ, &mut key),
                Self::File(path) => {
                    let path = HSTRING::from(path.as_os_str());
                    RegLoadAppKeyW(&path, &mut key, KEY_ALL_ACCESS.0, 0, None)
                }
            }
        })?;
        Ok(Key(key))
    }

    /// Reads the values that exist among `names`.
    pub fn read(&self, path: &str, names: &[&'static str]) -> io::Result<Values> {
        let root = self.open()?;
        let mut values = Vec::new();
        for &name in names {
            let mut kind = REG_VALUE_TYPE::default();
            let mut data = [0u16; MAX_TEXT];
            let mut size = size_of_val(&data) as u32;
            // SAFETY: the buffer and its size match, and the strings are zero-terminated.
            let status = unsafe {
                RegGetValueW(
                    root.0,
                    &HSTRING::from(path),
                    &HSTRING::from(name),
                    RRF_RT_REG_SZ | RRF_RT_REG_DWORD,
                    Some(&mut kind),
                    Some(data.as_mut_ptr().cast()),
                    Some(&mut size),
                )
            };
            if status == ERROR_FILE_NOT_FOUND {
                continue;
            }
            check(status)?;
            let value = if kind == REG_DWORD {
                Value::Number(u32::from(data[0]) | u32::from(data[1]) << 16)
            } else {
                let end = data.iter().position(|&unit| unit == 0);
                Value::Text(String::from_utf16_lossy(&data[..end.unwrap_or(MAX_TEXT)]))
            };
            values.push((name, value));
        }
        Ok(values)
    }

    /// Writes these values. The key is created if it is missing.
    pub fn write(&self, path: &str, values: &Values) -> io::Result<()> {
        let root = self.open()?;
        let mut key = HKEY::default();
        // SAFETY: the new key goes in `key`, and the path is zero-terminated.
        check(unsafe {
            RegCreateKeyExW(
                root.0,
                &HSTRING::from(path),
                None,
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                None,
                &mut key,
                None,
            )
        })?;
        let key = Key(key);
        for (name, value) in values {
            let (kind, data) = match value {
                Value::Text(text) => {
                    let units = text.encode_utf16().chain([0]);
                    (REG_SZ, units.flat_map(u16::to_le_bytes).collect())
                }
                Value::Number(number) => (REG_DWORD, number.to_le_bytes().to_vec()),
            };
            // SAFETY: the data is a slice, and has the form that its type asks for.
            check(unsafe {
                RegSetValueExW(key.0, &HSTRING::from(*name), None, kind, Some(&data))
            })?;
        }
        Ok(())
    }

    /// Deletes a key with everything it contains. A missing key is not an error.
    pub fn delete_value(&self, path: &str, name: &str) -> io::Result<()> {
        let root = self.open()?;
        // SAFETY: both names are zero-terminated and copied by the call.
        let status =
            unsafe { RegDeleteKeyValueW(root.0, &HSTRING::from(path), &HSTRING::from(name)) };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        check(status)
    }

    pub fn delete(&self, path: &str) -> io::Result<()> {
        let root = self.open()?;
        // SAFETY: the path is zero-terminated.
        let status = unsafe { RegDeleteTreeW(root.0, &HSTRING::from(path)) };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        check(status)
    }
}
