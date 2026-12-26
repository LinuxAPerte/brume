//! Digital signature of a file.

pub use super::system::signature::check;

#[cfg_attr(
    target_os = "linux",
    expect(dead_code, reason = "programs are not signed on Linux")
)]
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum Signature {
    Absent,
    /// The system trusts the signer. This says who made the file, not what the file does.
    Valid {
        signer: String,
    },
    /// The system does not know the signer, or can no longer check them.
    Untrusted {
        signer: Option<String>,
    },
    /// The file was changed after it was signed.
    Broken,
    /// This system does not check signatures.
    #[cfg(target_os = "linux")]
    Unknown,
}
