//! A file of passwords brought from another browser, then erased.

use std::{
    fs::File,
    io::{self, Write},
    path::PathBuf,
    time::SystemTime,
};

use super::{Step, Summary};
use crate::{
    app::App,
    clock,
    import::{
        journal::Record,
        passwords::{self, CsvError, Passwords},
    },
    platform::dialogs::{self, FileDialog},
};

#[derive(Default, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PasswordSummary {
    added: usize,
    known: usize,
    /// Brume has another password for these names, and keeps it.
    different: usize,
    /// Lines of the file.
    refused: Vec<usize>,
    /// Name of the file, while it can be erased.
    file: Option<String>,
}

/// A file as it was when it was read.
pub struct ReadFile {
    path: PathBuf,
    size: u64,
    modified: SystemTime,
}

impl App {
    pub(super) fn choose_passwords(&mut self) {
        let remote = self.queue.remote();
        dialogs::ask(&self.window, FileDialog::OpenCsv, move |path| {
            let Some(path) = path else { return };
            let file = path.metadata().and_then(|data| {
                Ok(ReadFile {
                    size: data.len(),
                    modified: data.modified()?,
                    path: path.clone(),
                })
            });
            let found = passwords::read(&path);
            remote.run(move |app| match found {
                Ok(found) => app.add_passwords(found, file.ok()),
                Err(CsvError::Unreadable) => app.toast("csv-unreadable"),
                Err(CsvError::TooBig) => app.toast("csv-too-big"),
                Err(CsvError::NotPasswords) => app.toast("csv-not-passwords"),
            });
        });
    }

    fn add_passwords(&mut self, found: Passwords, file: Option<ReadFile>) {
        let Some(private) = &mut self.private else {
            return self.toast("private-data-failed");
        };
        let Ok(added) = private.vault.add(found.logins) else {
            return self.toast("save-failed");
        };
        let mut summary = match &self.importing.step {
            Step::Done(summary) => summary.clone(),
            _ => Summary::default(),
        };
        // The passwords join the import that has just been made.
        let records = private.journal.records();
        let known = records.iter().find(|record| record.id == summary.id);
        let mut record = known.cloned().unwrap_or_else(|| Record {
            id: private.journal.next_id(),
            date: clock::now() as i64,
            ..Record::default()
        });
        summary.id = record.id;
        summary.passwords = Some(PasswordSummary {
            added: added.ids.len(),
            known: added.already_there,
            different: added.different,
            refused: found.refused,
            file: file.as_ref().map(|file| {
                let name = file.path.file_name().unwrap_or_default();
                name.to_string_lossy().into_owned()
            }),
        });
        self.importing.file = file;
        record.logins.extend(added.ids);
        if !record.logins.is_empty() {
            self.write_record(record);
        }
        self.importing.set(Step::Done(summary));
        self.vault_changed();
    }

    pub(super) fn erase_passwords_file(&mut self) {
        let Some(file) = self.importing.file.take() else {
            return;
        };
        if let Step::Done(Summary {
            passwords: Some(passwords),
            ..
        }) = &mut self.importing.step
        {
            passwords.file = None;
        }
        self.importing.changed();
        self.toast(match erase(&file) {
            Ok(()) => "csv-erased",
            Err(_) => "csv-not-erased",
        });
    }
}

/// Only erases the file that was read: another one can have taken its name since.
fn erase(file: &ReadFile) -> io::Result<()> {
    let mut opened = File::options().write(true).open(&file.path)?;
    let metadata = opened.metadata()?;
    if (metadata.len(), metadata.modified()?) != (file.size, file.modified) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // A deleted file can be read again until something else takes its place on the disk.
    io::copy(&mut io::Read::take(io::repeat(0), file.size), &mut opened)?;
    opened.flush()?;
    opened.sync_all()?;
    drop(opened);
    std::fs::remove_file(&file.path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_erases_the_file_that_was_read() {
        let folder = std::env::temp_dir().join(format!("brume-erase-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("passwords.csv");
        std::fs::write(&path, "secret").unwrap();
        let metadata = path.metadata().unwrap();
        let file = ReadFile {
            path: path.clone(),
            size: metadata.len(),
            modified: metadata.modified().unwrap(),
        };
        // Another name of the same content, to see what is left on the disk.
        let witness = folder.join("witness");
        std::fs::hard_link(&path, &witness).unwrap();
        std::fs::rename(&path, folder.join("moved")).unwrap();
        std::fs::write(&path, "another file").unwrap();
        assert!(erase(&file).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"another file");

        std::fs::rename(folder.join("moved"), &path).unwrap();
        erase(&file).unwrap();
        assert!(!path.exists());
        assert_eq!(std::fs::read(&witness).unwrap(), [0; 6]);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
