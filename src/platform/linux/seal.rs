//! Encryption with a key that belongs to the user. It stays in the keyring of the desktop, which opens with their
//! session: GNOME, KDE and others answer to the same name. Without a keyring that is open, nothing is written and
//! nothing is read.

use std::{collections::HashMap, io, sync::OnceLock};

use base64::{Engine, engine::general_purpose::STANDARD};
use gtk::{
    gio,
    glib::{Variant, prelude::*, variant::ObjectPath},
};
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    rand::{SecureRandom, SystemRandom},
};

use crate::platform::secret::Secret;

const SERVICE: &str = "org.freedesktop.secrets";
const SERVICE_PATH: &str = "/org/freedesktop/secrets";
const COLLECTION: &str = "org.freedesktop.Secret.Collection";
/// Milliseconds left to each answer of the keyring.
const PATIENCE: i32 = 3000;
/// How the key is found again among the secrets of the user.
const NAME: [(&str, &str); 2] = [("application", "brume"), ("use", "kept-data")];
/// What is written on Linux. The passwords and the history wait for more than a key that every program of the user
/// can ask for.
const PURPOSES: [&str; 2] = ["session", "cookies"];
const VERSION: u8 = 1;
const HEAD: usize = 1 + NONCE_LEN;

/// Whether the key has a place. Waits for the keyring the first time.
pub fn has_safe_place() -> bool {
    key().is_some()
}

pub fn seal(data: &[u8], purpose: &str) -> io::Result<Vec<u8>> {
    lock(key_for(purpose)?, data, purpose)
}

pub fn open(sealed: &[u8], purpose: &str) -> io::Result<Secret> {
    unlock(key_for(purpose)?, sealed, purpose)
}

fn key_for(purpose: &str) -> io::Result<&'static LessSafeKey> {
    let key = PURPOSES.contains(&purpose).then(key).flatten();
    let reason = "there is no protected storage for this";
    key.ok_or_else(|| io::Error::new(io::ErrorKind::Unsupported, reason))
}

/// Asked once: what is shown must not change while Brume is open.
fn key() -> Option<&'static LessSafeKey> {
    static KEY: OnceLock<Option<LessSafeKey>> = OnceLock::new();
    KEY.get_or_init(|| usable(Keyring::open()?.key()?.bytes()))
        .as_ref()
}

fn usable(key: &[u8]) -> Option<LessSafeKey> {
    let key = UnboundKey::new(&AES_256_GCM, key).ok()?;
    Some(LessSafeKey::new(key))
}

fn random<const SIZE: usize>() -> Option<[u8; SIZE]> {
    let mut bytes = [0; SIZE];
    SystemRandom::new().fill(&mut bytes).ok()?;
    Some(bytes)
}

fn lock(key: &LessSafeKey, data: &[u8], purpose: &str) -> io::Result<Vec<u8>> {
    let failed = || io::Error::other("the data cannot be encrypted");
    let nonce = random::<NONCE_LEN>().ok_or_else(failed)?;
    // A buffer that grows would leave copies behind.
    let mut sealed = Vec::with_capacity(HEAD + data.len() + AES_256_GCM.tag_len());
    sealed.push(VERSION);
    sealed.extend(nonce);
    sealed.extend(data);
    let nonce = Nonce::assume_unique_for_key(nonce);
    let tag = key.seal_in_place_separate_tag(nonce, Aad::from(purpose), &mut sealed[HEAD..]);
    sealed.extend(tag.map_err(|_| failed())?.as_ref());
    Ok(sealed)
}

fn unlock(key: &LessSafeKey, sealed: &[u8], purpose: &str) -> io::Result<Secret> {
    let damaged = || io::Error::from(io::ErrorKind::InvalidData);
    let (head, content) = sealed.split_at_checked(HEAD).ok_or_else(damaged)?;
    let [VERSION, nonce @ ..] = head else {
        return Err(damaged());
    };
    let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| damaged())?;
    let mut data = content.to_vec();
    let opened = key.open_in_place(nonce, Aad::from(purpose), &mut data);
    let length = opened.map_err(|_| damaged())?.len();
    data.truncate(length);
    Ok(Secret::new(data))
}

/// The keyring that the user has chosen, already open. Brume never asks them to open it.
struct Keyring {
    bus: gio::DBusConnection,
    session: ObjectPath,
    collection: String,
}

impl Keyring {
    fn open() -> Option<Self> {
        let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
        let service = "org.freedesktop.Secret.Service";
        let chosen = ("default",).to_variant();
        let answer = call(&bus, SERVICE_PATH, service, "ReadAlias", &chosen)?;
        let collection = path_in(&answer, 0)?;
        let is_locked = (COLLECTION, "Locked").to_variant();
        let properties = "org.freedesktop.DBus.Properties";
        let answer = call(&bus, &collection, properties, "Get", &is_locked)?;
        if answer.child_value(0).as_variant()?.get::<bool>()? {
            return None;
        }
        // The key crosses the bus of the session: a program that can listen there can also ask the keyring.
        let plain = ("plain", "".to_variant()).to_variant();
        let answer = call(&bus, SERVICE_PATH, service, "OpenSession", &plain)?;
        let session = ObjectPath::try_from(path_in(&answer, 1)?).ok()?;
        Some(Self {
            bus,
            session,
            collection,
        })
    }

    /// Makes the key the first time.
    fn key(&self) -> Option<Secret> {
        self.find().or_else(|| {
            self.make()?;
            // Two starts at the same time then agree.
            self.find()
        })
    }

    fn find(&self) -> Option<Secret> {
        let name = (HashMap::from(NAME),).to_variant();
        let answer = self.ask("SearchItems", &name)?;
        let item = answer.child_value(0).iter().next()?;
        let session = (self.session.clone(),).to_variant();
        let interface = "org.freedesktop.Secret.Item";
        let answer = call(&self.bus, item.str()?, interface, "GetSecret", &session)?;
        // The session, its parameters, the secret and its type.
        let text = answer.child_value(0).child_value(2).get::<Vec<u8>>()?;
        let key = STANDARD.decode(Secret::new(text).bytes()).ok()?;
        Some(Secret::new(key))
    }

    fn make(&self) -> Option<()> {
        let key = Secret::new(random::<32>()?.to_vec());
        let text = STANDARD.encode(key.bytes()).into_bytes();
        let about = HashMap::from([
            ("org.freedesktop.Secret.Item.Label", "Brume".to_variant()),
            (
                "org.freedesktop.Secret.Item.Attributes",
                HashMap::from(NAME).to_variant(),
            ),
        ]);
        let secret = (self.session.clone(), Vec::<u8>::new(), text, "text/plain");
        let answer = self.ask("CreateItem", &(about, secret, false).to_variant())?;
        // Without an item, the keyring wants to ask the user something.
        path_in(&answer, 0).map(|_| ())
    }

    fn ask(&self, method: &str, values: &Variant) -> Option<Variant> {
        call(&self.bus, &self.collection, COLLECTION, method, values)
    }
}

/// A path of an answer, unless it says that there is nothing.
fn path_in(answer: &Variant, index: usize) -> Option<String> {
    let path = answer.try_child_value(index)?.str()?.to_owned();
    (path != "/").then_some(path)
}

fn call(
    bus: &gio::DBusConnection,
    path: &str,
    interface: &str,
    method: &str,
    values: &Variant,
) -> Option<Variant> {
    bus.call_sync(
        Some(SERVICE),
        path,
        interface,
        method,
        Some(values),
        None,
        gio::DBusCallFlags::NONE,
        PATIENCE,
        gio::Cancellable::NONE,
    )
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_same_key_and_the_same_use_open_what_was_sealed() {
        let [key, other] = [1, 2].map(|byte| usable(&[byte; 32]).unwrap());
        let sealed = lock(&key, b"user=ann", "cookies").unwrap();
        assert!(!sealed.windows(3).any(|part| part == b"ann"));
        assert_ne!(sealed, lock(&key, b"user=ann", "cookies").unwrap());
        let opened = unlock(&key, &sealed, "cookies").unwrap();
        assert_eq!(opened.bytes(), b"user=ann");
        assert!(unlock(&key, &sealed, "session").is_err());
        assert!(unlock(&other, &sealed, "cookies").is_err());
        for damaged in 0..sealed.len() {
            let mut sealed = sealed.clone();
            sealed[damaged] ^= 1;
            assert!(unlock(&key, &sealed, "cookies").is_err(), "{damaged}");
            assert!(unlock(&key, &sealed[..damaged], "cookies").is_err());
        }
    }

    #[test]
    fn the_passwords_are_never_written_here() {
        for purpose in ["vault", "history", "imports", "groups", "account"] {
            let error = seal(b"secret", purpose).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::Unsupported, "{purpose}");
        }
    }
}
