use super::*;
use crate::extensions::{
    samples::{Chance, zip},
    signed::{Item, archive},
};

impl Archive {
    /// As if the memory had changed since the check.
    pub(in crate::extensions) fn spoil(&mut self) {
        self.bytes.fill(0);
    }
}

fn refusal(file: Vec<u8>) -> Option<Refusal> {
    Archive::open(file, 0).err()
}

fn one(change: impl FnOnce(&mut Item)) -> Vec<u8> {
    let mut item = Item::new("a.js", b"content content content");
    change(&mut item);
    archive(&[Item::new("first", b"1"), item])
}

fn contents(archive: &Archive) -> Vec<(String, Vec<u8>)> {
    let read = |name: &String| (name.clone(), archive.read(name, usize::MAX).unwrap());
    archive.files.keys().map(read).collect()
}

#[test]
fn a_good_archive_is_read_and_written() {
    let mut comment = archive(&[
        Item::new("manifest.json", b"{}"),
        Item::stored("a/", b""),
        Item::stored("a/b.txt", b"stored"),
        Item {
            attributes: 0o100_644 << 16,
            ..Item::new("a/c/empty", b"")
        },
    ]);
    let at = comment.len() - 2;
    comment.splice(at.., [&3_u16.to_le_bytes()[..], b"abc"].concat());
    let start = 5;
    let archive = Archive::open([&[7; 5][..], &comment].concat(), start)
        .ok()
        .unwrap();
    assert_eq!(archive.read("a/b.txt", 6).unwrap(), b"stored");
    assert_eq!(archive.read("a/b.txt", 5), None);
    assert_eq!(archive.read("A/b.txt", 6), None);

    let folder = std::env::temp_dir().join(format!("brume-archive-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    archive.write(&folder, "manifest.json").unwrap();
    assert!(!folder.join("manifest.json").exists());
    assert_eq!(fs::read(folder.join("a/b.txt")).unwrap(), b"stored");
    assert_eq!(fs::read(folder.join("a/c/empty")).unwrap(), b"");
    assert!(archive.write(&folder, "").is_err(), "nothing is replaced");
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn an_archive_that_is_not_made_like_the_others_is_refused() {
    let damaged: [fn(&mut Item); 13] = [
        |it| it.crc ^= 1,
        |it| it.size += 1,
        |it| it.size -= 1,
        |it| it.size = 0,
        |it| it.data.push(0),
        |it| it.data.truncate(3),
        |it| it.data[1] ^= 0xff,
        |it| it.flags |= 1,
        |it| it.flags |= 0x40,
        |it| it.method = 12,
        |it| it.method = 0,
        |it| it.local_name = b"b.js".to_vec(),
        |it| (it.name, it.local_name) = (b"\xff.js".to_vec(), b"\xff.js".to_vec()),
    ];
    for (index, change) in damaged.into_iter().enumerate() {
        assert_eq!(refusal(one(change)), Some(Refusal::Damaged), "{index}");
    }
    assert_eq!(
        refusal(archive(&[Item::new("a/", b"content")])),
        Some(Refusal::Damaged)
    );
    let unknown = Item {
        method: 12,
        ..Item::stored("a", b"content")
    };
    assert_eq!(refusal(archive(&[unknown])), Some(Refusal::Damaged));
    assert_eq!(refusal(Vec::new()), Some(Refusal::Damaged));
    assert!(Archive::open(zip(&[]), 23).is_err());
}

#[test]
fn a_file_can_be_changed_or_added_but_not_beside_a_name_like_its_own() {
    let mut archive = Archive::open(zip(&[("a/b.js", b"old"), ("c.js", b"c")]), 0)
        .ok()
        .unwrap();
    archive.put("a/b.js", b"new".to_vec()).unwrap();
    archive.put("d/e.js", b"added".to_vec()).unwrap();
    archive.put("d/e.js", b"added again".to_vec()).unwrap();
    for name in ["A/b.js", "C.js", "../f", "c.js/f", "f/", "a", ""] {
        assert_eq!(
            archive.put(name, Vec::new()),
            Err(Refusal::Unsafe),
            "{name}"
        );
    }
    let expected = [("a/b.js", "new"), ("c.js", "c"), ("d/e.js", "added again")];
    assert_eq!(
        contents(&archive),
        expected.map(|(name, text)| (name.to_owned(), text.into()))
    );
    assert!(archive.names().eq(expected.map(|(name, _)| name)));
    let folder = std::env::temp_dir().join(format!("brume-put-{}", std::process::id()));
    fs::create_dir(&folder).unwrap();
    archive.write(&folder, "c.js").unwrap();
    assert_eq!(fs::read(folder.join("a/b.js")).unwrap(), b"new");
    assert_eq!(fs::read(folder.join("d/e.js")).unwrap(), b"added again");
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_link_or_an_unsafe_name_is_refused() {
    for kind in [0o120_777_u32, 0o020_666, 0o060_666, 0o010_666, 0o140_777] {
        assert_eq!(
            refusal(one(|it| it.attributes = kind << 16)),
            Some(Refusal::Unsafe)
        );
    }
    for names in [
        ["../a.js", "b"],
        ["C:\\a.js", "b"],
        ["nul.txt", "b"],
        ["a.js", "A.js"],
        ["a", "a/b"],
    ] {
        let file = zip(&names.map(|name| (name, &b"1"[..])));
        assert_eq!(refusal(file), Some(Refusal::Unsafe), "{names:?}");
    }
}

#[test]
fn an_archive_that_swells_or_that_has_too_many_files_is_refused() {
    let bomb = vec![0; SMALL + 1];
    let file = zip(&[("a", &bomb)]);
    assert!(file.len() < 20_000);
    assert_eq!(refusal(file), Some(Refusal::TooBig));
    assert_eq!(refusal(zip(&[("a", &bomb[..SMALL])])), None);
    // Nothing is opened before the sizes are known.
    let huge: Vec<_> = (0..3)
        .map(|it| Item {
            size: u32::MAX,
            ..Item::new(&it.to_string(), b"1")
        })
        .collect();
    assert_eq!(refusal(archive(&huge)), Some(Refusal::TooBig));
    let large = Item {
        size: LARGEST_OPENED as u32 + 1,
        ..Item::stored("a", &vec![0; LARGEST_OPENED / MOST_GROWTH + 1])
    };
    assert_eq!(refusal(archive(&[large])), Some(Refusal::TooBig));
    let names: Vec<_> = (0..=MOST_FILES).map(|it| it.to_string()).collect();
    let files: Vec<_> = names.iter().map(|name| (name.as_str(), &b""[..])).collect();
    assert_eq!(refusal(zip(&files)), Some(Refusal::TooBig));
    assert_eq!(refusal(zip(&files[1..])), None);
}

#[test]
fn the_same_bytes_are_not_used_twice() {
    let mut file = zip(&[("a", b"content"), ("b", b"content")]);
    let second = file.windows(4).rposition(|it| it == b"PK\x01\x02").unwrap();
    // The second name now starts at the first content, whose name is changed in the directory only.
    file[second + 42..second + 46].fill(0);
    file[second + 46] = b'a';
    assert!(refusal(file.clone()).is_some());
    // Two entries, one inside the content of the other.
    let inside = zip(&[("b", b"1")]);
    let end = inside
        .windows(4)
        .position(|it| it == b"PK\x01\x02")
        .unwrap();
    let outer = Item::stored("a", &inside[..end]);
    let mut file = archive(&[outer, Item::new("b", b"1")]);
    let second = file.windows(4).rposition(|it| it == b"PK\x01\x02").unwrap();
    file[second + 42..second + 46].copy_from_slice(&31_u32.to_le_bytes());
    assert_eq!(refusal(file), Some(Refusal::Damaged));
}

#[test]
fn a_directory_that_lies_is_refused() {
    let good = zip(&[("a", b"content"), ("b", b"content")]);
    let end = good.len() - END;
    // The disks, the counts, the size and the start of the directory, and the comment.
    for at in [4, 6, 8, 10, 12, 15, 16, 19, 20] {
        for value in [1, 0x7f, 0xff] {
            let mut file = good.clone();
            file[end + at] ^= value;
            assert!(refusal(file).is_some(), "{at} {value}");
        }
    }
    // What stands in front of the first content: flags, method, sum, sizes and length of the name.
    for at in [0, 6, 8, 14, 18, 22, 26] {
        let mut file = good.clone();
        file[at] ^= 8;
        assert_eq!(refusal(file), Some(Refusal::Damaged), "{at}");
    }
    for end in 0..good.len() {
        assert_eq!(
            refusal(good[..end].to_vec()),
            Some(Refusal::Damaged),
            "{end}"
        );
    }
    assert!(refusal([&good[..], b"\0"].concat()).is_some());
    assert!(refusal([b"\0", &good[..]].concat()).is_some());
}

#[test]
fn a_changed_byte_is_refused_or_changes_nothing() {
    let good = archive(&[
        Item::new("a/b.js", b"content content"),
        Item::stored("c", b"stored"),
    ]);
    let expected = contents(&Archive::open(good.clone(), 0).ok().unwrap());
    let mut accepted = 0;
    for at in 0..good.len() {
        for bit in 0..8 {
            let mut file = good.clone();
            file[at] ^= 1 << bit;
            if let Ok(archive) = Archive::open(file, 0) {
                assert_eq!(contents(&archive), expected, "{at}");
                accepted += 1;
            }
        }
    }
    // The dates, the versions and the attributes have no signature here.
    assert!(accepted < good.len() * 2, "{accepted}");
}

#[test]
fn random_bytes_never_panic() {
    let good = zip(&[("manifest.json", b"{}"), ("a/b.js", b"content content")]);
    let mut chance = Chance(1);
    for _ in 0..20_000 {
        let mut file = good.clone();
        for _ in 0..=chance.below(6) {
            let at = chance.below(file.len());
            let count = chance.below(5).min(file.len() - at);
            file.splice(at..at + count, chance.bytes(count));
        }
        let _ = Archive::open(file, 0);
        let count = chance.below(200);
        let noise = [chance.bytes(count), good[good.len() - END..].to_vec()].concat();
        let _ = Archive::open(noise, 0);
    }
}
