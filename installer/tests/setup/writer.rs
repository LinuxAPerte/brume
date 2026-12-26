//! Makes an installer as `scripts/package.ps1` does, with any content. The parent module gives
//! `sha256`.

use super::sha256;

pub fn installer(program: &[u8], version: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut content = Vec::new();
    push_text(&mut content, version);
    content.extend((files.len() as u32).to_le_bytes());
    for (name, data) in files {
        push_text(&mut content, name);
        content.extend((data.len() as u64).to_le_bytes());
        content.extend(*data);
    }
    let length = content.len() as u64;
    let end = [&length.to_le_bytes()[..], &1u32.to_le_bytes(), b"BRUMESET"].concat();
    sealed(&[program, &content, &end].concat())
}

/// Adds the hash that ends an installer.
pub fn sealed(installer: &[u8]) -> Vec<u8> {
    let hash = sha256(installer).expect("Windows can compute a hash");
    [installer, &hash].concat()
}

fn push_text(content: &mut Vec<u8>, text: &str) {
    content.extend((text.len() as u16).to_le_bytes());
    content.extend(text.as_bytes());
}
