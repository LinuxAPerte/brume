//! A few values in a text file, where Windows has its registry.

use std::{fs, io, path::PathBuf};

pub enum Registry {
    File(PathBuf),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
}

pub type Values = Vec<(&'static str, Value)>;

impl Registry {
    fn file(&self) -> &PathBuf {
        let Self::File(path) = self;
        path
    }

    /// The name of the file in the messages.
    pub fn place(&self, _key: &str) -> String {
        self.file().display().to_string()
    }

    /// Reads the values that exist among `names`. A damaged file has none: it must not stop the next version.
    pub fn read(&self, _key: &str, names: &[&'static str]) -> io::Result<Values> {
        let content = match fs::read(self.file()) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
            content => content?,
        };
        let text = String::from_utf8(content).unwrap_or_default();
        let find = |name: &&'static str| {
            let value = text
                .lines()
                .find_map(|line| line.strip_prefix(*name)?.strip_prefix('='))?;
            Some((*name, Value::Text(value.into())))
        };
        Ok(names.iter().filter_map(find).collect())
    }

    /// Writes these values. The file is replaced at once.
    pub fn write(&self, _key: &str, values: &Values) -> io::Result<()> {
        let lines = values.iter().map(|(name, Value::Text(value))| {
            let value = value.replace(['\r', '\n'], " ");
            format!("{name}={value}\n")
        });
        let part = self.file().with_extension("part");
        fs::write(&part, lines.collect::<String>())?;
        fs::rename(&part, self.file()).inspect_err(|_| {
            let _ = fs::remove_file(&part);
        })
    }

    /// A missing file is not an error.
    pub fn delete(&self, _key: &str) -> io::Result<()> {
        match fs::remove_file(self.file()) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}
