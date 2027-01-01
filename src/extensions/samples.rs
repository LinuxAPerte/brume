//! Files made for the tests of this folder.

use serde_json::Value;

use super::signed::{Item, archive};

impl Item {
    pub fn stored(name: &str, content: &[u8]) -> Self {
        Self {
            data: content.to_vec(),
            method: 0,
            ..Self::new(name, content)
        }
    }
}

pub fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let items: Vec<_> = files
        .iter()
        .map(|(name, content)| Item::new(name, content))
        .collect();
    archive(&items)
}

/// An archive with this manifest and a few files.
pub fn extension(manifest: &Value) -> Vec<u8> {
    zip(&[
        ("manifest.json", manifest.to_string().as_bytes()),
        ("_metadata/verified_contents.json", b"[]"),
        ("a/b.js", b"let b = 1;"),
    ])
}

/// The same numbers at each run.
pub struct Chance(pub u64);

impl Chance {
    pub fn below(&mut self, most: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % most
    }

    pub fn bytes(&mut self, count: usize) -> Vec<u8> {
        (0..count).map(|_| self.below(256) as u8).collect()
    }
}
