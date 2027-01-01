//! The file of an extension: checked as a whole, corrected for the engine, then written in a folder.

#[cfg(test)]
mod tests;

use std::{fs, io, path::Path};

use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use super::{
    archive::Archive,
    crx,
    links::{KeyHash, Link},
    rights::is_harmless,
    texts::Texts,
};

/// Longest file, in bytes. The largest extension tried has 36 MB.
pub const LARGEST: usize = 200_000_000;
const MANIFEST: &str = "manifest.json";
/// Longest manifest or list of texts, in bytes.
pub const LONGEST_TEXT: usize = 2_000_000;

/// Why a file is not accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Refusal {
    /// Neither a `.crx` in the format of today nor a `.zip`.
    NotAnExtension,
    /// Cut, changed, or not made like the others.
    Damaged,
    /// Too large, too many files, or an archive that swells.
    TooBig,
    /// A name that leaves the folder or that Windows changes, two names for the same place, or a link.
    Unsafe,
    /// A signature is wrong, or the one of the author is missing.
    Signature,
    /// The file is signed for another extension than the one of the link.
    OtherExtension,
    /// The store did not sign the file, or Brume does not know how to check it.
    NotFromStore,
    /// `manifest.json` is missing or cannot be read.
    Manifest,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Origin {
    /// Signed by the store of this name, for the extension of the link.
    Store(String),
    /// Given by the user: anybody can have written it.
    NotVerified,
}

/// An extension whose file was checked. Only [`from_store`] and [`from_file`] make one.
pub struct Package {
    origin: Origin,
    id: String,
    manifest: Map<String, Value>,
    archive: Archive,
}

/// The file that a store gave for this link.
pub fn from_store(file: Vec<u8>, link: &Link) -> Result<Package, Refusal> {
    let key = link.key().ok_or(Refusal::NotFromStore)?;
    signed_by(file, link, key)
}

/// With the key of the store apart, for the tests: [`from_store`] gives no choice.
fn signed_by(file: Vec<u8>, link: &Link, store: KeyHash) -> Result<Package, Refusal> {
    if kind(&file)? != Kind::Crx {
        return Err(Refusal::NotAnExtension);
    }
    let signed = crx::check(&file, Some(store))?;
    if signed.id != link.id() {
        return Err(Refusal::OtherExtension);
    }
    open_signed(file, signed, Origin::Store(link.store().into()))
}

/// A `.crx` or a `.zip` that the user gave. No store answers for it, even when one signed it.
pub fn from_file(file: Vec<u8>) -> Result<Package, Refusal> {
    if kind(&file)? == Kind::Crx {
        let signed = crx::check(&file, None)?;
        return open_signed(file, signed, Origin::NotVerified);
    }
    let archive = Archive::open(file, 0)?;
    let manifest = manifest_of(&archive)?;
    // The manifest can carry the public key of any extension, which would take its identifier and the settings that Brume
    // kept for it. The name gives another one, the same for the next version of the file.
    let name = Texts::new(&archive, &manifest, "").name();
    let key = Sha256::digest(format!("extension without a signature\0{name}"));
    Ok(corrected(archive, manifest, &key, Origin::NotVerified))
}

#[derive(PartialEq)]
enum Kind {
    Crx,
    Zip,
}

fn kind(file: &[u8]) -> Result<Kind, Refusal> {
    match file {
        _ if file.len() > LARGEST => Err(Refusal::TooBig),
        [b'C', b'r', b'2', b'4', 3, ..] => Ok(Kind::Crx),
        [b'P', b'K', ..] => Ok(Kind::Zip),
        _ => Err(Refusal::NotAnExtension),
    }
}

fn open_signed(file: Vec<u8>, signed: crx::Signed, origin: Origin) -> Result<Package, Refusal> {
    let archive = Archive::open(file, signed.archive)?;
    let manifest = manifest_of(&archive)?;
    Ok(corrected(archive, manifest, &signed.key, origin))
}

fn manifest_of(archive: &Archive) -> Result<Map<String, Value>, Refusal> {
    let manifest = archive.read(MANIFEST, LONGEST_TEXT);
    manifest
        .and_then(|text| object(&text))
        .ok_or(Refusal::Manifest)
}

/// The JSON object of a file, which can start with the mark of byte order.
pub fn object(text: &[u8]) -> Option<Map<String, Value>> {
    let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(text);
    serde_json::from_slice(text).ok()
}

/// A path of the manifest, as the archive writes it.
pub fn inside(path: &str) -> &str {
    path.trim_start_matches("./").trim_start_matches('/')
}

fn corrected(
    mut archive: Archive,
    mut manifest: Map<String, Value>,
    key: &[u8],
    origin: Origin,
) -> Package {
    // The engine refuses a folder of this name: it is for the store.
    archive.remove("_metadata");
    manifest.insert("key".into(), BASE64_STANDARD.encode(key).into());
    // The engine would grant them later, some without a question. Those that mean nothing to the user are given now.
    let later = manifest.remove("optional_permissions");
    manifest.remove("optional_host_permissions");
    let later = later.iter().filter_map(Value::as_array).flatten();
    let harmless = later.filter(|it| it.as_str().is_some_and(is_harmless));
    let list = manifest.entry("permissions").or_insert(json!([]));
    if let Some(list) = list.as_array_mut() {
        for permission in harmless {
            if !list.contains(permission) {
                list.push(permission.clone());
            }
        }
    }
    Package {
        origin,
        id: crx::id_of(key),
        manifest,
        archive,
    }
}

impl Package {
    pub fn origin(&self) -> &Origin {
        &self.origin
    }

    /// The identifier that the engine will give to it.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The one that is written, already corrected.
    pub fn manifest(&self) -> &Map<String, Value> {
        &self.manifest
    }

    /// Its `key` gives the identifier.
    pub fn manifest_mut(&mut self) -> &mut Map<String, Value> {
        &mut self.manifest
    }

    /// The names of the files, like `images/a.png`.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.archive.names()
    }

    /// The text of a file, unless it is longer than [`LONGEST_TEXT`].
    pub fn text(&self, name: &str) -> Option<Vec<u8>> {
        self.archive.read(name, LONGEST_TEXT)
    }

    /// Changes a file, or adds one. A name that is not safe or that is almost the one of another file is refused, and so is
    /// the manifest, which has its own function.
    pub fn put(&mut self, name: &str, content: Vec<u8>) -> Result<(), Refusal> {
        if name == MANIFEST {
            return Err(Refusal::Unsafe);
        }
        self.archive.put(name, content)
    }

    pub(super) fn archive(&self) -> &Archive {
        &self.archive
    }

    /// Writes the extension in this folder, which must not exist, or leaves nothing behind.
    pub fn write(&self, folder: &Path) -> io::Result<()> {
        let manifest = serde_json::to_vec_pretty(&self.manifest)?;
        fs::create_dir(folder)?;
        let written = self
            .archive
            .write(folder, MANIFEST)
            .and_then(|()| fs::write(folder.join(MANIFEST), manifest));
        if written.is_err() {
            let _ = fs::remove_dir_all(folder);
        }
        written
    }
}
