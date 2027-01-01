//! Signed extensions made for the tests, those of the program and those that open a window. No real extension and no real
//! key is here.

use std::{fs, io::Write, path::Path};

use base64::{Engine, prelude::BASE64_STANDARD};
use flate2::{Compression, Crc, write::DeflateEncoder};
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, EcdsaSigningAlgorithm, KeyPair},
};
use sha2::{Digest, Sha256};

const KIND: &EcdsaSigningAlgorithm = &ECDSA_P256_SHA256_ASN1_SIGNING;

/// The file that the store of the tests gives for this author, with all the files of a folder.
pub fn from_folder(folder: &Path, author: &Signer) -> Vec<u8> {
    let mut items = Vec::new();
    let mut left = vec![folder.to_owned()];
    while let Some(path) = left.pop() {
        if path.is_dir() {
            left.extend(
                fs::read_dir(path)
                    .unwrap()
                    .map(|entry| entry.unwrap().path()),
            );
            continue;
        }
        let name = path.strip_prefix(folder).unwrap().to_str().unwrap();
        items.push(Item::new(
            &name.replace('\\', "/"),
            &fs::read(&path).unwrap(),
        ));
    }
    crx(&author.id(), &[author, &Signer::store()], &archive(&items))
}

/// A file of an archive. The numbers can lie.
#[derive(Clone)]
pub struct Item {
    pub name: Vec<u8>,
    /// The name in front of the content.
    pub local_name: Vec<u8>,
    pub data: Vec<u8>,
    pub flags: u16,
    pub method: u16,
    pub attributes: u32,
    pub size: u32,
    pub crc: u32,
}

impl Item {
    pub fn new(name: &str, content: &[u8]) -> Self {
        let mut deflated = DeflateEncoder::new(Vec::new(), Compression::default());
        deflated.write_all(content).unwrap();
        let mut crc = Crc::new();
        crc.update(content);
        Self {
            name: name.into(),
            local_name: name.into(),
            data: deflated.finish().unwrap(),
            flags: 0x0800,
            method: 8,
            attributes: 0,
            size: content.len() as u32,
            crc: crc.sum(),
        }
    }

    fn numbers(&self) -> Vec<u8> {
        let small = [self.flags, self.method, 0, 0].map(u16::to_le_bytes);
        let large = [self.crc, self.data.len() as u32, self.size].map(u32::to_le_bytes);
        [small.concat(), large.concat()].concat()
    }
}

pub fn archive(items: &[Item]) -> Vec<u8> {
    let (mut contents, mut directory) = (Vec::new(), Vec::new());
    for item in items {
        let start = contents.len() as u32;
        contents.extend(b"PK\x03\x04\x14\0");
        contents.extend(item.numbers());
        contents.extend((item.local_name.len() as u16).to_le_bytes());
        contents.extend([0; 2]);
        contents.extend([&item.local_name[..], &item.data].concat());
        directory.extend(b"PK\x01\x02\x14\x03\x14\0");
        directory.extend(item.numbers());
        directory.extend((item.name.len() as u16).to_le_bytes());
        directory.extend([0; 8]);
        directory.extend([item.attributes, start].map(u32::to_le_bytes).concat());
        directory.extend(&item.name);
    }
    let count = (items.len() as u16).to_le_bytes();
    let places = [directory.len(), contents.len()].map(|it| (it as u32).to_le_bytes());
    let end = [
        &b"PK\x05\x06\0\0\0\0"[..],
        &count,
        &count,
        &places.concat(),
        &[0; 2],
    ]
    .concat();
    [contents, directory, end].concat()
}

/// Somebody who signs: an author, or a store.
pub struct Signer(EcdsaKeyPair);

impl Signer {
    pub fn new() -> Self {
        let secret = EcdsaKeyPair::generate_pkcs8(KIND, &SystemRandom::new()).unwrap();
        Self::with(secret.as_ref())
    }

    /// The only store that a program made with `update-tests` knows.
    pub fn store() -> Self {
        let secret = include_str!("store.key").lines().nth(1).unwrap();
        Self::with(&BASE64_STANDARD.decode(secret).unwrap())
    }

    fn with(secret: &[u8]) -> Self {
        Self(EcdsaKeyPair::from_pkcs8(KIND, secret, &SystemRandom::new()).unwrap())
    }

    pub fn key(&self) -> Vec<u8> {
        let start = b"\x30\x59\x30\x13\x06\x07\x2a\x86\x48\xce\x3d\x02\x01\x06\x08\x2a\x86\x48\xce\x3d\x03\x01\x07\x03\x42\0";
        [start, self.0.public_key().as_ref()].concat()
    }

    pub fn id(&self) -> Vec<u8> {
        Sha256::digest(self.key())[..16].to_vec()
    }

    /// The same as text, like in the address of a store.
    pub fn name(&self) -> String {
        let id = self.id();
        let halves = id.iter().flat_map(|byte| [byte >> 4, byte & 15]);
        halves.map(|half| char::from(b'a' + half)).collect()
    }

    /// The field of a header that has the signature of this archive.
    pub fn proof(&self, id: &[u8], archive: &[u8]) -> Vec<u8> {
        let data = field(1, id);
        let length = (data.len() as u32).to_le_bytes();
        let signed = [b"CRX3 SignedData\0", &length[..], &data, archive].concat();
        let signature = self.0.sign(&SystemRandom::new(), &signed).unwrap();
        field(
            3,
            &[field(1, &self.key()), field(2, signature.as_ref())].concat(),
        )
    }
}

pub fn field(number: u32, value: &[u8]) -> Vec<u8> {
    let mut field = Vec::new();
    for mut number in [number * 8 + 2, value.len() as u32] {
        while number > 0x7f {
            field.push(number as u8 | 0x80);
            number >>= 7;
        }
        field.push(number as u8);
    }
    [&field, value].concat()
}

pub fn crx_with(header: &[u8], archive: &[u8]) -> Vec<u8> {
    let length = (header.len() as u32).to_le_bytes();
    [b"Cr24\x03\0\0\0", &length[..], header, archive].concat()
}

/// A file for this identifier, with a good signature of each one.
pub fn crx(id: &[u8], signers: &[&Signer], archive: &[u8]) -> Vec<u8> {
    let proofs: Vec<u8> = signers
        .iter()
        .flat_map(|it| it.proof(id, archive))
        .collect();
    crx_with(&[proofs, field(10_000, &field(1, id))].concat(), archive)
}
