//! What the lists became is kept for the next start: reading them again takes the most of its work. It is used only
//! when nothing changed since: neither the lists, nor this program, nor a byte of what was written.

use std::{
    fs, io,
    path::{Path, PathBuf},
    thread,
    time::UNIX_EPOCH,
};

use serde::{Deserialize, Serialize};

use crate::{
    platform::hash::sha256,
    privacy::filters::{Cosmetics, Stats},
};

/// Fingerprints of the files. Written last.
#[derive(Serialize, Deserialize)]
struct Record {
    source: String,
    rules: String,
    cosmetics: String,
    stats: Stats,
}

fn record_file(blocker: &Path) -> PathBuf {
    blocker.join("kept.json")
}

fn cosmetics_file(blocker: &Path) -> PathBuf {
    blocker.join("cosmetics.bin")
}

/// Fingerprint of the files of the lists and of the program that reads them. `None` when one cannot be read, or when the
/// program cannot be told from another version of itself.
pub fn source_of(lists: &[PathBuf]) -> Option<String> {
    let program = fs::metadata(std::env::current_exe().ok()?).ok()?;
    let built = program.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    let mut source = format!(
        "{} {} {}",
        env!("CARGO_PKG_VERSION"),
        program.len(),
        built.as_nanos()
    );
    for list in lists {
        let print = fs::File::open(list).and_then(sha256).ok()?;
        source.extend([" ", &print]);
    }
    sha256(source.as_bytes()).ok()
}

/// Gives what was made from the same source, if every file is still as it was written.
pub fn read(blocker: &Path, rules: &Path, source: &str) -> Option<(Cosmetics, Stats)> {
    let record: Record = serde_json::from_slice(&fs::read(record_file(blocker)).ok()?).ok()?;
    if record.source != source {
        return None;
    }
    thread::scope(|scope| {
        let cosmetics = scope.spawn(|| {
            let bytes = fs::read(cosmetics_file(blocker)).ok()?;
            let is_same = sha256(&bytes[..]).ok()? == record.cosmetics;
            is_same.then(|| Cosmetics::from_bytes(&bytes)).flatten()
        });
        let is_same = fs::File::open(rules).and_then(sha256).ok()? == record.rules;
        let cosmetics = cosmetics.join().ok()??;
        is_same.then_some((cosmetics, record.stats))
    })
}

/// To be called before the files change: a start that is cut in the middle must not leave an old record.
pub fn forget(blocker: &Path) -> io::Result<()> {
    match fs::remove_file(record_file(blocker)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Keeps what was made from `source`. The rules are the content of their file.
pub fn write(
    blocker: &Path,
    source: String,
    rules: &str,
    cosmetics: &Cosmetics,
    stats: Stats,
) -> io::Result<()> {
    let bytes = cosmetics.to_bytes();
    let record = Record {
        source,
        rules: sha256(rules.as_bytes())?,
        cosmetics: sha256(&bytes[..])?,
        stats,
    };
    fs::write(cosmetics_file(blocker), bytes)?;
    fs::write(record_file(blocker), serde_json::to_vec(&record)?)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::super::{extension_folder, files::prepare, lists};
    use super::*;

    #[test]
    fn what_was_kept_is_used_only_when_nothing_changed() {
        let blocker = std::env::temp_dir().join(format!("brume-kept-{}", std::process::id()));
        let _ = fs::remove_dir_all(&blocker);
        let store = |text: &str| {
            lists::store(&blocker, HashMap::from([("a".into(), text.into())])).unwrap();
        };
        let list = "||ads.example^\n##.advert\nsite.example##.box\n#@#.kept\n##.kept";
        store(list);
        let rules = extension_folder(&blocker).join("rules.json");
        let css = |cosmetics: &Cosmetics| {
            let names = ["advert", "kept"].map(str::to_owned);
            let mut page = cosmetics.page("https://site.example/");
            cosmetics.css_for(&mut page, &names, &[])
        };
        let kept = || {
            let source = source_of(&lists::files(&blocker)).unwrap();
            read(&blocker, &rules, &source).map(|(cosmetics, stats)| (css(&cosmetics), stats))
        };
        assert!(kept().is_none());
        let made = prepare(&blocker).unwrap();
        let expected = (css(&made.cosmetics), made.stats);
        assert!(expected.0.contains(".advert") && expected.0.contains(".box"));
        assert!(!expected.0.contains(".kept"));
        assert_eq!(kept(), Some(expected.clone()));
        let again = prepare(&blocker).unwrap();
        assert_eq!((css(&again.cosmetics), again.stats), expected);

        // Each file, damaged by one byte or cut, is made again.
        for file in [&rules, &cosmetics_file(&blocker), &record_file(&blocker)] {
            let good = fs::read(file).unwrap();
            let mut damaged = good.clone();
            let middle = damaged.len() / 2;
            damaged[middle] ^= 1;
            for bad in [&damaged[..], &good[..middle], b""] {
                fs::write(file, bad).unwrap();
                assert_eq!(kept(), None, "{}", file.display());
                assert_eq!(css(&prepare(&blocker).unwrap().cosmetics), expected.0);
                assert_eq!(kept(), Some(expected.clone()));
            }
            fs::remove_file(file).unwrap();
            assert_eq!(kept(), None);
            prepare(&blocker).unwrap();
            assert!(fs::read(&rules).unwrap().len() > 2 && kept().is_some());
        }
        store("||other.example^");
        assert_eq!(kept(), None);
        fs::remove_dir_all(blocker).unwrap();
    }
}
