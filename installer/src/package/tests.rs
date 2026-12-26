use super::*;

#[path = "../../tests/setup/writer.rs"]
mod writer;

const PROGRAM: &[u8] = b"MZ the program";
const FILES: &[(&str, &[u8])] = &[
    (installed::PROGRAM, b"MZ the browser"),
    ("LICENSE", b""),
    ("licenses/rust-crates.txt", b"MIT"),
];

#[test]
fn a_complete_installer_is_read() {
    let installer = writer::installer(PROGRAM, "0.2.0", FILES);
    let package = open(&installer).unwrap();
    assert_eq!((package.program, package.version), (PROGRAM, "0.2.0"));
    let files: Vec<_> = (package.files.iter())
        .map(|file| (file.name, file.content))
        .collect();
    assert_eq!(files, FILES);
}

#[test]
fn every_wrong_byte_is_seen() {
    let installer = writer::installer(PROGRAM, "0.2.0", FILES);
    for index in 0..installer.len() {
        for bit in [1, 0x80] {
            let mut damaged = installer.clone();
            damaged[index] ^= bit;
            assert_eq!(open(&damaged), None, "byte {index}");
        }
    }
}

#[test]
fn a_cut_or_longer_installer_is_refused() {
    let installer = writer::installer(PROGRAM, "0.2.0", FILES);
    for length in 0..installer.len() {
        assert_eq!(open(&installer[..length]), None, "{length} bytes");
        assert_eq!(open(&installer[installer.len() - length..]), None);
    }
    assert_eq!(open(&[&installer[..], b"x"].concat()), None);
}

/// Here the hash is right: only the content is wrong.
#[test]
fn wrong_lengths_are_refused() {
    let installer = writer::installer(PROGRAM, "0.2.0", FILES);
    let signed = &installer[..installer.len() - HASH_LENGTH];
    assert!(open(&writer::sealed(signed)).is_some());
    // Everything after the program is a length, a text or a content.
    for index in PROGRAM.len()..signed.len() {
        for value in [0, 1, 0x7f, 0xff] {
            let mut changed = signed.to_vec();
            changed[index] = value;
            // Some changes are only another name or another content. None may panic.
            let _ = open(&writer::sealed(&changed));
        }
    }
    let end = signed.len();
    for (range, value) in [
        (end - 20..end - 12, u64::MAX),
        (end - 20..end - 12, signed.len() as u64),
        (end - 20..end - 12, 0),
    ] {
        let mut changed = signed.to_vec();
        changed[range].copy_from_slice(&value.to_le_bytes());
        assert_eq!(open(&writer::sealed(&changed)), None, "{value}");
    }
}

#[test]
fn another_format_is_refused() {
    let installer = writer::installer(PROGRAM, "0.2.0", FILES);
    let mut signed = installer[..installer.len() - HASH_LENGTH].to_vec();
    let format = signed.len() - 12;
    signed[format] = 2;
    assert_eq!(open(&writer::sealed(&signed)), None);
}

#[test]
fn hostile_names_are_refused() {
    let with =
        |name| writer::installer(PROGRAM, "0.2.0", &[(installed::PROGRAM, b""), (name, b"")]);
    assert!(open(&with("licenses/a.txt")).is_some());
    let [uninstaller, program] =
        [installed::UNINSTALLER, installed::PROGRAM].map(str::to_ascii_uppercase);
    for name in [
        "",
        "..\\evil.exe",
        "../evil.exe",
        "licenses/../../evil.exe",
        "C:\\evil.exe",
        "/evil.exe",
        "\\\\server\\share\\evil.exe",
        "a.txt:stream",
        "nul",
        "COM1.txt",
        "a.",
        ".old/a",
        // Names that the installer writes itself, or twice the same.
        installed::UNINSTALLER,
        &uninstaller,
        "installed-files.txt",
        installed::PROGRAM,
        &program,
    ] {
        assert_eq!(open(&with(name)), None, "{name:?}");
    }
}

#[test]
fn the_browser_and_a_plain_version_are_needed() {
    let open_with = |version, files| open(&writer::installer(PROGRAM, version, files)).is_some();
    assert!(!open_with("0.2.0", &[]));
    assert!(!open_with("0.2.0", &[("LICENSE", b"")]));
    for version in ["", "0.2.0\n", "0.2 \u{202e}", &"1".repeat(33)] {
        assert!(!open_with(version, FILES), "{version:?}");
    }
}
