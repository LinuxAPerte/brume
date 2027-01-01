use std::path::PathBuf;

use serde_json::json;

use super::*;
use crate::extensions::{
    samples::{Chance, extension, zip},
    signed::{Signer, crx, from_folder},
};

fn link(author: &Signer) -> Link {
    Link::known("chrome", &author.name()).unwrap()
}

fn hash_of(signer: &Signer) -> KeyHash {
    crx::hash(&signer.key()).leak()
}

fn manifest() -> Value {
    json!({
        "manifest_version": 3, "name": "Test", "version": "1", "permissions": ["storage"],
        "optional_permissions": ["management"], "optional_host_permissions": ["<all_urls>"],
    })
}

fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("brume-package-{name}-{}", std::process::id()))
}

#[test]
fn the_file_of_a_store_is_corrected_and_written() {
    let (author, store) = (Signer::new(), Signer::new());
    let link = link(&author);
    let file = crx(&author.id(), &[&author, &store], &extension(&manifest()));
    let package = signed_by(file, &link, hash_of(&store)).ok().unwrap();
    assert_eq!(package.origin(), &Origin::Store("chrome".into()));
    assert_eq!(package.id(), link.id());

    let folder = folder("store");
    package.write(&folder).unwrap();
    let written: Value = serde_json::from_slice(&fs::read(folder.join(MANIFEST)).unwrap()).unwrap();
    assert_eq!(
        written,
        json!({
            "manifest_version": 3, "name": "Test", "version": "1", "permissions": ["storage"],
            "key": BASE64_STANDARD.encode(author.key()),
        })
    );
    assert_eq!(written.as_object(), Some(package.manifest()));
    assert_eq!(fs::read(folder.join("a/b.js")).unwrap(), b"let b = 1;");
    assert!(!folder.join("_metadata").exists());
    fs::write(folder.join("mine"), "").unwrap();
    assert!(package.write(&folder).is_err(), "the folder exists");
    assert!(folder.join("mine").exists());
    fs::remove_dir_all(&folder).unwrap();
    assert!(
        package.write(&folder.join("a")).is_err(),
        "its parent does not exist"
    );
    let mut package = package;
    package.archive.spoil();
    assert!(package.write(&folder).is_err());
    assert!(!folder.exists(), "nothing is left behind");
}

#[test]
fn the_package_can_be_changed_before_it_is_written() {
    let mut package = from_file(extension(&manifest())).ok().unwrap();
    assert!(package.files().eq(["a/b.js", MANIFEST]));
    let text = package.text("a/b.js").unwrap();
    package
        .put("a/b.js", [b"// first\n", &text[..]].concat())
        .unwrap();
    package.put("start.js", b"start()".to_vec()).unwrap();
    assert_eq!(package.put(MANIFEST, Vec::new()), Err(Refusal::Unsafe));
    package
        .manifest_mut()
        .insert("background".into(), json!({"service_worker": "start.js"}));
    let folder = folder("changed");
    package.write(&folder).unwrap();
    assert_eq!(
        fs::read(folder.join("a/b.js")).unwrap(),
        b"// first\nlet b = 1;"
    );
    assert_eq!(fs::read(folder.join("start.js")).unwrap(), b"start()");
    let written: Value = serde_json::from_slice(&fs::read(folder.join(MANIFEST)).unwrap()).unwrap();
    assert_eq!(written["background"]["service_worker"], "start.js");
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_file_that_the_store_did_not_give_for_this_link_is_refused() {
    let (author, store, other) = (Signer::new(), Signer::new(), Signer::new());
    let archive = extension(&manifest());
    let refusal = |file: Vec<u8>| signed_by(file, &link(&author), hash_of(&store)).err();
    assert_eq!(
        refusal(crx(&author.id(), &[&author, &store], &archive)),
        None
    );
    assert_eq!(
        refusal(crx(&other.id(), &[&other, &store], &archive)),
        Some(Refusal::OtherExtension)
    );
    assert_eq!(
        refusal(crx(&author.id(), &[&author, &other], &archive)),
        Some(Refusal::NotFromStore)
    );
    assert_eq!(refusal(archive), Some(Refusal::NotAnExtension));
}

#[test]
fn only_the_program_of_the_tests_knows_the_store_of_the_tests() {
    let author = Signer::new();
    let folder = folder("signed");
    fs::create_dir_all(folder.join("a")).unwrap();
    fs::write(folder.join(MANIFEST), manifest().to_string()).unwrap();
    fs::write(folder.join("a/b.js"), "1").unwrap();
    let file = from_folder(&folder, &author);
    fs::remove_dir_all(&folder).unwrap();
    for name in ["chrome", "edge"] {
        let link = Link::known(name, &author.name()).unwrap();
        let package = from_store(file.clone(), &link);
        if cfg!(feature = "update-tests") {
            let package = package.ok().unwrap();
            assert!(package.files().eq(["a/b.js", MANIFEST]));
            assert_eq!(package.origin(), &Origin::Store(name.into()));
        } else {
            assert_eq!(package.err(), Some(Refusal::NotFromStore));
        }
        let other = crx(&author.id(), &[&author, &Signer::new()], b"");
        assert_eq!(from_store(other, &link).err(), Some(Refusal::NotFromStore));
    }
    let firefox = Link::known("firefox", "darkreader").unwrap();
    assert_eq!(
        from_store(file, &firefox).err(),
        Some(Refusal::NotFromStore)
    );
}

#[test]
fn a_file_of_the_user_is_never_told_to_come_from_a_store() {
    let (author, store) = (Signer::new(), Signer::new());
    let file = crx(&author.id(), &[&author, &store], &extension(&manifest()));
    let package = from_file(file.clone()).ok().unwrap();
    assert_eq!(package.origin(), &Origin::NotVerified);
    assert_eq!(package.id(), link(&author).id());
    let mut changed = file;
    *changed.last_mut().unwrap() ^= 1;
    assert_eq!(from_file(changed).err(), Some(Refusal::Signature));
}

#[test]
fn an_archive_cannot_take_the_place_of_another_extension() {
    let author = Signer::new();
    let open = |manifest: &Value| from_file(extension(manifest)).ok().unwrap();
    let mut manifest = manifest();
    let id = open(&manifest).id().to_owned();
    manifest["key"] = BASE64_STANDARD.encode(author.key()).into();
    manifest["version"] = "2".into();
    let package = open(&manifest);
    assert_eq!(package.origin(), &Origin::NotVerified);
    assert_eq!(
        package.id(),
        id,
        "the next version of a file has the same one"
    );
    let key = BASE64_STANDARD
        .decode(package.manifest()["key"].as_str().unwrap())
        .unwrap();
    assert_eq!(crx::id_of(&key), id);
    manifest["name"] = "Other".into();
    assert_ne!(open(&manifest).id(), id);
}

#[test]
fn a_file_without_a_good_manifest_is_refused() {
    for files in [
        &[("a.js", &b"1"[..])][..],
        &[("a/manifest.json", b"{}")],
        &[("Manifest.json", b"{}")],
        &[("manifest.json", b"")],
        &[("manifest.json", b"[]")],
        &[("manifest.json", b"{\"a\": 1,}")],
        &[("manifest.json", &[b' '; LONGEST_TEXT + 1])],
        &[("manifest.json", &b"[".repeat(100_000))],
    ] {
        assert_eq!(from_file(zip(files)).err(), Some(Refusal::Manifest));
    }
    assert!(from_file(zip(&[("manifest.json", b"\xef\xbb\xbf{}")])).is_ok());
}

#[test]
fn another_kind_of_file_is_refused() {
    for file in [
        &b""[..],
        b"P",
        b"Cr24",
        b"Cr24\x02\0\0\0",
        b"MZ",
        b"<!DOCTYPE html>",
    ] {
        assert_eq!(
            from_file(file.to_vec()).err(),
            Some(Refusal::NotAnExtension)
        );
    }
    assert_eq!(
        from_file(b"PK\x03\x04".to_vec()).err(),
        Some(Refusal::Damaged)
    );
    assert_eq!(
        from_file(b"Cr24\x03\0\0\0".to_vec()).err(),
        Some(Refusal::Damaged)
    );
    let mut huge = extension(&manifest());
    huge.resize(LARGEST + 1, 0);
    assert_eq!(from_file(huge).err(), Some(Refusal::TooBig));
}

#[test]
fn a_changed_or_a_cut_file_of_a_store_is_refused() {
    let (author, store) = (Signer::new(), Signer::new());
    let link = link(&author);
    let hash = hash_of(&store);
    let good = crx(&author.id(), &[&author, &store], &extension(&manifest()));
    for at in 0..good.len() {
        let mut file = good.clone();
        file[at] ^= 1 << (at % 8);
        assert!(signed_by(file, &link, hash).is_err(), "changed {at}");
        assert!(
            signed_by(good[..at].to_vec(), &link, hash).is_err(),
            "cut {at}"
        );
    }
    assert!(signed_by([&good[..], b"\0"].concat(), &link, hash).is_err());
}

#[test]
fn random_bytes_never_panic() {
    let mut chance = Chance(3);
    for start in [&b""[..], b"PK\x03\x04", b"PK\x05\x06", b"Cr24\x03\0\0\0"] {
        for _ in 0..5_000 {
            let count = chance.below(400);
            assert!(from_file([start, &chance.bytes(count)].concat()).is_err());
        }
    }
}
