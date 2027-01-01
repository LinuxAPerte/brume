use base64::{Engine, prelude::BASE64_STANDARD};

use super::*;
use crate::extensions::{
    samples::Chance,
    signed::{Signer, crx, crx_with, field},
};

const ARCHIVE: &[u8] = b"archive";

fn store_of(signer: &Signer) -> KeyHash {
    hash(&signer.key()).leak()
}

fn refusal(file: &[u8], store: Option<KeyHash>) -> Option<Refusal> {
    check(file, store).err()
}

#[test]
fn an_identifier_is_made_from_the_key() {
    let mut key = [0; 16];
    key[0] = 0x0f;
    key[15] = 0xa1;
    assert_eq!(letters(&key), format!("ap{}kb", "a".repeat(28)));
    assert_eq!(id_of(b""), "odlameecjipmbmbejkplpemijjgpljce");
}

#[test]
fn a_file_signed_by_its_author_and_by_the_store_is_accepted() {
    let (author, store) = (Signer::new(), Signer::new());
    let file = crx(&author.id(), &[&store, &author], ARCHIVE);
    let signed = check(&file, Some(store_of(&store))).ok().unwrap();
    assert_eq!(signed.id, id_of(&author.key()));
    assert_eq!(signed.key, author.key());
    assert_eq!(&file[signed.archive..], ARCHIVE);
}

#[test]
fn every_signature_is_wanted() {
    let (author, store, other) = (Signer::new(), Signer::new(), Signer::new());
    let id = author.id();
    let wanted = Some(store_of(&store));
    for signers in [&[&author][..], &[&author, &other]] {
        let file = crx(&id, signers, ARCHIVE);
        assert_eq!(refusal(&file, wanted), Some(Refusal::NotFromStore));
        assert_eq!(refusal(&file, None), None);
    }
    assert_eq!(
        refusal(&crx(&id, &[&store], ARCHIVE), wanted),
        Some(Refusal::Signature)
    );
    assert_eq!(
        refusal(&crx(&id, &[], ARCHIVE), None),
        Some(Refusal::Signature)
    );

    // The signature of another archive, of the author, of the store, or of somebody else.
    let data = field(10_000, &field(1, &id));
    for wrong in 0..3 {
        let proofs = [&author, &store, &other].into_iter().enumerate();
        let proofs = proofs.flat_map(|(index, signer)| {
            signer.proof(&id, if index == wrong { b"another" } else { ARCHIVE })
        });
        let file = crx_with(&[proofs.collect(), data.clone()].concat(), ARCHIVE);
        assert_eq!(refusal(&file, wanted), Some(Refusal::Signature), "{wrong}");
    }
    // Good signatures, for an identifier that is the one of nobody here.
    let file = crx(&other.id(), &[&author, &store], ARCHIVE);
    assert_eq!(refusal(&file, wanted), Some(Refusal::Signature));
}

#[test]
fn a_header_that_is_not_like_the_others_is_refused() {
    let author = Signer::new();
    let id = author.id();
    let proof = author.proof(&id, ARCHIVE);
    let data = field(10_000, &field(1, &id));
    let header = |parts: &[&[u8]]| refusal(&crx_with(&parts.concat(), ARCHIVE), None);
    assert_eq!(header(&[&proof, &data]), None);
    // Google adds this one to its own extensions, like Translate.
    let contents = field(4, b"contents");
    assert_eq!(header(&[&proof, &contents, &data]), None);
    let long = [field(1, &vec![0; LONGEST_HEADER]), field(2, b"")];
    let long = field(3, &long.concat());
    for (index, parts) in [
        &[&proof[..]][..],
        &[&proof, &data, &data],
        &[&proof, &data, &field(5, b"contents")],
        &[&proof, &data, b"\x08\x01"],
        &[&proof, &data, b"\0"],
        &[&proof, &data, b"\x12\xff\xff\xff\xff\xff\xff"],
        &[&proof, &field(10_000, b"")],
        &[
            &proof,
            &field(10_000, &[field(1, &id), field(1, &id)].concat()),
        ],
        &[&proof, &field(10_000, &field(2, &id))],
        &[&field(3, &field(1, &author.key())), &data],
        &[&proof.repeat(MOST_PROOFS + 1), &data],
        &[&proof, &data, &long],
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(header(parts), Some(Refusal::Damaged), "{index}");
    }
    // A key of one kind in the place of the other, or half of an identifier.
    let swapped = [&field(2, &proof[3..]), &data[..]].concat();
    assert!(refusal(&crx_with(&swapped, ARCHIVE), None).is_some());
    let short = field(10_000, &field(1, &id[..8]));
    assert_eq!(header(&[&proof, &short]), Some(Refusal::Signature));
}

/// Made once with OpenSSL, whose keys were then lost: `ring` makes no key of this kind. The first one has 1,024 bits, like
/// the one of Tampermonkey, and the second one 2,048.
#[test]
fn the_keys_of_the_authors_are_of_another_kind() {
    for (name, text, id) in [
        (
            "1024",
            include_str!("rsa-1024.txt"),
            "egnfikbmmdcbgcijohimgkclcbnjkhpk",
        ),
        (
            "2048",
            include_str!("rsa-2048.txt"),
            "cpppmbecmlndlbcfagncpbonbepmbcmo",
        ),
    ] {
        let file = BASE64_STANDARD
            .decode(text.replace(['\r', '\n'], ""))
            .unwrap();
        let signed = check(&file, None).ok().unwrap();
        assert_eq!(signed.id, id, "{name}");
        assert_eq!(&file[signed.archive..], ARCHIVE, "{name}");
        for at in 0..file.len() {
            let mut changed = file.clone();
            changed[at] ^= 0x10;
            assert!(refusal(&changed, None).is_some(), "{name} {at}");
        }
    }
}

#[test]
fn random_bytes_never_panic() {
    let (author, store) = (Signer::new(), Signer::new());
    let good = crx(&author.id(), &[&store, &author], ARCHIVE);
    let mut chance = Chance(2);
    for _ in 0..20_000 {
        let mut file = good.clone();
        let at = chance.below(file.len());
        let count = chance.below(9).min(file.len() - at);
        file.splice(at..at + count, chance.bytes(chance.0 as usize % 9));
        let _ = check(&file, None);
        let count = chance.below(300);
        let _ = check(&crx_with(&chance.bytes(count), b""), None);
        let _ = check(&[START, &chance.bytes(count % 40)].concat(), None);
    }
}
