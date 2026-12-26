//! Makes the key that signs the versions, copies it, and signs a version. `nouvelle-cle.ps1`, `cle-de-secours.ps1` and
//! `publier.ps1` start it, so its messages are in French, for the person who publishes Brume. The secret half of the key is
//! never shown.

mod copy;
#[path = "../../../src/updates/manifest.rs"]
mod manifest;
mod platform;

use std::{
    env, fs,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

use manifest::{File, MANIFEST, Manifest, Notes, SIGNATURE, trusted_comment};
use minisign::{KeyAlgorithm, KeyPair, PublicKey, SecretKey, SecretKeyBox};
use platform::{hash::sha256, seal, secret::Secret};
use semver::Version;

/// The public key that is in the program.
const KNOWN: &str = include_str!("../../../src/updates/brume.pub");
const KEY: &str = "cle-privee.bin";
const PUBLIC_KEY: &str = "cle-publique.txt";
/// What Windows binds the encrypted key to.
const PURPOSE: &str = "the key of the versions of Brume";
/// The card of Brume shows three lines.
const MAX_LINES: usize = 3;

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    let done = match arguments[..] {
        ["nouvelle-cle", folder] => new_key(folder.as_ref()),
        ["copier", folder, copy] => copy::passphrase()
            .and_then(|phrase| copy::make(folder.as_ref(), copy.as_ref(), &phrase)),
        ["rendre", copy, folder] => copy::passphrase()
            .and_then(|phrase| copy::restore(copy.as_ref(), folder.as_ref(), &phrase)),
        ["signer", folder, version, key] => read_key(key.as_ref())
            .and_then(|key| sign(folder.as_ref(), version, key, KNOWN))
            .map(|manifest| describe(&manifest)),
        _ => Err("Utilise nouvelle-cle.ps1, cle-de-secours.ps1 ou publier.ps1.".into()),
    };
    match done {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    }
}

type Result<T> = std::result::Result<T, String>;

fn refused(what: &Path) -> impl Fn(io::Error) -> String {
    move |error| format!("{} : {error}", what.display())
}

/// Makes a key in this folder, and gives its public half.
fn new_key(folder: &Path) -> Result<String> {
    let pair = KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519)
        .map_err(|error| error.to_string())?;
    let public = public_text(&pair.pk)?;
    keep_key(folder, &pair.sk, &public)?;
    Ok(public.trim_end().to_owned())
}

fn public_text(key: &PublicKey) -> Result<String> {
    let text = key.to_box().map_err(|error| error.to_string())?;
    Ok(text.into_string())
}

/// Encrypts a key for this Windows account. A key that is already in the folder stays.
fn keep_key(folder: &Path, key: &SecretKey, public: &str) -> Result<()> {
    let path = folder.join(KEY);
    let mut file = fs::File::create_new(&path).map_err(|error| match error.kind() {
        io::ErrorKind::AlreadyExists => format!("Il y a déjà une clé : {}", path.display()),
        _ => refused(&path)(error),
    })?;
    let written = key
        .to_box(None)
        .map_err(io::Error::other)
        .and_then(|secret| {
            let secret = Secret::new(secret.into_string().into_bytes());
            seal::seal(secret.bytes(), PURPOSE)
        })
        .and_then(|sealed| file.write_all(&sealed))
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::write(folder.join(PUBLIC_KEY), public));
    if let Err(error) = written {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(refused(&path)(error));
    }
    Ok(())
}

fn read_key(folder: &Path) -> Result<Secret> {
    let path = folder.join(KEY);
    let sealed = fs::read(&path).map_err(refused(&path))?;
    seal::open(&sealed, PURPOSE).map_err(refused(&path))
}

fn open_key(key: &Secret) -> Result<SecretKey> {
    let key = str::from_utf8(key.bytes()).map_err(|_| "La clé est abîmée.")?;
    SecretKeyBox::from_string(key)
        .and_then(SecretKeyBox::into_unencrypted_secret_key)
        .map_err(|error| error.to_string())
}

/// Writes and signs the manifest of the files that are in this folder. `known` is the public key of the program: what it
/// would refuse is an error here.
fn sign(folder: &Path, version: &str, key: Secret, known: &str) -> Result<Manifest> {
    let version = Version::parse(version).map_err(|_| "Ce numéro de version est faux.")?;
    let manifest = Manifest {
        notes: Notes {
            fr: lines(&folder.join("nouveautes.fr.txt"))?,
            en: lines(&folder.join("nouveautes.en.txt"))?,
        },
        files: files(folder)?,
        version,
    };
    if manifest.setup().is_none() {
        let name = manifest::setup_name(&manifest.version);
        return Err(format!("Il manque {name} dans {}.", folder.display()));
    }
    let text = serde_json::to_string_pretty(&manifest).map_err(|error| error.to_string())? + "\n";
    let failed = |error: minisign::PError| error.to_string();
    let key = open_key(&key)?;
    let comment = trusted_comment(&manifest.version);
    let signature = minisign::sign(None, &key, text.as_bytes(), Some(&comment), Some("Brume"))
        .map_err(failed)?
        .into_string();
    if manifest::read(&text, &signature, known).as_ref() != Some(&manifest) {
        return Err("Brume refuserait cette signature : la clé n'est pas la sienne.".into());
    }
    for (name, content) in [(MANIFEST, text), (SIGNATURE, signature)] {
        let path = folder.join(name);
        fs::write(&path, content).map_err(refused(&path))?;
    }
    Ok(manifest)
}

fn lines(path: &Path) -> Result<Vec<String>> {
    let text = fs::read_to_string(path).map_err(refused(path))?;
    let text = text.trim_start_matches('\u{feff}').lines().map(str::trim);
    let lines: Vec<_> = text
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect();
    if (1..=MAX_LINES).contains(&lines.len()) {
        Ok(lines)
    } else {
        Err(format!("{} : il faut une à trois lignes.", path.display()))
    }
}

/// The files to publish, by name.
fn files(folder: &Path) -> Result<Vec<File>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).map_err(refused(folder))?.flatten() {
        let (path, name) = (
            entry.path(),
            entry.file_name().to_string_lossy().into_owned(),
        );
        // The packages of Debian start with the name and a low line, and the recipe of Arch has the name that it needs.
        if !name.starts_with("brume-") && !name.starts_with("brume_") && name != "PKGBUILD" {
            continue;
        }
        let file = fs::File::open(&path).map_err(refused(&path))?;
        files.push(File {
            size: file.metadata().map_err(refused(&path))?.len(),
            sha256: sha256(file).map_err(refused(&path))?,
            name,
        });
    }
    files.sort_by(|one, other| one.name.cmp(&other.name));
    Ok(files)
}

fn describe(manifest: &Manifest) -> String {
    let notes = manifest.notes.fr.iter().map(|line| format!("  - {line}"));
    let files = manifest.files.iter().map(|file| {
        let megabytes = file.size as f64 / 1e6;
        format!("  {} ({megabytes:.1} Mo)\n    {}", file.name, file.sha256)
    });
    [
        format!("Brume {}", manifest.version),
        "Ce qui change :".into(),
    ]
    .into_iter()
    .chain(notes)
    .chain(["Fichiers signés :".into()])
    .chain(files)
    .collect::<Vec<_>>()
    .join("\n")
}

#[cfg(test)]
mod tests;
