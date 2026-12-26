//! Saved passwords. The list of the sites and of the names stays in memory; a password is only read from
//! the disk when it is needed.

use std::{io, path::PathBuf};

use serde::{Deserialize, Serialize};
use url::Url;

use super::{files, sealed};
use crate::platform::secret::Secret;

const PURPOSE: &str = "vault";

/// What can be shown without asking who is there.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Login {
    pub id: u32,
    /// Always starts with `https://`.
    pub origin: String,
    pub username: String,
}

/// A login that is not in the vault yet.
pub struct NewLogin {
    pub origin: String,
    pub username: String,
    pub password: Password,
}

#[derive(Serialize, Deserialize)]
#[serde(transparent)]
pub struct Password(String);

impl Password {
    pub fn new(text: String) -> Self {
        Self(text)
    }

    pub fn text(&self) -> &str {
        &self.0
    }
}

impl Drop for Password {
    fn drop(&mut self) {
        let text = std::mem::take(&mut self.0);
        drop(Secret::new(text.into_bytes()));
    }
}

#[derive(Serialize, Deserialize)]
struct Entry {
    id: u32,
    origin: String,
    username: String,
    password: Password,
}

#[derive(Default, Serialize, Deserialize)]
struct Content {
    /// Never used again, even after a removal.
    last_id: u32,
    entries: Vec<Entry>,
}

/// What became of the logins given to [`Vault::add`].
#[derive(Debug, Default, PartialEq)]
pub struct Added {
    pub ids: Vec<u32>,
    pub already_there: usize,
    /// The vault has another password for the same name on the same site, and keeps it.
    pub different: usize,
}

pub struct Vault {
    path: PathBuf,
    logins: Vec<Login>,
    /// The file could not be opened, and was renamed.
    pub was_damaged: bool,
}

impl Vault {
    /// A vault that this user cannot open is set aside, never replaced.
    pub fn load(path: PathBuf) -> io::Result<Self> {
        let mut vault = Self {
            path,
            logins: Vec::new(),
            was_damaged: false,
        };
        match vault.read() {
            Ok(content) => vault.index(&content),
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                files::set_aside(&vault.path)?;
                vault.was_damaged = true;
            }
            Err(error) => return Err(error),
        }
        Ok(vault)
    }

    pub fn logins(&self) -> &[Login] {
        &self.logins
    }

    pub fn password(&self, id: u32) -> io::Result<Password> {
        let entries = self.read()?.entries;
        let entry = entries.into_iter().find(|entry| entry.id == id);
        entry
            .map(|entry| entry.password)
            .ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    /// Never changes the logins that are already there.
    pub fn add(&mut self, logins: Vec<NewLogin>) -> io::Result<Added> {
        let mut content = self.read()?;
        let mut added = Added::default();
        for new in logins {
            let known = content
                .entries
                .iter()
                .find(|entry| (&entry.origin, &entry.username) == (&new.origin, &new.username));
            match known {
                Some(known) if known.password.text() == new.password.text() => {
                    added.already_there += 1;
                }
                Some(_) => added.different += 1,
                None => {
                    content.last_id += 1;
                    added.ids.push(content.last_id);
                    content.entries.push(Entry {
                        id: content.last_id,
                        origin: new.origin,
                        username: new.username,
                        password: new.password,
                    });
                }
            }
        }
        if !added.ids.is_empty() {
            self.save(&content)?;
        }
        Ok(added)
    }

    /// Writes what the user typed, in place of the entry that has this name on this site.
    pub fn keep(&mut self, login: NewLogin) -> io::Result<()> {
        let mut content = self.read()?;
        let is_same = |entry: &&mut Entry| {
            (&entry.origin, &entry.username) == (&login.origin, &login.username)
        };
        if let Some(known) = content.entries.iter_mut().find(is_same) {
            known.password = login.password;
        } else {
            content.last_id += 1;
            content.entries.push(Entry {
                id: content.last_id,
                origin: login.origin,
                username: login.username,
                password: login.password,
            });
        }
        self.save(&content)
    }

    pub fn remove(&mut self, ids: &[u32]) -> io::Result<()> {
        let mut content = self.read()?;
        content.entries.retain(|entry| !ids.contains(&entry.id));
        self.save(&content)
    }

    fn read(&self) -> io::Result<Content> {
        sealed::read(&self.path, PURPOSE)
    }

    fn save(&mut self, content: &Content) -> io::Result<()> {
        sealed::write(&self.path, PURPOSE, content)?;
        self.index(content);
        Ok(())
    }

    fn index(&mut self, content: &Content) {
        self.logins = content
            .entries
            .iter()
            .map(|entry| Login {
                id: entry.id,
                origin: entry.origin.clone(),
                username: entry.username.clone(),
            })
            .collect();
        self.logins
            .sort_by(|a, b| (&a.origin, &a.username).cmp(&(&b.origin, &b.username)));
    }
}

/// The origin where a password saved for this address can be filled. An address without encryption gives
/// the encrypted one of the same host.
pub fn origin_for(address: &str) -> Option<String> {
    let mut url = Url::parse(address.trim()).ok()?;
    if url.scheme() == "http" && url.port().is_none() {
        url.set_scheme("https").ok()?;
    }
    (url.scheme() == "https" && url.has_host()).then(|| url.origin().ascii_serialization())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("brume-vault-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn vault(&self) -> Vault {
            Vault::load(self.file()).unwrap()
        }

        fn file(&self) -> PathBuf {
            self.0.join("vault.bin")
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn login(host: &str, username: &str, password: &str) -> NewLogin {
        NewLogin {
            origin: format!("https://{host}"),
            username: username.into(),
            password: Password::new(password.into()),
        }
    }

    #[test]
    #[cfg_attr(
        not(windows),
        ignore = "Linux has no safe place for the key yet: nothing is written"
    )]
    fn keeps_passwords_that_nobody_can_read_on_the_disk() {
        let folder = Folder::new("keep");
        let mut vault = folder.vault();
        assert!(vault.logins().is_empty() && !folder.file().exists());
        let logins = vec![
            login("b.example", "zoé", "pässw\"ord,1"),
            login("a.example", "ann", "hunter2hunter2"),
        ];
        assert_eq!(vault.add(logins).unwrap().ids, [1, 2]);

        let bytes = fs::read(folder.file()).unwrap();
        for clear in ["hunter2", "ann", "example", "password"] {
            let found = bytes
                .windows(clear.len())
                .any(|part| part == clear.as_bytes());
            assert!(!found, "{clear}");
        }
        let vault = folder.vault();
        let names: Vec<_> = vault.logins().iter().map(|login| &login.username).collect();
        assert_eq!(names, ["ann", "zoé"]);
        assert_eq!(vault.password(1).unwrap().text(), "pässw\"ord,1");
        assert!(vault.password(9).is_err());
    }

    #[test]
    #[cfg_attr(
        not(windows),
        ignore = "Linux has no safe place for the key yet: nothing is written"
    )]
    fn keeps_what_the_user_types_in_place_of_the_former_password() {
        let folder = Folder::new("typed");
        let mut vault = folder.vault();
        vault.keep(login("a.example", "ann", "former")).unwrap();
        vault.keep(login("a.example", "bob", "other")).unwrap();
        vault.keep(login("a.example", "ann", "new")).unwrap();
        let known: Vec<_> = vault.logins().iter().map(|login| login.id).collect();
        assert_eq!(known, [1, 2]);
        assert_eq!(folder.vault().password(1).unwrap().text(), "new");
        assert_eq!(folder.vault().password(2).unwrap().text(), "other");
    }

    #[test]
    #[cfg_attr(
        not(windows),
        ignore = "Linux has no safe place for the key yet: nothing is written"
    )]
    fn never_changes_what_is_there_and_never_reuses_a_number() {
        let folder = Folder::new("merge");
        let mut vault = folder.vault();
        vault.add(vec![login("a.example", "ann", "old")]).unwrap();
        let logins = vec![
            login("a.example", "ann", "old"),
            login("a.example", "ann", "new"),
            login("a.example", "bob", "x"),
            login("a.example", "bob", "x"),
            login("www.a.example", "ann", "x"),
        ];
        let added = vault.add(logins).unwrap();
        assert_eq!(added.ids, [2, 3]);
        assert_eq!((added.already_there, added.different), (2, 1));
        assert_eq!(vault.password(1).unwrap().text(), "old");

        vault.remove(&[2, 3]).unwrap();
        let added = vault.add(vec![login("a.example", "bob", "y")]).unwrap();
        assert_eq!(added.ids, [4]);
        assert_eq!(folder.vault().logins().len(), 2);
    }

    #[test]
    #[cfg_attr(
        not(windows),
        ignore = "Linux has no safe place for the key yet: nothing is written"
    )]
    fn a_vault_that_cannot_be_opened_is_set_aside() {
        let folder = Folder::new("damaged");
        fs::write(folder.file(), "not a vault").unwrap();
        let mut vault = folder.vault();
        assert!(vault.was_damaged);
        vault.add(vec![login("a.example", "ann", "x")]).unwrap();
        let aside = fs::read_to_string(folder.0.join("vault.bad")).unwrap();
        assert_eq!(aside, "not a vault");
        assert!(!folder.vault().was_damaged);
    }

    #[test]
    fn a_password_is_only_for_an_encrypted_site() {
        for (address, origin) in [
            ("https://a.example/login?x#y", Some("https://a.example")),
            ("https://A.example:443", Some("https://a.example")),
            ("https://a.example:8443/", Some("https://a.example:8443")),
            (
                "https://user:pass@é.example/",
                Some("https://xn--9ca.example"),
            ),
            ("http://a.example/", Some("https://a.example")),
            ("http://a.example:8080/", None),
            ("ftp://a.example/", None),
            ("android://hash@com.example/", None),
            ("javascript:alert(1)", None),
            ("a.example", None),
            ("", None),
        ] {
            assert_eq!(origin_for(address).as_deref(), origin, "{address}");
        }
    }
}
