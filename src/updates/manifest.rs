//! What a version says of itself in `update.json`, and the signature that proves who wrote it. The tool that makes a
//! version (`scripts/release`) uses this file too.

use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::{Deserialize, Serialize};

pub const MANIFEST: &str = "update.json";
pub const SIGNATURE: &str = "update.json.minisig";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub version: Version,
    pub notes: Notes,
    pub files: Vec<File>,
}

/// What changes, in a few lines.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notes {
    pub fr: Vec<String>,
    pub en: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct File {
    pub name: String,
    pub size: u64,
    /// In lower case hexadecimal.
    pub sha256: String,
}

impl Manifest {
    /// The installer of Windows.
    pub fn setup(&self) -> Option<&File> {
        let name = setup_name(&self.version);
        self.files.iter().find(|file| file.name == name)
    }
}

pub fn setup_name(version: &Version) -> String {
    format!("brume-{version}-setup.exe")
}

/// The part of the signature that is signed with the file. The same file under another version is refused.
pub fn trusted_comment(version: &Version) -> String {
    format!("brume {version}")
}

/// Reads a manifest that this key signed, or gives nothing. `key` is the text of a public key of minisign.
pub fn read(manifest: &str, signature: &str, key: &str) -> Option<Manifest> {
    let key = PublicKey::decode(key).ok()?;
    let signature = Signature::decode(signature).ok()?;
    key.verify(manifest.as_bytes(), &signature, false).ok()?;
    let manifest: Manifest = serde_json::from_str(manifest).ok()?;
    (signature.trusted_comment() == trusted_comment(&manifest.version)).then_some(manifest)
}
