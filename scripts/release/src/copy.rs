//! A copy of the key for another computer or another Windows account, that only a passphrase opens. It is a key file of
//! minisign: that program can open it too, without Windows and without Brume.

use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
};

use minisign::{PublicKey, SecretKey, SecretKeyBox};

use crate::{
    KNOWN, PUBLIC_KEY, Result, keep_key, open_key, platform::secret::Secret, public_text, read_key,
    refused,
};

const COMMENT: &str =
    "Brume, copie de secours de la cle. Pour la rendre : cle-de-secours.ps1 -Rendre";
/// Counted in letters. The phrase is all that protects a copy that somebody finds.
const SHORTEST: usize = 16;

/// Where minisign writes, in the bytes of a key, how the rest is protected: the method, its salt and its two limits.
const METHOD: std::ops::Range<usize> = 2..4;
const SALT: std::ops::Range<usize> = 6..38;
const LIMITS: std::ops::Range<usize> = 38..54;
const PROTECTED: std::ops::RangeFrom<usize> = 54..;
/// The limits that minisign itself chooses, and what they mean for scrypt: one gibibyte of memory for each attempt.
const OPERATIONS: u64 = 1 << 25;
const MEMORY: u64 = 1 << 30;
const COST: (u8, u32, u32) = (20, 8, 1);

/// The passphrase, from the window of the script. It is neither in the command nor in a file.
pub fn passphrase() -> Result<Secret> {
    let mut typed = Vec::with_capacity(4096);
    let read = io::stdin().lock().read_to_end(&mut typed);
    let typed = Secret::new(typed);
    read.map_err(|error| error.to_string())?;
    // Windows can put this mark in front of what it sends to a program.
    let text = typed.bytes().strip_prefix(b"\xef\xbb\xbf");
    Ok(Secret::new(text.unwrap_or(typed.bytes()).to_vec()))
}

/// Writes the copy, then opens it as if the key was lost.
pub fn make(folder: &Path, copy: &Path, phrase: &Secret) -> Result<String> {
    let long_enough =
        str::from_utf8(phrase.bytes()).is_ok_and(|text| text.chars().count() >= SHORTEST);
    if !long_enough {
        return Err(format!(
            "La phrase est trop courte : il faut au moins {SHORTEST} signes."
        ));
    }
    let key = open_key(&read_key(folder)?)?;
    let text = protect(&key, phrase)?;
    let mut file = fs::File::create_new(copy).map_err(refused(copy))?;
    let written = file
        .write_all(text.as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(refused(copy));
    drop(file);
    let checked = written.and_then(|()| {
        let found = open(copy, phrase)?;
        if found.to_bytes() != key.to_bytes() {
            return Err("La copie ne contient pas la même clé.".into());
        }
        signs(&found)
    });
    if checked.is_err() {
        let _ = fs::remove_file(copy);
    }
    let public = checked?;
    Ok(format!(
        "La copie est faite, et vérifiée : elle s'ouvre avec ta phrase et signe encore.\n{}\n{}",
        copy.display(),
        whose(&public)
    ))
}

/// Puts the key of a copy in a folder where there is none.
pub fn restore(copy: &Path, folder: &Path, phrase: &Secret) -> Result<String> {
    let key = open(copy, phrase)?;
    let public = signs(&key)?;
    let expected = fs::read_to_string(folder.join(PUBLIC_KEY));
    if expected.is_ok_and(|expected| expected.lines().last() != public.lines().last()) {
        return Err(format!(
            "{} attend une autre clé que celle de cette copie.",
            folder.display()
        ));
    }
    keep_key(folder, &key, &public)?;
    signs(&open_key(&read_key(folder)?)?)?;
    Ok(format!(
        "La clé est rendue, et vérifiée : elle signe encore.\n{}\n{}",
        folder.display(),
        whose(&public)
    ))
}

fn whose(public: &str) -> &'static str {
    if public.lines().last() == KNOWN.lines().last() {
        "C'est la clé que Brume connaît."
    } else {
        "Attention : ce n'est pas la clé que Brume connaît."
    }
}

/// `SecretKey` can only be protected by minisign when it is made.
fn protect(key: &SecretKey, phrase: &Secret) -> Result<String> {
    let mut bytes = Secret::new(key.to_bytes());
    let bytes = bytes.bytes_mut();
    bytes[METHOD].copy_from_slice(b"Sc");
    getrandom::fill(&mut bytes[SALT]).map_err(|error| error.to_string())?;
    let limits = [OPERATIONS.to_le_bytes(), MEMORY.to_le_bytes()].concat();
    bytes[LIMITS].copy_from_slice(&limits);

    let (cost, block, lanes) = COST;
    let cost = scrypt::Params::new(cost, block, lanes).map_err(|error| error.to_string())?;
    let mut mask = Secret::new(vec![0; bytes[PROTECTED].len()]);
    scrypt::scrypt(phrase.bytes(), &bytes[SALT], &cost, mask.bytes_mut())
        .map_err(|error| error.to_string())?;
    for (byte, mask) in bytes[PROTECTED].iter_mut().zip(mask.bytes()) {
        *byte ^= mask;
    }
    let protected = SecretKey::from_bytes(bytes).and_then(|key| key.to_box(Some(COMMENT)));
    Ok(protected.map_err(|error| error.to_string())?.into_string())
}

/// The key of a copy, as it was before it was protected.
fn open(copy: &Path, phrase: &Secret) -> Result<SecretKey> {
    let text = fs::read_to_string(copy).map_err(refused(copy))?;
    let phrase = str::from_utf8(phrase.bytes()).map_err(|error| error.to_string())?;
    let key = SecretKeyBox::from_string(&text)
        .and_then(|text| text.into_secret_key(Some(phrase.to_owned())))
        .map_err(|_| "La phrase est fausse, ou cette copie est abîmée.")?;
    let mut bytes = Secret::new(key.to_bytes());
    for part in [METHOD, SALT, LIMITS] {
        bytes.bytes_mut()[part].fill(0);
    }
    SecretKey::from_bytes(bytes.bytes()).map_err(|error| error.to_string())
}

/// Signs a text, checks it as Brume does, and gives the public half.
fn signs(key: &SecretKey) -> Result<String> {
    const TEXT: &[u8] = b"Brume";
    let failed = |error: minisign::PError| error.to_string();
    let public = public_text(&PublicKey::from_secret_key(key).map_err(failed)?)?;
    let signature = minisign::sign(None, key, TEXT, None, None).map_err(failed)?;
    let checked = minisign_verify::PublicKey::decode(&public).and_then(|public| {
        let signature = minisign_verify::Signature::decode(&signature.into_string())?;
        public.verify(TEXT, &signature, false)
    });
    checked.map_err(|_| "Cette clé ne signe plus.")?;
    Ok(public)
}
