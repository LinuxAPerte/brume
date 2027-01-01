//! The filter lists. They are downloaded because their licences differ from ours.

use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

use crate::{clock, storage::files::write_bytes};

#[derive(serde::Serialize)]
pub struct List {
    pub name: &'static str,
    pub address: &'static str,
}

/// Sources and licences are described in `docs/network.md`.
pub const LISTS: &[List] = &[
    List {
        name: "easylist",
        address: "https://easylist.to/easylist/easylist.txt",
    },
    List {
        name: "easyprivacy",
        address: "https://easylist.to/easylist/easyprivacy.txt",
    },
    List {
        name: "liste-fr",
        address: "https://raw.githubusercontent.com/easylist/listefr/master/liste_fr.txt",
    },
    List {
        name: "ublock",
        address: "https://ublockorigin.github.io/uAssets/filters/filters.txt",
    },
    List {
        name: "ublock-badware",
        address: "https://ublockorigin.github.io/uAssets/filters/badware.txt",
    },
    List {
        name: "ublock-privacy",
        address: "https://ublockorigin.github.io/uAssets/filters/privacy.txt",
    },
    List {
        name: "ublock-quick-fixes",
        address: "https://ublockorigin.github.io/uAssets/filters/quick-fixes.txt",
    },
    List {
        name: "ublock-unbreak",
        address: "https://ublockorigin.github.io/uAssets/filters/unbreak.txt",
    },
];

/// The banners about cookies. Only for who wants it.
pub const BANNERS: List = List {
    name: "cookie-banners",
    address: "https://ublockorigin.github.io/uAssets/thirdparties/easylist-cookies.txt",
};

/// Fake sites. It makes no rule for the engine: see `privacy::phishing`.
pub const PHISHING: List = List {
    name: "phishing",
    address: "https://hole.cert.pl/domains/v2/domains_adblock.txt",
};

const UPDATE_INTERVAL: Duration = Duration::from_secs(24 * 3600);

fn folder(blocker: &Path) -> PathBuf {
    blocker.join("lists")
}

/// Tells whether the lists updated at this time must be downloaded again.
pub fn is_due(updated: Option<u64>) -> bool {
    updated.is_none_or(|updated| clock::now().abs_diff(updated) >= UPDATE_INTERVAL.as_secs())
}

/// Replaces the received lists. The other ones stay as they were.
pub fn store(blocker: &Path, received: HashMap<String, String>) -> io::Result<()> {
    let folder = folder(blocker);
    fs::create_dir_all(&folder)?;
    for (name, text) in received {
        // Parts of a list are named by the list itself.
        if name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_'))
        {
            write_bytes(&folder.join(name), text.as_bytes())?;
        }
    }
    Ok(())
}

pub fn has(blocker: &Path, list: &List) -> bool {
    folder(blocker).join(list.name).exists()
}

pub fn remove(blocker: &Path, list: &List) -> io::Result<()> {
    fs::remove_file(folder(blocker).join(list.name))
}

/// The files of the stored lists, always in the same order.
pub fn files(blocker: &Path) -> Vec<PathBuf> {
    let mut files: Vec<_> = fs::read_dir(folder(blocker))
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        // A list that was being written when everything stopped.
        .filter(|path| path.extension().is_none_or(|end| end != "new"))
        .collect();
    files.sort();
    files
}

/// The time of the newest one, in seconds since 1970.
pub fn updated(files: &[PathBuf]) -> Option<u64> {
    let time = |path: &PathBuf| {
        let modified = fs::metadata(path).and_then(|data| data.modified()).ok()?;
        let time = modified.duration_since(UNIX_EPOCH).ok()?;
        Some(time.as_secs())
    };
    files.iter().filter_map(time).max()
}

pub fn read(files: &[PathBuf]) -> Vec<String> {
    let texts = files.iter().map(fs::read_to_string);
    texts.filter_map(Result::ok).collect()
}

/// Hosts that the lists block as a whole, for every page: they only exist for ads and tracking.
pub fn tracker_hosts(texts: &[String]) -> HashSet<String> {
    texts
        .iter()
        .flat_map(|text| text.lines())
        .filter_map(|line| {
            let (host, end) = line.strip_prefix("||")?.split_once('^')?;
            let is_whole = matches!(end.trim_end(), "" | "$third-party" | "$3p");
            (is_whole && !host.contains(['/', '*'])).then(|| host.to_ascii_lowercase())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(blocker: &Path) -> (Vec<String>, Option<u64>) {
        let files = files(blocker);
        (read(&files), updated(&files))
    }

    #[test]
    fn a_tracker_is_blocked_on_every_page() {
        let list = "||ads.example^\n||T.example^$third-party\r\n||a.example^$script\n\
            ||b.example/ads^\n@@||c.example^\n||d*.example^\ne.example##.ad\n||f.example^$domain=x.example";
        let hosts = tracker_hosts(&[list.into()]);
        assert_eq!(
            hosts,
            HashSet::from(["ads.example".into(), "t.example".into()])
        );
    }

    #[test]
    fn keeps_known_lists_and_refuses_strange_names() {
        let blocker = std::env::temp_dir().join(format!("brume-lists-{}", std::process::id()));
        assert_eq!(load(&blocker), (Vec::new(), None));
        store(
            &blocker,
            HashMap::from([("b".into(), "2".into()), ("a".into(), "1".into())]),
        )
        .unwrap();
        store(
            &blocker,
            HashMap::from([("b".into(), "3".into()), ("..\\c".into(), "x".into())]),
        )
        .unwrap();
        let (lists, updated) = load(&blocker);
        assert_eq!(lists, ["1", "3"]);
        assert!(!is_due(updated));
        assert!(!blocker.join("c").exists());
        fs::remove_dir_all(blocker).unwrap();
    }

    #[test]
    fn a_list_that_cannot_be_written_leaves_the_former_one() {
        let blocker = std::env::temp_dir().join(format!("brume-lists-kept-{}", std::process::id()));
        let received = |text: &str| HashMap::from([("a".to_owned(), text.to_owned())]);
        store(&blocker, received("||ads.example^")).unwrap();
        // Like a full disk: there is no place for the next one beside it.
        fs::create_dir(folder(&blocker).join("a.new")).unwrap();
        assert!(store(&blocker, received("||other.example^")).is_err());
        assert_eq!(load(&blocker).0, ["||ads.example^"]);

        fs::remove_dir_all(folder(&blocker).join("a.new")).unwrap();
        fs::write(folder(&blocker).join("a.new"), "||other.exa").unwrap();
        assert_eq!(load(&blocker).0, ["||ads.example^"]);
        store(&blocker, received("||other.example^")).unwrap();
        assert_eq!(load(&blocker).0, ["||other.example^"]);
        fs::remove_dir_all(blocker).unwrap();
    }

    #[test]
    fn updates_once_a_day() {
        assert!(is_due(None));
        assert!(!is_due(Some(clock::now() - 3600)));
        assert!(is_due(Some(clock::now() - 25 * 3600)));
        // The clock of the machine went back.
        assert!(is_due(Some(clock::now() + 72 * 3600)));
    }
}
